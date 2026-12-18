use std::collections::{BTreeMap, HashMap};
use std::net::TcpListener as StdTcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tauri::{AppHandle, Emitter, Runtime, plugin::PluginApi};
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::{
    Error, LevelSlice, LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerStatus,
    SeekRequest,
};

type EventCallback = Arc<dyn Fn(PlayerEvent) + Send + Sync>;

#[derive(Clone)]
struct StreamEntry {
    url: String,
    headers: BTreeMap<String, String>,
}

struct ProxyState {
    entries: Mutex<HashMap<u64, StreamEntry>>,
    next_id: AtomicU64,
    client: reqwest::Client,
}

impl ProxyState {
    fn register(&self, url: String, headers: BTreeMap<String, String>) -> u64 {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        if let Ok(mut map) = self.entries.lock() {
            // Keep only the most recent streams so the map stays bounded.
            if map.len() >= 8 {
                let cutoff = id.saturating_sub(8);
                map.retain(|&k, _| k > cutoff);
            }
            map.insert(id, StreamEntry { url, headers });
        }
        id
    }

    fn get(&self, id: u64) -> Option<StreamEntry> {
        self.entries.lock().ok().and_then(|m| m.get(&id).cloned())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum DesktopCommand {
    #[serde(rename_all = "camelCase")]
    Load {
        url: String,
        video_id: Option<String>,
        start_position_ms: Option<i64>,
        duration_ms: Option<i64>,
        title: Option<String>,
        artist: Option<String>,
        album: Option<String>,
        artwork_url: Option<String>,
        crossfade_ms: Option<i64>,
    },
    Pause,
    Resume,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: i64,
    },
    Stop,
    SetVolume {
        volume: f64,
        muted: bool,
    },
}

pub fn init<R: Runtime, C: DeserializeOwned>(
    app: &AppHandle<R>,
    _api: PluginApi<R, C>,
) -> crate::Result<Player<R>> {
    let std_listener = StdTcpListener::bind("127.0.0.1:0").map_err(std::io::Error::other);
    let (port, proxy) = match std_listener {
        Ok(listener) => {
            let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
            let _ = listener.set_nonblocking(true);
            let proxy = Arc::new(ProxyState {
                entries: Mutex::new(HashMap::new()),
                next_id: AtomicU64::new(0),
                client: reqwest::Client::new(),
            });
            let proxy_bg = Arc::clone(&proxy);
            tauri::async_runtime::spawn(async move {
                let Ok(tokio_listener) = TcpListener::from_std(listener) else {
                    return;
                };
                loop {
                    let Ok((stream, _)) = tokio_listener.accept().await else {
                        break;
                    };
                    let state = Arc::clone(&proxy_bg);
                    tauri::async_runtime::spawn(async move {
                        let _ = handle_connection(stream, state).await;
                    });
                }
            });
            (port, proxy)
        }
        Err(_) => (
            0,
            Arc::new(ProxyState {
                entries: Mutex::new(HashMap::new()),
                next_id: AtomicU64::new(0),
                client: reqwest::Client::new(),
            }),
        ),
    };

    Ok(Player {
        app: app.clone(),
        port,
        proxy,
        state: Mutex::new(PlayerStatus {
            playback_state: "IDLE".into(),
            ..Default::default()
        }),
        handler: Mutex::new(None),
    })
}

pub struct Player<R: Runtime> {
    app: AppHandle<R>,
    port: u16,
    proxy: Arc<ProxyState>,
    state: Mutex<PlayerStatus>,
    handler: Mutex<Option<EventCallback>>,
}

impl<R: Runtime> Player<R> {
    fn emit_state(&self, st: &PlayerStatus) {
        if let Some(cb) = self.handler.lock().ok().and_then(|g| g.clone()) {
            cb(PlayerEvent::State {
                is_playing: st.is_playing,
                playback_state: st.playback_state.clone(),
                position_ms: st.position_ms,
                duration_ms: st.duration_ms,
                video_id: st.video_id.clone(),
            });
        }
    }

    fn emit_cmd(&self, cmd: DesktopCommand) {
        let _ = self.app.emit("spotibai-player://desktop-cmd", cmd);
    }

    pub fn report_event(&self, event: PlayerEvent) {
        if let PlayerEvent::State {
            is_playing,
            ref playback_state,
            position_ms,
            duration_ms,
            ref video_id,
        } = event
        {
            if let Ok(mut guard) = self.state.lock() {
                guard.is_playing = is_playing;
                guard.playback_state = playback_state.clone();
                guard.position_ms = position_ms;
                if duration_ms > 0 {
                    guard.duration_ms = duration_ms;
                }
                if video_id.is_some() {
                    guard.video_id = video_id.clone();
                }
                guard.error = None;
            }
        }
        if let Some(cb) = self.handler.lock().ok().and_then(|g| g.clone()) {
            cb(event);
        }
    }

    pub async fn register_event_handler<F>(&self, handler: F) -> crate::Result<()>
    where
        F: Fn(PlayerEvent) + Send + Sync + 'static,
    {
        if let Ok(mut slot) = self.handler.lock() {
            *slot = Some(Arc::new(handler));
        }
        Ok(())
    }

