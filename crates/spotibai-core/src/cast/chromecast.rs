//! Chromecast CASTV2 over TLS client (port 8009), driving Google's Default Media Receiver.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt, ReadHalf, WriteHalf};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_rustls::rustls::client::danger::{
    HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier,
};
use tokio_rustls::rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use tokio_rustls::rustls::{ClientConfig, DigitallySignedStruct, Error as TlsError, SignatureScheme};

use super::frames::{self, MAX_FRAME};
use super::{CastError, CastMedia, RemoteState, RemoteStatus};

const SENDER_ID: &str = "sender-0";
const RECEIVER_ID: &str = "receiver-0";
const MEDIA_APP_ID: &str = "CC1AD845";
const NS_CONNECTION: &str = "urn:x-cast:com.google.cast.tp.connection";
const NS_HEARTBEAT: &str = "urn:x-cast:com.google.cast.tp.heartbeat";
const NS_RECEIVER: &str = "urn:x-cast:com.google.cast.receiver";
const NS_MEDIA: &str = "urn:x-cast:com.google.cast.media";

/// Chromecasts present self-signed LAN device certificates, so verification accepts any device cert.
#[derive(Debug)]
struct AcceptDeviceCert;

impl ServerCertVerifier for AcceptDeviceCert {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, TlsError> {
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, TlsError> {
        Ok(HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        vec![
            SignatureScheme::RSA_PKCS1_SHA256,
            SignatureScheme::RSA_PKCS1_SHA384,
            SignatureScheme::RSA_PKCS1_SHA512,
            SignatureScheme::RSA_PSS_SHA256,
            SignatureScheme::RSA_PSS_SHA384,
            SignatureScheme::RSA_PSS_SHA512,
            SignatureScheme::ECDSA_NISTP256_SHA256,
            SignatureScheme::ECDSA_NISTP384_SHA384,
            SignatureScheme::ED25519,
        ]
    }
}

pub struct ChromecastClient {
    writer: Arc<Mutex<WriteHalf<TlsStream<TcpStream>>>>,
    waiting: Arc<Mutex<HashMap<u32, oneshot::Sender<Value>>>>,
    req_id: AtomicU32,
    transport_id: String,
    session_id: String,
    media_session_id: Arc<AtomicI64>,
    local_ip: Option<IpAddr>,
    status_tx: watch::Sender<RemoteStatus>,
    status_rx: watch::Receiver<RemoteStatus>,
    tasks: Vec<JoinHandle<()>>,
}

impl ChromecastClient {
    pub async fn connect(host: &str, port: u16) -> Result<Self, CastError> {
        let tcp = timeout(Duration::from_secs(6), TcpStream::connect((host, port)))
            .await
            .map_err(|_| CastError::Timeout)??;
        let local_ip = tcp.local_addr().ok().map(|a| a.ip());

        #[allow(deprecated)]
        let provider = Arc::new(tokio_rustls::rustls::crypto::ring::default_provider());
        let tls_cfg = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(|e| CastError::Protocol(format!("tls config: {e}")))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(AcceptDeviceCert))
            .with_no_client_auth();
        let connector = TlsConnector::from(Arc::new(tls_cfg));
        let server_name = ServerName::try_from(host.to_string())
            .or_else(|_| ServerName::try_from("chromecast.local".to_string()))
            .map_err(|e| CastError::Protocol(format!("server name: {e}")))?;
        let tls = timeout(Duration::from_secs(6), connector.connect(server_name, tcp))
            .await
            .map_err(|_| CastError::Timeout)??;

        let (reader, writer) = tokio::io::split(tls);
        let writer = Arc::new(Mutex::new(writer));
        let waiting: Arc<Mutex<HashMap<u32, oneshot::Sender<Value>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let media_session_id = Arc::new(AtomicI64::new(0));
        let (status_tx, status_rx) = watch::channel(RemoteStatus::default());

