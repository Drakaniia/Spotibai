use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use spotibai_core::cast::chromecast::ChromecastClient;
use spotibai_core::cast::dlna::DlnaClient;
use spotibai_core::cast::server::{CastServer, CastSource};
use spotibai_core::cast::{CastKind, CastMedia, CastTarget, RemoteStatus, discovery};
use spotibai_core::catalog::types::Track;
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex as AsyncMutex;

use crate::playback::PlaybackController;

/// Where the player's transport intents go while a cast session mirrors the queue.
/// Implemented by the cast mirror; installed with `PlaybackController::set_output_route`.
pub trait OutputRoute: Send + Sync {
    /// The current track was (re)loaded at `position_ms`, playing or paused.
    fn on_track(&self, track: &Track, position_ms: i64, play: bool);
    /// The person paused or resumed.
    fn on_play_when_ready(&self, play: bool);
    /// The person seeked within the current track.
    fn on_seek(&self, position_ms: i64);
    /// Playback stopped or the queue ended.
    fn on_stop(&self);
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CastSnapshot {
    pub scanning: bool,
    pub connecting: bool,
    pub devices: Vec<CastTarget>,
    pub active: Option<CastTarget>,
    pub status: RemoteStatus,
    pub error: Option<String>,
}

impl Default for CastSnapshot {
    fn default() -> Self {
        Self {
            scanning: false,
            connecting: false,
            devices: Vec::new(),
            active: None,
            status: RemoteStatus::default(),
            error: None,
        }
    }
}

enum ActiveReceiver {
    Chromecast(Arc<ChromecastClient>),
    Dlna(Arc<DlnaClient>),
}

impl ActiveReceiver {
    fn local_ip(&self) -> IpAddr {
        match self {
            Self::Chromecast(c) => c.local_ip(),
            Self::Dlna(d) => d.local_ip(),
        }
        .unwrap_or(IpAddr::V4(Ipv4Addr::LOCALHOST))
    }

    async fn load(&self, media: &CastMedia, position_ms: i64, play: bool) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.load(media, position_ms, play).await,
            Self::Dlna(d) => d.load(media, position_ms, play).await,
        }
        .map_err(|e| e.to_string())
    }

    async fn play(&self) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.play().await,
            Self::Dlna(d) => d.play().await,
        }
        .map_err(|e| e.to_string())
    }

    async fn pause(&self) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.pause().await,
            Self::Dlna(d) => d.pause().await,
        }
        .map_err(|e| e.to_string())
    }

    async fn seek(&self, position_ms: i64) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.seek(position_ms).await,
            Self::Dlna(d) => d.seek(position_ms).await,
        }
        .map_err(|e| e.to_string())
    }

    async fn stop(&self) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.stop().await,
            Self::Dlna(d) => d.stop().await,
        }
        .map_err(|e| e.to_string())
    }

    async fn set_volume(&self, level: f32) -> Result<(), String> {
        match self {
            Self::Chromecast(c) => c.set_volume(level).await,
            Self::Dlna(d) => d.set_volume(level).await,
        }
        .map_err(|e| e.to_string())
    }

    async fn close(self) {
        match self {
            Self::Chromecast(c) => {
                if let Ok(owned) = Arc::try_unwrap(c) {
                    owned.close().await;
                }
            }
            Self::Dlna(d) => {
                if let Ok(owned) = Arc::try_unwrap(d) {
                    owned.close().await;
                }
            }
        }
    }
}

#[derive(Clone)]
pub struct CastController {
    inner: Arc<CastInner>,
}

struct CastInner {
    app: AppHandle,
    playback: PlaybackController,
    snapshot: Mutex<CastSnapshot>,
    receiver: AsyncMutex<Option<ActiveReceiver>>,
    server: AsyncMutex<Option<Arc<CastServer>>>,
    watcher: AsyncMutex<Option<tauri::async_runtime::JoinHandle<()>>>,
}

