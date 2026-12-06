// Ported from OpenTune (GPL-3.0): web/app/src/together/nostr.ts.
// Multi-relay NIP-01 WebSocket pool with deduplication and dead-relay tracking.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc, watch};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

use super::crypto::{SessionKeys, sha256};

pub const GIVE_UP_AFTER: u32 = 4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NostrEvent {
    pub id: String,
    pub pubkey: String,
    pub created_at: i64,
    pub kind: u64,
    pub tags: Vec<Vec<String>>,
    pub content: String,
    pub sig: String,
}

pub fn signed_event(
    keys: &SessionKeys,
    kind: u64,
    tags: Vec<Vec<String>>,
    content: String,
) -> Result<NostrEvent, String> {
    let created_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let payload = json!([0, keys.public_hex, created_at, kind, tags, content]);
    let serialized = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    let id_bytes = sha256(serialized.as_bytes());
    let sig = keys.sign_id(&id_bytes)?;
    Ok(NostrEvent {
        id: hex::encode(id_bytes),
        pubkey: keys.public_hex.clone(),
        created_at,
        kind,
        tags,
        content,
        sig,
    })
}

pub struct RelayPoolHandle {
    out_tx: broadcast::Sender<String>,
    shutdown_tx: watch::Sender<bool>,
}

impl RelayPoolHandle {
    pub fn publish(&self, event: &NostrEvent) -> bool {
        let Ok(frame) = serde_json::to_string(&json!(["EVENT", event])) else {
            return false;
        };
        self.out_tx.send(frame).is_ok()
    }

    pub fn close(&self) {
        let _ = self.shutdown_tx.send(true);
    }
}

pub fn spawn_relay_pool(
    relays: Vec<String>,
    filter: Value,
    on_event: mpsc::UnboundedSender<NostrEvent>,
    on_connected: mpsc::UnboundedSender<usize>,
) -> RelayPoolHandle {
    let (out_tx, _) = broadcast::channel::<String>(256);
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let seen = Arc::new(Mutex::new(HashSet::<String>::new()));
    let connected = Arc::new(Mutex::new(HashSet::<String>::new()));
    let health = Arc::new(Mutex::new(HashMap::<String, (bool, u32)>::new()));

    let sub_id = format!(
        "sb-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis()
            % 1_000_000
    );
    let req_frame = serde_json::to_string(&json!(["REQ", sub_id, filter])).unwrap_or_default();

    for url in relays {
        let out_rx = out_tx.subscribe();
        let mut stop = shutdown_rx.clone();
        let seen = Arc::clone(&seen);
        let connected = Arc::clone(&connected);
        let health = Arc::clone(&health);
        let on_event = on_event.clone();
        let on_connected = on_connected.clone();
        let req_frame = req_frame.clone();

        tokio::spawn(async move {
            let mut out_rx = out_rx;
            let mut backoff_ms = 1_000u64;
            loop {
                if *stop.borrow() {
                    break;
                }
                let dead = {
                    let h = health.lock().unwrap();
                    h.get(&url)
                        .is_some_and(|&(opened, fails)| !opened && fails >= GIVE_UP_AFTER)
                };
                if dead {
                    break;
                }

                let conn = tokio::select! {
                    _ = stop.changed() => break,
                    res = tokio::time::timeout(Duration::from_secs(10), connect_async(&url)) => res,
                };

                match conn {
                    Ok(Ok((ws, _))) => {
                        backoff_ms = 1_000;
                        {
                            health.lock().unwrap().insert(url.clone(), (true, 0));
                            let mut c = connected.lock().unwrap();
                            c.insert(url.clone());
                            let _ = on_connected.send(c.len());
                        }
                        let (mut write, mut read) = ws.split();
                        let _ = write.send(Message::Text(req_frame.clone().into())).await;

                        loop {
                            tokio::select! {
                                _ = stop.changed() => {
                                    let _ = write.close().await;
                                    break;
                                }
                                outbound = out_rx.recv() => {
                                    match outbound {
                                        Ok(frame) => {
                                            if write.send(Message::Text(frame.into())).await.is_err() {
                                                break;
                                            }
                                        }
                                        Err(broadcast::error::RecvError::Lagged(_)) => continue,
                                        Err(broadcast::error::RecvError::Closed) => break,
                                    }
                                }
                                inbound = read.next() => {
                                    match inbound {
                                        Some(Ok(Message::Text(text))) => {
                                            if let Some(ev) = parse_relay_event(text.as_str()) {
                                                let is_new = {
                                                    let mut s = seen.lock().unwrap();
                                                    if s.len() > 2_000 {
                                                        s.clear();
                                                    }
                                                    s.insert(ev.id.clone())
                                                };
                                                if is_new {
                                                    let _ = on_event.send(ev);
                                                }
                                            }
                                        }
                                        Some(Ok(Message::Ping(p))) => {
                                            let _ = write.send(Message::Pong(p)).await;
                                        }
                                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                                        _ => {}
                                    }
                                }
                            }
                        }

                        {
                            let mut c = connected.lock().unwrap();
                            c.remove(&url);
                            let _ = on_connected.send(c.len());
                        }
                    }
                    _ => {
                        let mut h = health.lock().unwrap();
                        let entry = h.entry(url.clone()).or_insert((false, 0));
                        if !entry.0 {
                            entry.1 += 1;
                        }
                    }
                }

                tokio::select! {
                    _ = stop.changed() => break,
                    _ = tokio::time::sleep(Duration::from_millis(backoff_ms)) => {}
                }
                backoff_ms = (backoff_ms * 2).min(20_000);
            }
        });
    }

    RelayPoolHandle {
        out_tx,
        shutdown_tx,
    }
}

fn parse_relay_event(raw: &str) -> Option<NostrEvent> {
    let arr = serde_json::from_str::<Value>(raw).ok()?;
    let items = arr.as_array()?;
    if items.first()?.as_str()? != "EVENT" {
        return None;
    }
    serde_json::from_value(items.get(2)?.clone()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_nip01_event_with_valid_hex_fields() {
        let keys = SessionKeys::generate();
        let ev = signed_event(&keys, 21420, vec![vec!["t".into(), "abc".into()]], "hi".into())
            .unwrap();
        assert_eq!(ev.id.len(), 64);
        assert_eq!(ev.pubkey.len(), 64);
        assert_eq!(ev.sig.len(), 128);
        assert_eq!(ev.kind, 21420);
    }
}
