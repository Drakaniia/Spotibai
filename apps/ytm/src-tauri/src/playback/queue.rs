//! Starting playback of a context, track, station or episode, and editing the queue.

use super::*;

impl PlaybackController {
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
                    st.needs_initial_load = false; st.playback_gen += 1;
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

    pub async fn play_context(
        &self,
        tracks: Vec<Track>,
        start_index: usize,
        source_title: String,
        source_href: Option<String>,
    ) -> Result<(), String> {
        self.flush_podcast_progress(false);
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            st.active_episode = None;
            st.last_saved_progress_ms = 0;
            st.queue_gen += 1;
            st.autoplay_fetching = false;
            st.smart_fetching = false;
            st.radio_chips.clear();
            let res = st.queue.play_context(tracks, start_index, source_title);
            st.queue.set_source_href(source_href);
            match res {
                Some(track) => {
                    st.needs_initial_load = false; st.playback_gen += 1;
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
                    st.needs_initial_load = false; st.playback_gen += 1;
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

    pub async fn play_track(
        &self,
        track: Track,
        source_title: String,
        source_href: Option<String>,
    ) -> Result<(), String> {
        self.flush_podcast_progress(false);
        let (track, gen_id) = {
            let mut st = self.inner.state.lock().unwrap();
            st.active_episode = None;
            st.last_saved_progress_ms = 0;
            st.queue_gen += 1;
            st.autoplay_fetching = false;
            st.smart_fetching = false;
            st.radio_chips.clear();
            let track = st.queue.play_one_off(track, source_title);
            st.queue.set_source_href(source_href);
            st.needs_initial_load = false; st.playback_gen += 1;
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
        self.play_track(track, "Live radio".into(), Some("/radio".into())).await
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
        let source_href = episode
            .show_browse_id
            .as_deref()
            .map(|id| format!("/podcast/{id}"));
        let (track, gen_id) = {
            let mut st = self.inner.state.lock().unwrap();
            let track = st.queue.play_one_off(track, source_title);
            st.queue.set_source_href(source_href);
            st.active_episode = Some(episode);
            st.last_saved_progress_ms = resume_ms.unwrap_or(0);
            st.queue_gen += 1;
            st.autoplay_fetching = false;
            st.needs_initial_load = false; st.playback_gen += 1;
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

    pub(super) fn flush_podcast_progress(&self, mark_finished: bool) {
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

    pub async fn enqueue(&self, mut track: Track, play_next: bool) -> Result<(), String> {
        // Home tracks arrive without a duration; fill it from downloads or the queue (#1262).
        if track.duration_sec.is_none() {
            if let Ok(Some(dl)) = self.inner.library.get_download(&track.video_id) {
                track.duration_sec = dl.track.duration_sec;
            }
        }
        let started = {
            let mut st = self.inner.state.lock().unwrap();
            if track.duration_sec.is_none() {
                track.duration_sec = st
                    .queue
                    .snapshot()
                    .entries
                    .into_iter()
                    .find(|e| e.track.video_id == track.video_id && e.track.duration_sec.is_some())
                    .and_then(|e| e.track.duration_sec);
            }
            if let Some(first) = st.queue.enqueue(track, play_next) {
                st.needs_initial_load = false; st.playback_gen += 1;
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
            self.maybe_prefetch_next();
        }
        Ok(())
    }

    pub async fn jump(&self, target_index: usize) -> Result<(), String> {
        let next = {
            let mut st = self.inner.state.lock().unwrap();
            let Some(track) = st.queue.jump(target_index) else {
                return Ok(());
            };
            st.needs_initial_load = false; st.playback_gen += 1;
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
                    st.needs_initial_load = false; st.playback_gen += 1;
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
                    st.needs_initial_load = false; st.playback_gen += 1;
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
}