impl CastController {
    pub fn new(app: AppHandle, playback: PlaybackController) -> Self {
        Self {
            inner: Arc::new(CastInner {
                app,
                playback,
                snapshot: Mutex::new(CastSnapshot::default()),
                receiver: AsyncMutex::new(None),
                server: AsyncMutex::new(None),
                watcher: AsyncMutex::new(None),
            }),
        }
    }

    pub fn snapshot(&self) -> CastSnapshot {
        self.inner.snapshot.lock().unwrap().clone()
    }

    fn emit(&self) {
        let snap = self.snapshot();
        let _ = self.inner.app.emit("cast://state", snap);
    }

    pub async fn scan(&self) -> Result<Vec<CastTarget>, String> {
        {
            let mut s = self.inner.snapshot.lock().unwrap();
            if s.scanning {
                return Ok(s.devices.clone());
            }
            s.scanning = true;
            s.error = None;
        }
        self.emit();

        let http = self.inner.playback.http_client().clone();
        let found = discovery::discover(&http, Duration::from_secs(4)).await;

        {
            let mut s = self.inner.snapshot.lock().unwrap();
            s.scanning = false;
            s.devices = found.clone();
        }
        self.emit();
        Ok(found)
    }

    pub async fn connect(&self, target: CastTarget) -> Result<CastSnapshot, String> {
        self.disconnect().await;
        {
            let mut s = self.inner.snapshot.lock().unwrap();
            s.connecting = true;
            s.error = None;
        }
        self.emit();

        let server = self.ensure_server().await?;
        let http = self.inner.playback.http_client().clone();
        let receiver_res: Result<ActiveReceiver, String> = match target.kind {
            CastKind::Chromecast => {
                let port = if target.port == 0 { 8009 } else { target.port };
                ChromecastClient::connect(&target.host, port)
                    .await
                    .map(|c| ActiveReceiver::Chromecast(Arc::new(c)))
                    .map_err(|e| e.to_string())
            }
            CastKind::Dlna => {
                let Some(transport) = target.transport_url.clone() else {
                    return Err("DLNA target is missing AVTransport URL".into());
                };
                Ok(ActiveReceiver::Dlna(Arc::new(DlnaClient::new(
                    http,
                    transport,
                    target.rendering_url.clone(),
                ))))
            }
        };

        let receiver = match receiver_res {
            Ok(r) => r,
            Err(err) => {
                {
                    let mut s = self.inner.snapshot.lock().unwrap();
                    s.connecting = false;
                    s.error = Some(err.clone());
                }
                self.emit();
                return Err(err);
            }
        };

        let mut rx = match &receiver {
            ActiveReceiver::Chromecast(c) => c.status(),
            ActiveReceiver::Dlna(d) => d.status(),
        };

        *self.inner.receiver.lock().await = Some(receiver);
        {
            let mut s = self.inner.snapshot.lock().unwrap();
            s.connecting = false;
            s.active = Some(target);
            s.status = rx.borrow().clone();
            s.error = None;
        }
        self.emit();

        let watch_ctrl = self.clone();
        let watch_handle = tauri::async_runtime::spawn(async move {
            while rx.changed().await.is_ok() {
                let st = rx.borrow().clone();
                let gone = st.state == spotibai_core::cast::RemoteState::Gone;
                {
                    let mut snap = watch_ctrl.inner.snapshot.lock().unwrap();
                    snap.status = st;
                }
                watch_ctrl.emit();
                if gone {
                    watch_ctrl.disconnect().await;
                    break;
                }
            }
        });
        *self.inner.watcher.lock().await = Some(watch_handle);

        self.inner
            .playback
            .set_output_route(Some(Arc::new(self.clone())));

        // Immediately push current playing track onto the receiver if one is loaded.
        if let Some((track, pos_ms, playing)) = self.inner.playback.current_track_for_cast() {
            let _ = server;
            self.on_track(&track, pos_ms, playing);
        }

        Ok(self.snapshot())
    }