    pub async fn load_and_play(&self, req: LoadAndPlayRequest) -> crate::Result<PlayerStatus> {
        let playback_url = if self.port != 0 {
            let id = self.proxy.register(req.url, req.headers);
            format!("http://127.0.0.1:{}/stream/{id}", self.port)
        } else {
            req.url
        };

        let st = PlayerStatus {
            is_playing: false,
            playback_state: "BUFFERING".into(),
            position_ms: req.start_position_ms.unwrap_or(0).max(0),
            duration_ms: req.duration_ms.unwrap_or(0).max(0),
            video_id: req.video_id.clone(),
            title: req.title.clone(),
            error: None,
        };
        if let Ok(mut guard) = self.state.lock() {
            *guard = st.clone();
        }
        self.emit_cmd(DesktopCommand::Load {
            url: playback_url,
            video_id: req.video_id,
            start_position_ms: req.start_position_ms,
            duration_ms: req.duration_ms,
            title: req.title,
            artist: req.artist,
            album: req.album,
            artwork_url: req.artwork_url,
            crossfade_ms: req.crossfade_ms,
        });
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn pause(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = false;
            guard.clone()
        };
        self.emit_cmd(DesktopCommand::Pause);
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn resume(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = true;
            guard.clone()
        };
        self.emit_cmd(DesktopCommand::Resume);
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn seek(&self, req: SeekRequest) -> crate::Result<PlayerStatus> {
        let clamped = req.position_ms.max(0);
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.position_ms = clamped;
            guard.clone()
        };
        self.emit_cmd(DesktopCommand::Seek {
            position_ms: clamped,
        });
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn stop(&self) -> crate::Result<PlayerStatus> {
        let st = {
            let mut guard = self.state.lock().unwrap();
            guard.is_playing = false;
            guard.playback_state = "IDLE".into();
            guard.position_ms = 0;
            guard.clone()
        };
        self.emit_cmd(DesktopCommand::Stop);
        self.emit_state(&st);
        Ok(st)
    }

    pub async fn status(&self) -> crate::Result<PlayerStatus> {
        let _ = std::marker::PhantomData::<Error>;
        Ok(self.state.lock().unwrap().clone())
    }

    pub async fn set_navigation(&self, _req: NavigationRequest) -> crate::Result<()> {
        Ok(())
    }

    pub fn set_volume(&self, volume: f64, muted: bool) -> crate::Result<()> {
        self.emit_cmd(DesktopCommand::SetVolume { volume, muted });
        Ok(())
    }

    pub async fn take_levels(&self) -> crate::Result<Vec<LevelSlice>> {
        Ok(Vec::new())
    }
}

async fn handle_connection(mut stream: TcpStream, proxy: Arc<ProxyState>) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(2048);
    let mut tmp = [0u8; 1024];
    loop {
        let n = stream.read(&mut tmp).await?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&tmp[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") || buf.len() >= 16_384 {
            break;
        }
    }

    let req_text = String::from_utf8_lossy(&buf);
    let mut lines = req_text.lines();
    let Some(first_line) = lines.next() else {
        return Ok(());
    };
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut range_header = None;
    let mut origin = None;
    let mut req_headers = None;
    for line in lines {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim();
        let val = v.trim();
        if key.eq_ignore_ascii_case("range") {
            range_header = Some(val.to_string());
        } else if key.eq_ignore_ascii_case("origin") {
            origin = Some(val.to_string());
        } else if key.eq_ignore_ascii_case("access-control-request-headers") {
            req_headers = Some(val.to_string());
        }
    }
    let allow_origin = origin.as_deref().unwrap_or("*");

    if method == "OPTIONS" {
        let allow_headers = req_headers.as_deref().unwrap_or("Range");
        let resp = format!(
            "HTTP/1.1 204 No Content\r\n\
            Access-Control-Allow-Origin: {allow_origin}\r\n\
            Access-Control-Allow-Methods: GET, HEAD, OPTIONS\r\n\
            Access-Control-Allow-Headers: {allow_headers}\r\n\
            Access-Control-Allow-Private-Network: true\r\n\
            Access-Control-Max-Age: 86400\r\n\
            Vary: Origin\r\n\
            Connection: close\r\n\r\n"
        );
        stream.write_all(resp.as_bytes()).await?;
        return Ok(());
    }

    if method != "GET" && method != "HEAD" {
        write_simple_status(&mut stream, 405, "Method Not Allowed", allow_origin).await?;
        return Ok(());
    }

    let id = path
        .strip_prefix("/stream/")
        .and_then(|s| s.split('?').next())
        .and_then(|s| s.parse::<u64>().ok());
    let Some(entry) = id.and_then(|i| proxy.get(i)) else {
        write_simple_status(&mut stream, 404, "Not Found", allow_origin).await?;
        return Ok(());
    };