        let reader_handle = tokio::spawn(read_loop(
            reader,
            Arc::clone(&writer),
            Arc::clone(&waiting),
            Arc::clone(&media_session_id),
            status_tx.clone(),
        ));

        let mut client = Self {
            writer,
            waiting,
            req_id: AtomicU32::new(1),
            transport_id: String::new(),
            session_id: String::new(),
            media_session_id,
            local_ip,
            status_tx,
            status_rx,
            tasks: vec![reader_handle],
        };

        client.send_raw(RECEIVER_ID, NS_CONNECTION, json!({ "type": "CONNECT" })).await?;

        let hb_writer = Arc::clone(&client.writer);
        let hb_handle = tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let frame = frames::encode_prefixed(
                    SENDER_ID,
                    RECEIVER_ID,
                    NS_HEARTBEAT,
                    r#"{"type":"PING"}"#,
                );
                let mut w = hb_writer.lock().await;
                if w.write_all(&frame).await.is_err() {
                    break;
                }
            }
        });
        client.tasks.push(hb_handle);

        let reply = client
            .request(
                RECEIVER_ID,
                NS_RECEIVER,
                json!({ "type": "LAUNCH", "appId": MEDIA_APP_ID }),
                Duration::from_secs(10),
            )
            .await?;

        let app = find_media_app(&reply).ok_or_else(|| {
            CastError::Protocol("Chromecast did not start Default Media Receiver".into())
        })?;
        client.transport_id = app.0;
        client.session_id = app.1;
        client
            .send_raw(&client.transport_id, NS_CONNECTION, json!({ "type": "CONNECT" }))
            .await?;

        let poll_writer = Arc::clone(&client.writer);
        let poll_tid = client.transport_id.clone();
        let poll_msid = Arc::clone(&client.media_session_id);
        let poll_handle = tokio::spawn(async move {
            let mut rid = 50_000u32;
            loop {
                tokio::time::sleep(Duration::from_secs(1)).await;
                if poll_msid.load(Ordering::Relaxed) == 0 {
                    continue;
                }
                rid = rid.wrapping_add(1);
                let payload = json!({ "type": "GET_STATUS", "requestId": rid }).to_string();
                let frame = frames::encode_prefixed(SENDER_ID, &poll_tid, NS_MEDIA, &payload);
                let mut w = poll_writer.lock().await;
                if w.write_all(&frame).await.is_err() {
                    break;
                }
            }
        });
        client.tasks.push(poll_handle);

        Ok(client)
    }

    pub fn local_ip(&self) -> Option<IpAddr> {
        self.local_ip
    }

    pub fn status(&self) -> watch::Receiver<RemoteStatus> {
        self.status_rx.clone()
    }

    pub async fn load(
        &self,
        media: &CastMedia,
        position_ms: i64,
        play: bool,
    ) -> Result<(), CastError> {
        self.media_session_id.store(0, Ordering::Relaxed);
        let prev_vol = self.status_tx.borrow().volume;
        let _ = self.status_tx.send(RemoteStatus {
            state: RemoteState::Loading,
            position_ms,
            volume: prev_vol,
            media_id: Some(media.id.clone()),
        });

        let mut meta = json!({
            "metadataType": 3,
            "title": media.title,
            "artist": media.artist,
        });
        if let Some(ref album) = media.album {
            meta["albumName"] = Value::String(album.clone());
        }
        if let Some(ref img) = media.image_url {
            meta["images"] = json!([{ "url": img }]);
        }
        let mut media_obj = json!({
            "contentId": media.url,
            "contentUrl": media.url,
            "contentType": media.content_type,
            "streamType": if media.live { "LIVE" } else { "BUFFERED" },
            "metadata": meta,
        });
        if media.duration_ms > 0 {
            media_obj["duration"] = json!(media.duration_ms as f64 / 1000.0);
        }

        let reply = self
            .request(
                &self.transport_id,
                NS_MEDIA,
                json!({
                    "type": "LOAD",
                    "sessionId": self.session_id,
                    "autoplay": play,
                    "currentTime": position_ms.max(0) as f64 / 1000.0,
                    "media": media_obj,
                }),
                Duration::from_secs(12),
            )
            .await?;

        let rtype = reply.get("type").and_then(Value::as_str).unwrap_or("");
        if rtype == "LOAD_FAILED" || rtype == "INVALID_REQUEST" {
            let mut st = self.status_tx.borrow().clone();
            st.state = RemoteState::Error;
            let _ = self.status_tx.send(st);
            return Err(CastError::Protocol(format!("Chromecast rejected media ({rtype})")));
        }
        Ok(())
    }

    pub async fn play(&self) -> Result<(), CastError> {
        self.media_command("PLAY", None).await
    }

    pub async fn pause(&self) -> Result<(), CastError> {
        self.media_command("PAUSE", None).await
    }

    pub async fn seek(&self, position_ms: i64) -> Result<(), CastError> {
        self.media_command("SEEK", Some(("currentTime", json!(position_ms.max(0) as f64 / 1000.0))))
            .await
    }

    pub async fn stop(&self) -> Result<(), CastError> {
        self.media_command("STOP", None).await
    }

    pub async fn set_volume(&self, level: f32) -> Result<(), CastError> {
        let clamped = level.clamp(0.0, 1.0);
        let _ = self
            .request(
                RECEIVER_ID,
                NS_RECEIVER,
                json!({ "type": "SET_VOLUME", "volume": { "level": f64::from(clamped) } }),
                Duration::from_secs(5),
            )
            .await?;
        let mut st = self.status_tx.borrow().clone();
        st.volume = clamped;
        let _ = self.status_tx.send(st);
        Ok(())
    }

    pub async fn close(mut self) {
        let _ = self
            .send_raw(
                RECEIVER_ID,
                NS_RECEIVER,
                json!({
                    "type": "STOP",
                    "sessionId": self.session_id,
                    "requestId": self.req_id.fetch_add(1, Ordering::Relaxed),
                }),
            )
            .await;
        let _ = self
            .send_raw(RECEIVER_ID, NS_CONNECTION, json!({ "type": "CLOSE" }))
            .await;
        for h in self.tasks.drain(..) {
            h.abort();
        }
    }

    async fn media_command(&self, kind: &str, extra: Option<(&str, Value)>) -> Result<(), CastError> {
        let msid = self.media_session_id.load(Ordering::Relaxed);
        if msid == 0 {
            return Ok(());
        }
        let mut body = json!({
            "type": kind,
            "mediaSessionId": msid,
            "requestId": self.req_id.fetch_add(1, Ordering::Relaxed),
        });
        if let Some((k, v)) = extra {
            body[k] = v;
        }
        self.send_raw(&self.transport_id, NS_MEDIA, body).await
    }

    async fn request(
        &self,
        destination: &str,
        namespace: &str,
        mut payload: Value,
        wait: Duration,
    ) -> Result<Value, CastError> {
        let id = self.req_id.fetch_add(1, Ordering::Relaxed);
        payload["requestId"] = json!(id);
        let (tx, rx) = oneshot::channel();
        self.waiting.lock().await.insert(id, tx);
        if let Err(err) = self.send_raw(destination, namespace, payload).await {
            self.waiting.lock().await.remove(&id);
            return Err(err);
        }
        match timeout(wait, rx).await {
            Ok(Ok(val)) => Ok(val),
            Ok(Err(_)) => Err(CastError::Protocol("cast connection closed".into())),
            Err(_) => {
                self.waiting.lock().await.remove(&id);
                Err(CastError::Timeout)
            }
        }
    }

    async fn send_raw(
        &self,
        destination: &str,
        namespace: &str,
        payload: Value,
    ) -> Result<(), CastError> {
        let bytes = frames::encode_prefixed(SENDER_ID, destination, namespace, &payload.to_string());
        let mut w = self.writer.lock().await;
        w.write_all(&bytes).await?;
        w.flush().await?;
        Ok(())
    }
}