    pub async fn disconnect(&self) {
        self.inner.playback.set_output_route(None);
        if let Some(h) = self.inner.watcher.lock().await.take() {
            h.abort();
        }
        if let Some(recv) = self.inner.receiver.lock().await.take() {
            recv.close().await;
        }
        {
            let mut s = self.inner.snapshot.lock().unwrap();
            s.connecting = false;
            s.active = None;
            s.status = RemoteStatus::default();
        }
        self.emit();
    }

    pub async fn set_volume(&self, level: f32) -> Result<(), String> {
        let guard = self.inner.receiver.lock().await;
        if let Some(ref recv) = *guard {
            recv.set_volume(level).await?;
        }
        Ok(())
    }

    async fn ensure_server(&self) -> Result<Arc<CastServer>, String> {
        let mut guard = self.inner.server.lock().await;
        if let Some(ref s) = *guard {
            return Ok(Arc::clone(s));
        }
        let srv = CastServer::start(self.inner.playback.http_client().clone())
            .await
            .map_err(|e| format!("cast server failed to start: {e}"))?;
        let arc = Arc::new(srv);
        *guard = Some(Arc::clone(&arc));
        Ok(arc)
    }

    async fn load_track_async(&self, track: Track, position_ms: i64, play: bool) {
        let Ok(server) = self.ensure_server().await else {
            return;
        };
        let resolved = match self.inner.playback.resolve_cast_source(&track).await {
            Ok(src) => src,
            Err(err) => {
                self.inner.snapshot.lock().unwrap().error = Some(err);
                self.emit();
                return;
            }
        };
        let (source, content_type, live) = match resolved {
            ResolvedCastAudio::File { path, content_type } => (
                CastSource::File {
                    path,
                    content_type: content_type.clone(),
                },
                content_type,
                false,
            ),
            ResolvedCastAudio::Web {
                url,
                headers,
                content_type,
                live,
            } => (
                CastSource::Web {
                    url,
                    headers,
                    content_type: content_type.clone(),
                },
                content_type,
                live,
            ),
        };

        let guard = self.inner.receiver.lock().await;
        let Some(ref recv) = *guard else {
            return;
        };
        let url = server.publish(source, recv.local_ip());
        let artist = track
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let media = CastMedia {
            id: track.video_id.clone(),
            url,
            content_type,
            title: track.title.clone(),
            artist,
            album: track.album.as_ref().map(|a| a.name.clone()),
            image_url: track.thumbnail.clone(),
            duration_ms: track.duration_sec.map(|s| i64::from(s) * 1000).unwrap_or(0),
            live,
        };
        if let Err(err) = recv.load(&media, position_ms, play).await {
            self.inner.snapshot.lock().unwrap().error = Some(err);
            self.emit();
        }
    }
}

pub enum ResolvedCastAudio {
    File {
        path: PathBuf,
        content_type: String,
    },
    Web {
        url: String,
        headers: std::collections::BTreeMap<String, String>,
        content_type: String,
        live: bool,
    },
}

impl OutputRoute for CastController {
    fn on_track(&self, track: &Track, position_ms: i64, play: bool) {
        let ctrl = self.clone();
        let track = track.clone();
        tauri::async_runtime::spawn(async move {
            ctrl.load_track_async(track, position_ms, play).await;
        });
    }

    fn on_play_when_ready(&self, play: bool) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            let guard = ctrl.inner.receiver.lock().await;
            if let Some(ref recv) = *guard {
                let _ = if play { recv.play().await } else { recv.pause().await };
            }
        });
    }

    fn on_seek(&self, position_ms: i64) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            let guard = ctrl.inner.receiver.lock().await;
            if let Some(ref recv) = *guard {
                let _ = recv.seek(position_ms).await;
            }
        });
    }

    fn on_stop(&self) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            let guard = ctrl.inner.receiver.lock().await;
            if let Some(ref recv) = *guard {
                let _ = recv.stop().await;
            }
        });
    }
}