    if entry.url.starts_with("file://") {
        serve_local_file(
            &mut stream,
            &entry.url,
            range_header.as_deref(),
            method == "HEAD",
            allow_origin,
        )
        .await
    } else {
        serve_upstream(
            &mut stream,
            &proxy.client,
            &entry,
            range_header.as_deref(),
            method == "HEAD",
            allow_origin,
        )
        .await
    }
}

async fn serve_local_file(
    stream: &mut TcpStream,
    file_url: &str,
    range_header: Option<&str>,
    head_only: bool,
    allow_origin: &str,
) -> std::io::Result<()> {
    let Some(path) = url::Url::parse(file_url)
        .ok()
        .and_then(|u| u.to_file_path().ok())
    else {
        return write_simple_status(stream, 400, "Bad Request", allow_origin).await;
    };
    let Ok(mut file) = File::open(&path).await else {
        return write_simple_status(stream, 404, "Not Found", allow_origin).await;
    };
    let Ok(meta) = file.metadata().await else {
        return write_simple_status(stream, 500, "Internal Server Error", allow_origin).await;
    };
    let total = meta.len();
    let content_type = mime_for_path(&path);

    let (status_line, start, len, content_range) = match range_header.and_then(|r| parse_byte_range(r, total)) {
        Some((s, e)) => (
            "HTTP/1.1 206 Partial Content",
            s,
            e - s + 1,
            Some(format!("bytes {s}-{e}/{total}")),
        ),
        None => ("HTTP/1.1 200 OK", 0, total, None),
    };

    let mut head = format!(
        "{status_line}\r\n\
        Content-Type: {content_type}\r\n\
        Content-Length: {len}\r\n\
        Accept-Ranges: bytes\r\n\
        Access-Control-Allow-Origin: {allow_origin}\r\n\
        Access-Control-Allow-Private-Network: true\r\n\
        Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
        Vary: Origin\r\n\
        Connection: close\r\n"
    );
    if let Some(cr) = content_range {
        head.push_str(&format!("Content-Range: {cr}\r\n"));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    if head_only || len == 0 {
        return Ok(());
    }

    if start > 0 {
        file.seek(std::io::SeekFrom::Start(start)).await?;
    }
    let mut limited = file.take(len);
    let _ = tokio::io::copy(&mut limited, stream).await;
    Ok(())
}

async fn serve_upstream(
    stream: &mut TcpStream,
    client: &reqwest::Client,
    entry: &StreamEntry,
    range_header: Option<&str>,
    head_only: bool,
    allow_origin: &str,
) -> std::io::Result<()> {
    let mut req = if head_only {
        client.head(&entry.url)
    } else {
        client.get(&entry.url)
    };
    for (k, v) in &entry.headers {
        if !k.eq_ignore_ascii_case("host") && !k.eq_ignore_ascii_case("range") {
            req = req.header(k.as_str(), v.as_str());
        }
    }
    if let Some(range) = range_header {
        req = req.header("Range", range);
    }

    let Ok(mut resp) = req.send().await else {
        return write_simple_status(stream, 502, "Bad Gateway", allow_origin).await;
    };

    let status = resp.status();
    let reason = status.canonical_reason().unwrap_or("OK");
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\n\
        Access-Control-Allow-Origin: {allow_origin}\r\n\
        Access-Control-Allow-Private-Network: true\r\n\
        Access-Control-Expose-Headers: Content-Length, Content-Range, Accept-Ranges, Content-Type\r\n\
        Vary: Origin\r\n\
        Connection: close\r\n",
        status.as_u16()
    );
    for name in [
        "content-type",
        "content-length",
        "content-range",
        "accept-ranges",
    ] {
        if let Some(val) = resp.headers().get(name).and_then(|v| v.to_str().ok()) {
            head.push_str(&format!("{name}: {val}\r\n"));
        }
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    if head_only {
        return Ok(());
    }

    while let Ok(Some(chunk)) = resp.chunk().await {
        if stream.write_all(&chunk).await.is_err() {
            break;
        }
    }
    Ok(())
}

async fn write_simple_status(
    stream: &mut TcpStream,
    code: u16,
    reason: &str,
    allow_origin: &str,
) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\n\
        Content-Length: 0\r\n\
        Access-Control-Allow-Origin: {allow_origin}\r\n\
        Access-Control-Allow-Private-Network: true\r\n\
        Vary: Origin\r\n\
        Connection: close\r\n\r\n"
    );
    stream.write_all(resp.as_bytes()).await
}

fn parse_byte_range(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    if start_s.is_empty() {
        let suffix = end_s.parse::<u64>().ok()?;
        let len = suffix.min(total);
        return Some((total - len, total - 1));
    }
    let start = start_s.parse::<u64>().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_s.is_empty() {
        total - 1
    } else {
        end_s.parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end).then_some((start, end))
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("m4a" | "mp4") => "audio/mp4",
        Some("webm" | "opus") => "audio/webm",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::parse_byte_range;

    #[test]
    fn byte_range_parsing_handles_open_closed_and_suffix() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_byte_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_byte_range("bytes=-200", 1000), Some((800, 999)));
        assert_eq!(parse_byte_range("bytes=0-5000", 1000), Some((0, 999)));
        assert_eq!(parse_byte_range("bytes=1000-", 1000), None);
        assert_eq!(parse_byte_range("bytes=0-10", 0), None);
    }
}