fn find_media_app(reply: &Value) -> Option<(String, String)> {
    let apps = reply.get("status")?.get("applications")?.as_array()?;
    let app = apps
        .iter()
        .find(|a| a.get("appId").and_then(Value::as_str) == Some(MEDIA_APP_ID))
        .or_else(|| apps.first())?;
    let tid = app.get("transportId")?.as_str()?.to_string();
    let sid = app.get("sessionId")?.as_str()?.to_string();
    Some((tid, sid))
}

async fn read_loop(
    mut reader: ReadHalf<TlsStream<TcpStream>>,
    writer: Arc<Mutex<WriteHalf<TlsStream<TcpStream>>>>,
    waiting: Arc<Mutex<HashMap<u32, oneshot::Sender<Value>>>>,
    media_session_id: Arc<AtomicI64>,
    status_tx: watch::Sender<RemoteStatus>,
) {
    let mut len_buf = [0u8; 4];
    loop {
        if reader.read_exact(&mut len_buf).await.is_err() {
            break;
        }
        let len = u32::from_be_bytes(len_buf) as usize;
        if len > MAX_FRAME {
            break;
        }
        let mut buf = vec![0u8; len];
        if reader.read_exact(&mut buf).await.is_err() {
            break;
        }
        let Ok(frame) = frames::decode(&buf) else {
            continue;
        };
        let Some(payload_str) = frame.payload else {
            continue;
        };
        let Ok(payload) = serde_json::from_str::<Value>(&payload_str) else {
            continue;
        };
        let msg_type = payload.get("type").and_then(Value::as_str).unwrap_or("");
        if frame.namespace == NS_HEARTBEAT && msg_type == "PING" {
            let pong = frames::encode_prefixed(
                SENDER_ID,
                &frame.source,
                NS_HEARTBEAT,
                r#"{"type":"PONG"}"#,
            );
            let mut w = writer.lock().await;
            let _ = w.write_all(&pong).await;
            continue;
        }
        if msg_type == "RECEIVER_STATUS" {
            if let Some(level) = payload
                .pointer("/status/volume/level")
                .and_then(Value::as_f64)
            {
                let mut st = status_tx.borrow().clone();
                st.volume = (level as f32).clamp(0.0, 1.0);
                let _ = status_tx.send(st);
            }
        } else if msg_type == "MEDIA_STATUS" {
            if let Some(item) = payload.pointer("/status/0") {
                if let Some(msid) = item.get("mediaSessionId").and_then(Value::as_i64) {
                    media_session_id.store(msid, Ordering::Relaxed);
                }
                let pstate = item.get("playerState").and_then(Value::as_str).unwrap_or("");
                let idle_reason = item.get("idleReason").and_then(Value::as_str).unwrap_or("");
                let pos_ms = item
                    .get("currentTime")
                    .and_then(Value::as_f64)
                    .map(|s| (s * 1000.0) as i64)
                    .unwrap_or_else(|| status_tx.borrow().position_ms);
                let state = match pstate {
                    "PLAYING" => RemoteState::Playing,
                    "PAUSED" => RemoteState::Paused,
                    "BUFFERING" => RemoteState::Buffering,
                    "IDLE" if idle_reason == "FINISHED" => RemoteState::Finished,
                    "IDLE" if idle_reason == "ERROR" => RemoteState::Error,
                    _ => status_tx.borrow().state,
                };
                let mut st = status_tx.borrow().clone();
                st.state = state;
                st.position_ms = pos_ms;
                let _ = status_tx.send(st);
            }
        }

        if let Some(id) = payload.get("requestId").and_then(Value::as_u64) {
            if let Some(tx) = waiting.lock().await.remove(&(id as u32)) {
                let _ = tx.send(payload);
            }
        }
    }
    let mut st = status_tx.borrow().clone();
    st.state = RemoteState::Gone;
    let _ = status_tx.send(st);
}
