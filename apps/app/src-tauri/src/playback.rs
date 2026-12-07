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
    pub is_podcast: bool,
    pub live: bool,
    pub autoplay: bool,
    pub volume: f64,
    pub muted: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHydration {
    pub state: PlayerStateSnapshot,
    pub queue: QueueSnapshot,
}

struct PlaybackState {
    queue: QueueState,
    playing: bool,
    buffering: bool,
    position_ms: i64,
    duration_ms: i64,
    error: Option<String>,
    playback_gen: u64,
    queue_gen: u64,
    ended_gen: Option<u64>,
    retried_this_track: bool,
    autoplay: bool,
    autoplay_fetching: bool,
    volume: f64,
    muted: bool,
    po_token: Option<PoTokenPair>,
    active_episode: Option<PodcastEpisode>,
    last_saved_progress_ms: i64,
    recorder: ListenRecorder,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            queue: QueueState::default(),
            playing: false,
            buffering: false,
            position_ms: 0,
            duration_ms: 0,
            error: None,
            playback_gen: 0,
            queue_gen: 0,
            ended_gen: None,
            retried_this_track: false,
            autoplay: true,
            autoplay_fetching: false,
            volume: 1.0,
            muted: false,
            po_token: None,
            active_episode: None,
            last_saved_progress_ms: 0,
            recorder: ListenRecorder::new(),
        }
    }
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
        let current_track = self.queue.current_track().cloned();
        let is_podcast = current_track
            .as_ref()
            .zip(self.active_episode.as_ref())
            .is_some_and(|(t, ep)| t.video_id == ep.video_id);
        let live = current_track.as_ref().is_some_and(|t| {
            is_radio_id(&t.video_id)
                || matches!(t.source, Some(TrackSource::Url { live: true, .. }))
        });
        PlayerStateSnapshot {
            current_track,
            current_index: self.queue.current_index(),
            playing: self.playing,
            buffering: self.buffering,
            position_ms: self.position_ms,
            duration_ms: self.duration_ms,
            source_title: self.queue.source_title().to_string(),
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat(),
            is_podcast,
            live,
            autoplay: self.autoplay,
            volume: self.volume,
            muted: self.muted,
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

    pub async fn play_context_at(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        source_title: String,
        start_ms: i64,
        play: bool,
    ) -> Result<(), String> {
        self.flush_podcast_progress(false);
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            st.active_episode = None;
            st.last_saved_progress_ms = 0;
            st.queue_gen += 1;
            st.autoplay_fetching = false;
            match st.queue.play_context(tracks, start_index, source_title) {
                Some(track) => {
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = start_ms.max(0);
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Some((track, st.playback_gen))
                }
                None => None,
            }
        };
        self.emit_both();
        if let Some((track, gen_id)) = next {
            let resume = (start_ms > 0).then_some(start_ms);
            self.spawn_resolve_and_play(gen_id, track, resume, false);
            if !play {
                let _ = self.pause().await;
            }
            self.maybe_fill_autoplay();
        }
        Ok(())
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

    pub async fn resolve_cast_source(&self, track: &Track) -> Result<ResolvedCastAudio, String> {
        match &track.source {
            Some(TrackSource::Url { url, headers, live }) => {
                return Ok(ResolvedCastAudio::Web {
                    url: url.clone(),
                    headers: headers.clone(),
                    content_type: guess_mime_from_url(url),
                    live: *live,
                });
            }
            Some(TrackSource::File { path }) => {
                let pb = PathBuf::from(path);
                let ct = guess_mime_from_path(&pb);
                return Ok(ResolvedCastAudio::File {
                    path: pb,
                    content_type: ct,
                });
            }
            None if is_radio_id(&track.video_id) => {
                let station = self
                    .inner
                    .library
                    .find_radio_station(&track.video_id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "radio station not found".to_string())?;
                return Ok(ResolvedCastAudio::Web {
                    content_type: guess_mime_from_url(&station.stream_url),
                    url: station.stream_url,
                    headers: Default::default(),
                    live: true,
                });
            }
            None => {}
        }

        if let Some(local_url) = self.inner.downloads.resolve_local_audio(&track.video_id) {
            if let Ok(parsed) = url::Url::parse(&local_url) {
                if let Ok(pb) = parsed.to_file_path() {
                    return Ok(ResolvedCastAudio::File {
                        content_type: guess_mime_from_path(&pb),
                        path: pb,
                    });
                }
            }
        }

        let po_token = self.inner.state.lock().unwrap().po_token.clone();
        let stream = self
            .inner
            .innertube
            .resolve_stream(&track.video_id, po_token.as_ref())
            .await
            .map_err(|e| e.to_string())?;
        let ct = stream
            .mime_type
            .split(';')
            .next()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("audio/mp4")
            .to_string();
        Ok(ResolvedCastAudio::Web {
            url: stream.url,
            headers: stream.headers,
            content_type: ct,
            live: false,
        })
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
        self.flush_podcast_progress(false);
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            st.active_episode = None;
            st.last_saved_progress_ms = 0;
            st.queue_gen += 1;
            st.autoplay_fetching = false;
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
            self.maybe_fill_autoplay();
        } else {
            let _ = self.inner.app.player().stop().await;
        }
        Ok(())
    }

    pub async fn play_track(&self, track: Track, source_title: String) -> Result<(), String> {
        self.flush_podcast_progress(false);
        let (track, gen_id) = {
            let mut st = self.inner.state.lock().unwrap();
            st.active_episode = None;
            st.last_saved_progress_ms = 0;
            st.queue_gen += 1;
            st.autoplay_fetching = false;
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
        self.maybe_fill_autoplay();
        Ok(())
    }

    pub async fn play_radio_station(&self, station: RadioStation) -> Result<(), String> {
        let _ = self.inner.library.record_radio_play(&station);
        let track = station.to_track();
        self.play_track(track, "Live radio".into()).await
    }

    pub async fn play_podcast_episode(&self, episode: PodcastEpisode) -> Result<(), String> {
        self.flush_podcast_progress(false);
        let resume_ms = self
            .inner
            .library
            .get_episode_progress(&episode.video_id)
            .ok()
            .flatten()
            .and_then(|p| p.resume_at());
        let track = episode.to_track();
        let source_title = episode.show_title.clone();
        let (track, gen_id) = {
            let mut st = self.inner.state.lock().unwrap();
            let track = st.queue.play_one_off(track, source_title);
            st.active_episode = Some(episode);
            st.last_saved_progress_ms = resume_ms.unwrap_or(0);
            st.queue_gen += 1;
            st.autoplay_fetching = false;
            st.playback_gen += 1;
            st.ended_gen = None;
            st.retried_this_track = false;
            st.playing = false;
            st.buffering = true;
            st.position_ms = resume_ms.unwrap_or(0);
            st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
            st.error = None;
            (track, st.playback_gen)
        };
        self.emit_both();
        self.spawn_resolve_and_play(gen_id, track, resume_ms, false);
        Ok(())
    }

    fn flush_podcast_progress(&self, mark_finished: bool) {
        let to_save = {
            let mut st = self.inner.state.lock().unwrap();
            let cur_id = st.queue.current_track().map(|t| t.video_id.as_str());
            let matches = st
                .active_episode
                .as_ref()
                .zip(cur_id)
                .is_some_and(|(ep, id)| ep.video_id == id);
            if !matches {
                None
            } else {
                let ep = st.active_episode.clone().unwrap();
                let pos = st.position_ms;
                let dur = st.duration_ms;
                st.last_saved_progress_ms = pos;
                Some((ep, pos, dur))
            }
        };
        if let Some((ep, pos, dur)) = to_save {
            let _ = self.inner.library.save_episode_progress(
                &ep,
                pos,
                dur,
                mark_finished.then_some(true),
            );
        }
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
        self.maybe_fill_autoplay();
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
            Some(Ok((track, gen_id))) => {
                self.spawn_resolve_and_play(gen_id, track, None, false);
                self.maybe_fill_autoplay();
            }
            Some(Err(())) => {
                let _ = self.inner.app.player().stop().await;
            }
            None => {
                self.sync_navigation().await;
                self.maybe_fill_autoplay();
            }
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
        if let Some(route) = self.current_route() {
            route.on_play_when_ready(false);
        }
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
        if let Some(route) = self.current_route() {
            route.on_play_when_ready(true);
        }
        self.emit_state(snap);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let _ = self.inner.app.player().stop().await;
        let (snap, flushed) = {
            let mut st = self.inner.state.lock().unwrap();
            st.playback_gen += 1;
            st.playing = false;
            st.buffering = false;
            st.position_ms = 0;
            let flushed = st.recorder.flush(now_millis());
            (st.snapshot(), flushed)
        };
        self.persist_listen(flushed);
        if let Some(route) = self.current_route() {
            route.on_stop();
        }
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
        let (snap, pos) = {
            let mut st = self.inner.state.lock().unwrap();
            st.position_ms = if status.position_ms > 0 {
                status.position_ms
            } else {
                clamped
            };
            (st.snapshot(), st.position_ms)
        };
        if let Some(route) = self.current_route() {
            route.on_seek(pos);
        }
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
        self.maybe_fill_autoplay();
        Ok(())
    }

    pub async fn set_autoplay(&self, enabled: bool) -> Result<(), String> {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.autoplay = enabled;
            if !enabled {
                st.queue_gen += 1;
                st.autoplay_fetching = false;
                st.queue.clear_autoplay();
            }
        }
        self.emit_both();
        self.sync_navigation().await;
        if enabled {
            self.maybe_fill_autoplay();
        }
        Ok(())
    }

    pub fn set_volume(
        &self,
        volume: f64,
        muted: Option<bool>,
        persist: bool,
    ) -> Result<(), String> {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (snap, vol, is_muted) = {
            let mut st = self.inner.state.lock().unwrap();
            st.volume = clamped;
            if let Some(m) = muted {
                st.muted = m;
            }
            (st.snapshot(), st.volume, st.muted)
        };
        #[cfg(desktop)]
        let _ = self.inner.app.player().set_volume(vol, is_muted);
        self.emit_state(snap);
        if persist {
            self.inner
                .library
                .set_volume(vol, is_muted)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn toggle_mute(&self) -> Result<(), String> {
        let (snap, vol, is_muted) = {
            let mut st = self.inner.state.lock().unwrap();
            if st.muted {
                st.muted = false;
                if st.volume <= 0.0 {
                    st.volume = 0.5;
                }
            } else {
                st.muted = true;
            }
            (st.snapshot(), st.volume, st.muted)
        };
        #[cfg(desktop)]
        let _ = self.inner.app.player().set_volume(vol, is_muted);
        self.emit_state(snap);
        self.inner
            .library
            .set_volume(vol, is_muted)
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    fn maybe_fill_autoplay(&self) {
        let params = {
            let mut st = self.inner.state.lock().unwrap();
            if !st.autoplay || st.autoplay_fetching || st.queue.repeat() != RepeatMode::Off {
                return;
            }
            if st.active_episode.is_some() {
                return;
            }
            let is_music = st.queue.current_track().is_some_and(|t| {
                !is_radio_id(&t.video_id)
                    && !matches!(t.source, Some(TrackSource::Url { live: true, .. }))
            });
            if !is_music || st.queue.remaining_after_current() > 2 {
                return;
            }
            let Some((seed_id, existing)) = st.queue.autoplay_seed_and_existing() else {
                return;
            };
            if is_radio_id(&seed_id) {
                return;
            }
            st.autoplay_fetching = true;
            (st.queue_gen, seed_id, existing)
        };

        let ctrl = self.clone();
        let (queue_gen, seed_id, existing) = params;
        tauri::async_runtime::spawn(async move {
            let picked = match ctrl.inner.innertube.next(&seed_id).await {
                Ok(resp) => {
                    let candidates = spotibai_core::innertube::parser::parse_watch_queue(&resp);
                    spotibai_core::queue::builder::extend_station_tracks(&existing, candidates, 15)
                }
                Err(_) => Vec::new(),
            };
            let queue_snap = {
                let mut st = ctrl.inner.state.lock().unwrap();
                st.autoplay_fetching = false;
                if st.queue_gen == queue_gen
                    && st.autoplay
                    && st.queue.repeat() == RepeatMode::Off
                    && st.queue.remaining_after_current() <= 2
                    && !picked.is_empty()
                {
                    st.queue.append_autoplay(picked);
                    Some(st.queue.snapshot())
                } else {
                    None
                }
            };
            if let Some(snap) = queue_snap {
                ctrl.emit_queue(snap);
                ctrl.sync_navigation().await;
            }
        });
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
                self.maybe_fill_autoplay();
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
                let flushed = {
                    let mut st = ctrl.inner.state.lock().unwrap();
                    let ctx = Some(st.queue.source_title().to_string());
                    st.recorder
                        .on_track_change(Some(track.clone()), ctx, false, now_millis())
                };
                ctrl.persist_listen(flushed);
                if let Some(route) = ctrl.current_route() {
                    route.on_track(&track, resume_ms.unwrap_or(0), true);
                }
            }

            let direct_source: Option<(String, std::collections::BTreeMap<String, String>, bool)> =
                match &track.source {
                    Some(TrackSource::Url { url, headers, live }) => {
                        Some((url.clone(), headers.clone(), *live))
                    }
                    _ if is_radio_id(&track.video_id) => ctrl
                        .inner
                        .library
                        .find_radio_station(&track.video_id)
                        .ok()
                        .flatten()
                        .map(|s| (s.stream_url, Default::default(), true)),
                    _ => None,
                };

            let resolved = if let Some((url, headers, _live)) = direct_source {
                Ok((url, headers, true))
            } else if !is_retry {
                if let Some(local_url) = ctrl.inner.downloads.resolve_local_audio(&track.video_id) {
                    Ok((local_url, Default::default(), false))
                } else {
                    let po_token = ctrl.inner.state.lock().unwrap().po_token.clone();
                    match ctrl
                        .inner
                        .innertube
                        .resolve_stream(&track.video_id, po_token.as_ref())
                        .await
                    {
                        Ok(s) => {
                            ctrl.inner.downloads.cache_stream_background(
                                track.video_id.clone(),
                                s.url.clone(),
                                s.headers.clone(),
                            );
                            Ok((s.url, s.headers, false))
                        }
                        Err(err) => {
                            if let Some(fallback) = ctrl
                                .inner
                                .downloads
                                .resolve_local_audio_unchecked(&track.video_id)
                            {
                                Ok((fallback, Default::default(), false))
                            } else {
                                Err(err)
                            }
                        }
                    }
                }
            } else {
                let po_token = ctrl.inner.state.lock().unwrap().po_token.clone();
                ctrl.inner
                    .innertube
                    .resolve_stream(&track.video_id, po_token.as_ref())
                    .await
                    .map(|s| (s.url, s.headers, false))
            };

            let (nav, still_current) = {
                let st = ctrl.inner.state.lock().unwrap();
                (st.nav(), st.playback_gen == gen_id)
            };
            if !still_current {
                return;
            }

            match resolved {
                Ok((url, headers, is_direct)) => {
                    let artist = track
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let req = LoadAndPlayRequest {
                        url,
                        video_id: Some(track.video_id.clone()),
                        title: Some(track.title.clone()),
                        artist: (!artist.is_empty()).then_some(artist),
                        album: track.album.as_ref().map(|a| a.name.clone()),
                        artwork_url: track.thumbnail.clone(),
                        duration_ms: if is_direct {
                            None
                        } else {
                            track.duration_sec.map(|s| s as i64 * 1000)
                        },
                        start_position_ms: if is_direct { None } else { resume_ms },
                        headers,
                        has_next: nav.has_next,
                        has_previous: nav.has_previous,
                        evict_cache: is_retry || is_direct,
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
                let (snap, save_progress, listen_hit) = {
                    let mut st = self.inner.state.lock().unwrap();
                    if let (Some(ev_id), Some(cur)) =
                        (video_id.as_deref(), st.queue.current_track())
                    {
                        if ev_id != cur.video_id {
                            return;
                        }
                    }
                    let was_playing = st.playing;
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
                    let save_progress = st
                        .active_episode
                        .as_ref()
                        .zip(st.queue.current_track())
                        .filter(|(ep, cur)| ep.video_id == cur.video_id)
                        .and_then(|(ep, _)| {
                            let delta = (st.position_ms - st.last_saved_progress_ms).abs();
                            let paused_now = was_playing && !is_playing;
                            if delta >= 5_000 || paused_now {
                                Some((ep.clone(), st.position_ms, st.duration_ms))
                            } else {
                                None
                            }
                        });
                    if save_progress.is_some() {
                        st.last_saved_progress_ms = st.position_ms;
                    }
                    let listen_hit = st.recorder.on_play_state(is_playing, now_millis());
                    (st.snapshot(), save_progress, listen_hit)
                };
                self.persist_listen(listen_hit);
                if let Some((ep, pos, dur)) = save_progress {
                    let _ = self.inner.library.save_episode_progress(&ep, pos, dur, None);
                }
                self.emit_state(snap);
            }
            PlayerEvent::Ended { video_id } => {
                let (should_advance, ended_listen) = {
                    let mut st = self.inner.state.lock().unwrap();
                    let advance = if st.ended_gen == Some(st.playback_gen) {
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
                    };
                    let flushed = advance.then(|| st.recorder.on_ended(now_millis())).flatten();
                    (advance, flushed)
                };
                self.persist_listen(ended_listen);
                if should_advance {
                    self.flush_podcast_progress(true);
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

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn guess_mime_from_path(path: &std::path::Path) -> String {
    match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("m4a" | "mp4") => "audio/mp4".into(),
        Some("webm") => "audio/webm".into(),
        Some("mp3") => "audio/mpeg".into(),
        Some("flac") => "audio/flac".into(),
        Some("ogg" | "opus") => "audio/ogg".into(),
        _ => "audio/mp4".into(),
    }
}

fn guess_mime_from_url(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    if lower.contains(".mp3") {
        "audio/mpeg".into()
    } else if lower.contains(".ogg") || lower.contains(".opus") {
        "audio/ogg".into()
    } else if lower.contains(".flac") {
        "audio/flac".into()
    } else if lower.contains(".webm") {
        "audio/webm".into()
    } else if lower.contains(".m4a") || lower.contains(".aac") {
        "audio/mp4".into()
    } else {
        "audio/mpeg".into()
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
