//! Autoplay: tops up the queue from the current song, re-ranked by the listener's taste.

use super::*;

impl PlaybackController {
    pub(super) fn maybe_fill_autoplay(&self) {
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
                    let mut candidates = spotibai_core::innertube::parser::parse_watch_queue(&resp);
                    if let Some(seed) = existing.iter().rfind(|t| t.video_id == seed_id) {
                        candidates = ctrl.personalize(seed, candidates);
                    }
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

    /// Re-ranks autoplay picks by this user's listening; unchanged if the library can't be read.
    pub(super) fn personalize(&self, seed: &Track, candidates: Vec<Track>) -> Vec<Track> {
        let library = &self.inner.library;
        let (Ok(history), Ok(snapshot)) = (library.list_play_records(), library.snapshot()) else {
            return candidates;
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        spotibai_core::recs::TasteProfile::build(&history, &snapshot.liked_songs, now_ms)
            .rerank(seed, candidates, now_ms)
    }
}
