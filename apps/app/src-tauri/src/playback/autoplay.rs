//! Autoplay: tops up the queue from the current song, re-ranked by the listener's taste.

use super::*;

/// Candidates checked for popularity per fill; the fill keeps 15, so rank the front of the list.
const RANK_LOOKUPS: usize = 20;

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
            let Some((mut seed_id, existing)) = st.queue.autoplay_seed_and_existing() else {
                return;
            };
            let mut seed_track = existing
                .iter()
                .rfind(|t| t.video_id == seed_id)
                .cloned();
            if st.autoplay_skip_streak >= 2
                && let Some(played) = st.last_played_through.as_ref()
                && !is_radio_id(&played.video_id)
                && Some(played.video_id.as_str())
                    != st.queue.current_track().map(|t| t.video_id.as_str())
            {
                seed_id = played.video_id.clone();
                seed_track = Some(played.clone());
            }
            if is_radio_id(&seed_id) {
                return;
            }
            let before = st.queue.before_tail(4);
            st.autoplay_fetching = true;
            (st.queue_gen, seed_id, seed_track, existing, before)
        };

        let ctrl = self.clone();
        let (queue_gen, seed_id, seed_track, existing, before) = params;
        tauri::async_runtime::spawn(async move {
            let picked = match ctrl.inner.innertube.next(&seed_id).await {
                Ok(resp) => {
                    let mut candidates = spotibai_core::innertube::parser::parse_watch_queue(&resp);
                    if let Some(seed) = seed_track.as_ref() {
                        candidates = ctrl.personalize(seed, candidates, &before).await;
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

    /// Keeps autoplay picks on artists this user plays, ranks them by taste, then moves
    /// songs Deezer shows to be obscure last. Unchanged if the library can't be read.
    pub(super) async fn personalize(
        &self,
        seed: &Track,
        candidates: Vec<Track>,
        before: &[Track],
    ) -> Vec<Track> {
        let library = &self.inner.library;
        let (Ok(history), Ok(snapshot)) = (library.list_play_records(), library.snapshot()) else {
            return candidates;
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let taste = spotibai_core::recs::TasteProfile::build(&history, &snapshot.liked_songs, now_ms);
        let ranked = taste.rerank_after(seed, taste.keep_familiar(seed, candidates), before);

        // Without a rank (Deezer down, no exact match) a song keeps its place.
        let ranks = spotibai_core::recs::DeezerClient::new()
            .track_ranks(&ranked[..ranked.len().min(RANK_LOOKUPS)])
            .await;
        taste.favour_popular(ranked, &ranks)
    }

    /// Reorders upcoming autoplay tracks after a manual skip using the latest taste profile.
    pub(super) fn steer_autoplay_on_skip(&self, seed: &Track) {
        let Some((before, upcoming)) = ({
            let st = self.inner.state.lock().unwrap();
            st.queue.upcoming_autoplay()
        }) else {
            return;
        };
        let library = &self.inner.library;
        let (Ok(history), Ok(snapshot)) = (library.list_play_records(), library.snapshot()) else {
            return;
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        let steered =
            spotibai_core::recs::TasteProfile::build(&history, &snapshot.liked_songs, now_ms)
                .steer_upcoming(seed, upcoming, &before);
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.queue
                .replace_upcoming_autoplay(steered)
                .then(|| st.queue.snapshot())
        };
        if let Some(snap) = snap {
            self.emit_queue(snap);
        }
    }
}
