// Rust-owned playback controller driving `plugins/player` (SPEC §5.1, §7).
// Owns queue state, stream resolution, single-retry expiry recovery, and lock-screen commands.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use spotibai_core::catalog::types::Track;
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::innertube::potoken::PoTokenPair;
use spotibai_core::library::LibraryStore;
use spotibai_core::queue::state::{QueueSnapshot, QueueState, QueueStep, RepeatMode};
use tauri::{AppHandle, Emitter};
use tauri_plugin_spotibai_player::{
    LoadAndPlayRequest, NavigationRequest, PlayerEvent, PlayerExt, SeekRequest,
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStateSnapshot {
    pub current_track: Option<Track>,
    pub current_index: Option<usize>,
    pub playing: bool,
    pub buffering: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub source_title: String,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHydration {
    pub state: PlayerStateSnapshot,
    pub queue: QueueSnapshot,
}

#[derive(Default)]
struct PlaybackState {
    queue: QueueState,
    playing: bool,
    buffering: bool,
    position_ms: i64,
    duration_ms: i64,
    error: Option<String>,
    playback_gen: u64,
    ended_gen: Option<u64>,
    retried_this_track: bool,
    po_token: Option<PoTokenPair>,
}

#[derive(Debug, PartialEq, Eq)]
enum FailureRecovery {
    Ignore,
    Retry {
        track: Track,
        new_gen: u64,
        resume_ms: Option<i64>,
    },
    Skip {
        track: Track,
        new_gen: u64,
    },
    Stop,
}

impl PlaybackState {
    fn snapshot(&self) -> PlayerStateSnapshot {
        PlayerStateSnapshot {
            current_track: self.queue.current_track().cloned(),
            current_index: self.queue.current_index(),
            playing: self.playing,
            buffering: self.buffering,
            position_ms: self.position_ms,
            duration_ms: self.duration_ms,
            source_title: self.queue.source_title().to_string(),
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat(),
            error: self.error.clone(),
        }
    }

    fn nav(&self) -> NavigationRequest {
        NavigationRequest {
            has_next: self.queue.has_next(),
            has_previous: self.queue.has_previous(),
        }
    }

    fn plan_failure_recovery(
        &mut self,
        gen_id: u64,
        video_id: &str,
        reason: String,
    ) -> FailureRecovery {
        if self.playback_gen != gen_id {
            return FailureRecovery::Ignore;
        }
        if self
            .queue
            .current_track()
            .is_none_or(|t| t.video_id != video_id)
        {
            return FailureRecovery::Ignore;
        }
        if !self.retried_this_track {
            self.retried_this_track = true;
            self.playback_gen += 1;
            self.ended_gen = None;
            self.playing = false;
            self.buffering = true;
            self.error = None;
            let resume_ms = (self.position_ms > 2_000).then_some(self.position_ms);
            let track = self.queue.current_track().unwrap().clone();
            return FailureRecovery::Retry {
                track,
                new_gen: self.playback_gen,
                resume_ms,
            };
        }
        // Already retried once: advance past the broken track (never infinite-loop Repeat One).
        match self.queue.next(false) {
            QueueStep::Play { track, .. } if track.video_id != video_id => {
                self.playback_gen += 1;
                self.ended_gen = None;
                self.retried_this_track = false;
                self.playing = false;
                self.buffering = true;
                self.position_ms = 0;
                self.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                self.error = Some(reason);
                FailureRecovery::Skip {
                    track,
                    new_gen: self.playback_gen,
                }
            }
            _ => {
                self.playing = false;
                self.buffering = false;
                self.error = Some(reason);
                FailureRecovery::Stop
            }
        }
    }
}

#[derive(Clone)]
pub struct PlaybackController {
    inner: Arc<PlaybackInner>,
}

struct PlaybackInner {
    app: AppHandle,
    innertube: InnertubeClient,
    library: Arc<LibraryStore>,
    state: Mutex<PlaybackState>,
}

impl PlaybackController {
    pub fn new(app: AppHandle, innertube: InnertubeClient, library: Arc<LibraryStore>) -> Self {
        let controller = Self {
            inner: Arc::new(PlaybackInner {
                app,
                innertube,
                library,
                state: Mutex::new(PlaybackState::default()),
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
        PlayerHydration {
            state: st.snapshot(),
            queue: st.queue.snapshot(),
        }
    }

    pub fn set_po_token(&self, token: Option<PoTokenPair>) {
        self.inner.state.lock().unwrap().po_token = token;
    }

    fn emit_state(&self, snap: PlayerStateSnapshot) {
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

    pub async fn play_context(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        source_title: String,
    ) -> Result<(), String> {
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            match st.queue.play_context(tracks, start_index, source_title) {
                Some(track) => {
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Some((track, st.playback_gen))
                }
                None => {
                    st.playing = false;
                    st.buffering = false;
                    st.position_ms = 0;
                    st.duration_ms = 0;
                    st.error = None;
                    st.playback_gen += 1;
                    None
                }
            }
        };
        self.emit_both();
        if let Some((track, gen_id)) = next {
            self.spawn_resolve_and_play(gen_id, track, None, false);
        } else {
            let _ = self.inner.app.player().stop().await;
        }
        Ok(())
    }

    pub async fn play_track(&self, track: Track, source_title: String) -> Result<(), String> {
        let (track, gen_id) = {
            let mut st = self.inner.state.lock().unwrap();
            let track = st.queue.play_one_off(track, source_title);
            st.playback_gen += 1;
            st.ended_gen = None;
            st.retried_this_track = false;
            st.playing = false;
            st.buffering = true;
            st.position_ms = 0;
            st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
            st.error = None;
            (track, st.playback_gen)
        };
        self.emit_both();
        self.spawn_resolve_and_play(gen_id, track, None, false);
        Ok(())
    }

    pub async fn enqueue(&self, track: Track, play_next: bool) -> Result<(), String> {
        let started = {
            let mut st = self.inner.state.lock().unwrap();
            if let Some(first) = st.queue.enqueue(track, play_next) {
                st.playback_gen += 1;
                st.ended_gen = None;
                st.retried_this_track = false;
                st.playing = false;
                st.buffering = true;
                st.position_ms = 0;
                st.duration_ms = first.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                st.error = None;
                Some((first, st.playback_gen))
            } else {
                None
            }
        };
        self.emit_both();
        if let Some((first, gen_id)) = started {
            self.spawn_resolve_and_play(gen_id, first, None, false);
        } else {
            self.sync_navigation().await;
        }
        Ok(())
    }

    pub async fn jump(&self, target_index: usize) -> Result<(), String> {
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            let Some(track) = st.queue.jump(target_index) else {
                return Ok(());
            };
            st.playback_gen += 1;
            st.ended_gen = None;
            st.retried_this_track = false;
            st.playing = false;
            st.buffering = true;
            st.position_ms = 0;
            st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
            st.error = None;
            (track, st.playback_gen)
        };
        self.emit_both();
        self.spawn_resolve_and_play(next.1, next.0, None, false);
        Ok(())
    }

    pub async fn remove_queue_item(&self, index: usize) -> Result<(), String> {
        let step = {
            let mut st = self.inner.state.lock().unwrap();
            let step = st.queue.remove(index);
            match step {
                Some(QueueStep::Play { track, .. }) => {
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Some(Ok((track, st.playback_gen)))
                }
                Some(QueueStep::Stop) => {
                    st.playback_gen += 1;
                    st.playing = false;
                    st.buffering = false;
                    st.position_ms = 0;
                    st.duration_ms = 0;
                    st.error = None;
                    Some(Err(()))
                }
                _ => None,
            }
        };
        self.emit_both();
        match step {
            Some(Ok((track, gen_id))) => self.spawn_resolve_and_play(gen_id, track, None, false),
            Some(Err(())) => {
                let _ = self.inner.app.player().stop().await;
            }
            None => self.sync_navigation().await,
        }
        Ok(())
    }

    pub async fn toggle_play(&self) -> Result<(), String> {
        let (is_playing, has_track) = {
            let st = self.inner.state.lock().unwrap();
            (st.playing, st.queue.current_track().is_some())
        };
        if !has_track {
            return Ok(());
        }
        if is_playing {
            self.pause().await
        } else {
            self.resume().await
        }
    }

    pub async fn pause(&self) -> Result<(), String> {
        let status = self
            .inner
            .app
            .player()
            .pause()
            .await
            .map_err(|e| e.to_string())?;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.playing = status.is_playing;
            st.buffering = status.playback_state == "BUFFERING";
            st.snapshot()
        };
        self.emit_state(snap);
        Ok(())
    }

    pub async fn resume(&self) -> Result<(), String> {
        let status = self
            .inner
            .app
            .player()
            .resume()
            .await
            .map_err(|e| e.to_string())?;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.playing = status.is_playing;
            st.buffering = status.playback_state == "BUFFERING";
            st.snapshot()
        };
        self.emit_state(snap);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let _ = self.inner.app.player().stop().await;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.playback_gen += 1;
            st.playing = false;
            st.buffering = false;
            st.position_ms = 0;
            st.snapshot()
        };
        self.emit_state(snap);
        Ok(())
    }

    pub async fn seek(&self, position_ms: i64) -> Result<(), String> {
        let clamped = position_ms.max(0);
        let status = self
            .inner
            .app
            .player()
            .seek(SeekRequest {
                position_ms: clamped,
            })
            .await
            .map_err(|e| e.to_string())?;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.position_ms = if status.position_ms > 0 {
                status.position_ms
            } else {
                clamped
            };
            st.snapshot()
        };
        self.emit_state(snap);
        Ok(())
    }

    pub async fn skip_next(&self) -> Result<(), String> {
        self.advance_queue(false).await
    }

    pub async fn skip_previous(&self) -> Result<(), String> {
        let action = {
            let mut st = self.inner.state.lock().unwrap();
            let pos_sec = (st.position_ms as f64) / 1000.0;
            match st.queue.previous(pos_sec) {
                QueueStep::RestartCurrent => Some(Err(true)),
                QueueStep::Play { track, .. } => {
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Some(Ok((track, st.playback_gen)))
                }
                QueueStep::Stop => Some(Err(false)),
            }
        };
        match action {
            Some(Ok((track, gen_id))) => {
                self.emit_both();
                self.spawn_resolve_and_play(gen_id, track, None, false);
            }
            Some(Err(true)) => {
                self.seek(0).await?;
                let _ = self.resume().await;
            }
            Some(Err(false)) | None => {}
        }
        Ok(())
    }

    pub async fn toggle_shuffle(&self) -> Result<(), String> {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.queue.toggle_shuffle();
        }
        self.emit_both();
        self.sync_navigation().await;
        Ok(())
    }

    pub async fn cycle_repeat(&self) -> Result<(), String> {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.queue.cycle_repeat();
        }
        self.emit_both();
        self.sync_navigation().await;
        Ok(())
    }

    async fn advance_queue(&self, auto_advance: bool) -> Result<(), String> {
        let action = {
            let mut st = self.inner.state.lock().unwrap();
            match st.queue.next(auto_advance) {
                QueueStep::RestartCurrent => Ok(None),
                QueueStep::Play { track, .. } => {
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Ok(Some((track, st.playback_gen)))
                }
                QueueStep::Stop => {
                    st.playing = false;
                    st.buffering = false;
                    Err(())
                }
            }
        };

        match action {
            Ok(Some((track, gen_id))) => {
                self.emit_both();
                self.spawn_resolve_and_play(gen_id, track, None, false);
            }
            Ok(None) => {
                self.seek(0).await?;
                let _ = self.resume().await;
            }
            Err(()) => {
                self.emit_both();
                let _ = self.inner.app.player().stop().await;
            }
        }
        Ok(())
    }

    fn spawn_resolve_and_play(
        &self,
        gen_id: u64,
        track: Track,
        resume_ms: Option<i64>,
        is_retry: bool,
    ) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            if !is_retry {
                let _ = ctrl.inner.library.record_play(&track);
            }

            let po_token = ctrl.inner.state.lock().unwrap().po_token.clone();
            let resolved = ctrl
                .inner
                .innertube
                .resolve_stream(&track.video_id, po_token.as_ref())
                .await;

            let (nav, still_current) = {
                let st = ctrl.inner.state.lock().unwrap();
                (st.nav(), st.playback_gen == gen_id)
            };
            if !still_current {
                return;
            }

            match resolved {
                Ok(stream) => {
                    let artist = track
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let req = LoadAndPlayRequest {
                        url: stream.url,
                        video_id: Some(track.video_id.clone()),
                        title: Some(track.title.clone()),
                        artist: (!artist.is_empty()).then_some(artist),
                        album: track.album.as_ref().map(|a| a.name.clone()),
                        artwork_url: track.thumbnail.clone(),
                        duration_ms: track.duration_sec.map(|s| s as i64 * 1000),
                        start_position_ms: resume_ms,
                        headers: stream.headers,
                        has_next: nav.has_next,
                        has_previous: nav.has_previous,
                        evict_cache: is_retry,
                    };
                    if let Err(err) = ctrl.inner.app.player().load_and_play(req).await {
                        ctrl.handle_track_failure(
                            gen_id,
                            &track.video_id,
                            format!("player error: {err}"),
                        )
                        .await;
                    }
                }
                Err(err) => {
                    ctrl.handle_track_failure(
                        gen_id,
                        &track.video_id,
                        format!("stream resolve failed: {err}"),
                    )
                    .await;
                }
            }
        });
    }

    /// Re-resolves once on stream expiry (HTTP 403) or playback error before skipping (SPEC §7).
    async fn handle_track_failure(&self, gen_id: u64, video_id: &str, reason: String) {
        let recovery = self
            .inner
            .state
            .lock()
            .unwrap()
            .plan_failure_recovery(gen_id, video_id, reason);

        match recovery {
            FailureRecovery::Ignore => {}
            FailureRecovery::Retry {
                track,
                new_gen,
                resume_ms,
            } => {
                self.emit_both();
                self.spawn_resolve_and_play(new_gen, track, resume_ms, true);
            }
            FailureRecovery::Skip { track, new_gen } => {
                self.emit_both();
                self.spawn_resolve_and_play(new_gen, track, None, false);
            }
            FailureRecovery::Stop => {
                self.emit_both();
                let _ = self.inner.app.player().stop().await;
            }
        }
    }

    async fn on_native_event(&self, event: PlayerEvent) {
        match event {
            PlayerEvent::State {
                is_playing,
                playback_state,
                position_ms,
                duration_ms,
                video_id,
            } => {
                let snap = {
                    let mut st = self.inner.state.lock().unwrap();
                    if let (Some(ev_id), Some(cur)) =
                        (video_id.as_deref(), st.queue.current_track())
                    {
                        if ev_id != cur.video_id {
                            return;
                        }
                    }
                    st.playing = is_playing;
                    st.buffering = playback_state == "BUFFERING";
                    st.position_ms = position_ms.max(0);
                    if duration_ms > 0 {
                        st.duration_ms = duration_ms;
                    }
                    if playback_state == "READY" && is_playing {
                        st.error = None;
                        if position_ms >= 10_000 {
                            st.retried_this_track = false;
                        }
                    }
                    st.snapshot()
                };
                self.emit_state(snap);
            }
            PlayerEvent::Ended { video_id } => {
                let should_advance = {
                    let mut st = self.inner.state.lock().unwrap();
                    if st.ended_gen == Some(st.playback_gen) {
                        false
                    } else if let (Some(ev_id), Some(cur)) =
                        (video_id.as_deref(), st.queue.current_track())
                    {
                        if ev_id == cur.video_id {
                            st.ended_gen = Some(st.playback_gen);
                            true
                        } else {
                            false
                        }
                    } else {
                        st.ended_gen = Some(st.playback_gen);
                        true
                    }
                };
                if should_advance {
                    let _ = self.advance_queue(true).await;
                }
            }
            PlayerEvent::Error {
                video_id,
                http_status,
                code,
                message,
            } => {
                let (gen_id, active_id) = {
                    let st = self.inner.state.lock().unwrap();
                    (
                        st.playback_gen,
                        st.queue.current_track().map(|t| t.video_id.clone()),
                    )
                };
                let Some(active_id) = active_id else {
                    return;
                };
                if let Some(ref ev_id) = video_id {
                    if ev_id != &active_id {
                        return;
                    }
                }
                let reason = match http_status {
                    Some(status) => format!("HTTP {status} ({code}): {message}"),
                    None => format!("{code}: {message}"),
                };
                self.handle_track_failure(gen_id, &active_id, reason).await;
            }
            PlayerEvent::RemoteCommand { command } => match command.as_str() {
                "next" => {
                    let _ = self.skip_next().await;
                }
                "previous" => {
                    let _ = self.skip_previous().await;
                }
                "play" => {
                    let _ = self.resume().await;
                }
                "pause" => {
                    let _ = self.pause().await;
                }
                "stop" => {
                    let _ = self.stop().await;
                }
                _ => {}
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotibai_core::catalog::types::ArtistRef;

    fn sample_track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: vec![ArtistRef {
                name: "Artist".into(),
                id: None,
            }],
            album: None,
            duration_sec: Some(200),
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn retries_once_with_resume_position_then_skips_and_stops() {
        let mut st = PlaybackState::default();
        st.queue
            .play_context(vec![sample_track("a"), sample_track("b")], 0, "Album".into());
        st.playback_gen = 1;
        st.position_ms = 35_000;

        // Stale generation is ignored.
        assert_eq!(
            st.plan_failure_recovery(0, "a", "HTTP 403".into()),
            FailureRecovery::Ignore
        );

        // First 403 mid-track retries once and preserves resume position.
        assert_eq!(
            st.plan_failure_recovery(1, "a", "HTTP 403".into()),
            FailureRecovery::Retry {
                track: sample_track("a"),
                new_gen: 2,
                resume_ms: Some(35_000),
            }
        );

        // Second failure on same track skips to track "b".
        assert_eq!(
            st.plan_failure_recovery(2, "a", "HTTP 403".into()),
            FailureRecovery::Skip {
                track: sample_track("b"),
                new_gen: 3,
            }
        );

        // Last track: retries once, then stops with error.
        assert_eq!(
            st.plan_failure_recovery(3, "b", "HTTP 403".into()),
            FailureRecovery::Retry {
                track: sample_track("b"),
                new_gen: 4,
                resume_ms: None,
            }
        );
        assert_eq!(
            st.plan_failure_recovery(4, "b", "HTTP 403".into()),
            FailureRecovery::Stop
        );
        assert_eq!(st.error.as_deref(), Some("HTTP 403"));
    }
}
