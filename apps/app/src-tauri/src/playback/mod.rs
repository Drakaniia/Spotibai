// Rust-owned playback controller driving `plugins/player` (SPEC §5.1, §7).
// Owns queue state, stream resolution, single-retry expiry recovery, and lock-screen commands.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use spotibai_core::catalog::types::{Track, TrackSource};
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::innertube::potoken::PoTokenPair;
use spotibai_core::library::LibraryStore;
use spotibai_core::local_audio::{AudioInfo, probe_audio_file};
use spotibai_core::podcasts::PodcastEpisode;
use spotibai_core::queue::state::{QueueSnapshot, QueueState, QueueStep, RepeatMode};
use spotibai_core::radio::{RadioStation, is_radio_id};
use spotibai_core::stats::{ListenRecorder, RecordedListen};
use spotibai_core::together::{LocalPlayerSnapshot, RoomTrack};
use tauri::{AppHandle, Emitter};
use crate::cast::{OutputRoute, ResolvedCastAudio};
use crate::downloads::DownloadManager;
use tauri_plugin_spotibai_player::{
    LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerExt, SeekRequest,
};

mod autoplay;
mod cast_source;
mod events;
mod queue;
mod state;
mod transport;

use state::{FailureRecovery, PlaybackState};
pub use state::{PlayerHydration, PlayerStateSnapshot};

#[derive(Clone)]
pub struct PlaybackController {
    inner: Arc<PlaybackInner>,
}

struct PlaybackInner {
    app: AppHandle,
    innertube: InnertubeClient,
    library: Arc<LibraryStore>,
    downloads: DownloadManager,
    state: Mutex<PlaybackState>,
    output_route: Mutex<Option<Arc<dyn OutputRoute>>>,
}

impl PlaybackController {
    pub fn new(
        app: AppHandle,
        innertube: InnertubeClient,
        library: Arc<LibraryStore>,
        downloads: DownloadManager,
    ) -> Self {
        let (volume, muted) = library.get_volume().unwrap_or((1.0, false));
        let controller = Self {
            inner: Arc::new(PlaybackInner {
                app,
                innertube,
                library,
                downloads,
                state: Mutex::new(PlaybackState {
                    volume,
                    muted,
                    ..PlaybackState::default()
                }),
                output_route: Mutex::new(None),
            }),
        };

        let listener_ctrl = controller.clone();
        tauri::async_runtime::spawn(async move {
            let event_ctrl = listener_ctrl.clone();
            if let Err(err) = listener_ctrl
                .inner
                .app
                .player()
                .register_event_handler(move |event| {
                    let ctrl = event_ctrl.clone();
                    tauri::async_runtime::spawn(async move {
                        ctrl.on_native_event(event).await;
                    });
                })
                .await
            {
                eprintln!("[spotibai] failed to register native player listener: {err}");
            }
        });

        controller
    }

    pub fn hydration(&self) -> PlayerHydration {
        let st = self.inner.state.lock().unwrap();
        #[cfg(desktop)]
        let _ = self.inner.app.player().set_volume(st.volume, st.muted);
        PlayerHydration {
            state: st.snapshot(),
            queue: st.queue.snapshot(),
        }
    }

    pub fn local_together_snapshot(&self) -> LocalPlayerSnapshot {
        let st = self.inner.state.lock().unwrap();
        let current = st.queue.current_track();
        let current_id = current.map(|t| t.video_id.clone());
        let current_track = current.and_then(RoomTrack::from_track);
        let q = st.queue.snapshot();
        let start = q.current_index.map(|i| i + 1).unwrap_or(0);
        let upcoming = q
            .entries
            .into_iter()
            .skip(start)
            .filter_map(|e| RoomTrack::from_track(&e.track))
            .take(10)
            .collect();
        LocalPlayerSnapshot {
            current_id,
            current_track,
            upcoming,
            playing: st.playing,
            buffering: st.buffering,
            position_ms: st.position_ms,
        }
    }

    pub fn set_po_token(&self, token: Option<PoTokenPair>) {
        self.inner.state.lock().unwrap().po_token = token;
    }

    pub fn http_client(&self) -> &spotibai_core::innertube::HttpClient {
        self.inner.innertube.http()
    }

    pub fn set_output_route(&self, route: Option<Arc<dyn OutputRoute>>) {
        let active = route.is_some();
        *self.inner.output_route.lock().unwrap() = route;
        #[cfg(desktop)]
        {
            let (vol, muted) = {
                let st = self.inner.state.lock().unwrap();
                (st.volume, st.muted)
            };
            // Mute local audio while casting so sound comes only from the receiver.
            let _ = self.inner.app.player().set_volume(vol, muted || active);
        }
    }

    pub fn current_track_for_cast(&self) -> Option<(Track, i64, bool)> {
        let st = self.inner.state.lock().unwrap();
        let track = st.queue.current_track()?.clone();
        Some((track, st.position_ms, st.playing))
    }

    fn current_route(&self) -> Option<Arc<dyn OutputRoute>> {
        self.inner.output_route.lock().unwrap().clone()
    }

    fn persist_listen(&self, listen: Option<RecordedListen>) {
        let Some(listen) = listen else { return };
        if let Ok(row_id) = self.inner.library.record_listen(&listen) {
            if listen.record_id.is_none() {
                let mut st = self.inner.state.lock().unwrap();
                st.recorder.set_record_id(&listen.track.video_id, row_id);
            }
        }
    }

    fn emit_state(&self, snap: PlayerStateSnapshot) {
        let song = snap.current_track.as_ref().map(|t| {
            let artist = t
                .artists
                .iter()
                .map(|a| a.name.as_str())
                .filter(|n| !n.is_empty())
                .collect::<Vec<_>>()
                .join(", ");
            if artist.is_empty() {
                t.title.clone()
            } else {
                format!("{} — {}", t.title, artist)
            }
        });
        crate::tray::update_state(song, snap.playing);
        let _ = self.inner.app.emit("player://state", snap);
    }

    fn emit_queue(&self, snap: QueueSnapshot) {
        let _ = self.inner.app.emit("player://queue", snap);
    }

    fn emit_both(&self) {
        let (state_snap, queue_snap) = {
            let st = self.inner.state.lock().unwrap();
            (st.snapshot(), st.queue.snapshot())
        };
        self.emit_queue(queue_snap);
        self.emit_state(state_snap);
    }

    async fn sync_navigation(&self) {
        let nav = self.inner.state.lock().unwrap().nav();
        let _ = self.inner.app.player().set_navigation(nav).await;
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
