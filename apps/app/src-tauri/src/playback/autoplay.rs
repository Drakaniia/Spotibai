//! Autoplay: tops up the queue with Deezer artist radio matched to official YT Music
//! songs, falling back to YT Music `next()` when radio has too few matches.

use std::collections::HashSet;

use spotibai_core::recs::RecsService;
use spotibai_core::stats::main_artist;

use super::*;

const AUTOPLAY_LIMIT: usize = 15;
const MIN_RADIO_CANDIDATES: usize = 5;
const REPEAT_GAP_MS: i64 = 6 * 3600 * 1000;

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
            let seed_artist = existing
                .iter()
                .rfind(|t| t.video_id == seed_id)
                .map(|t| main_artist(t).to_owned())
                .unwrap_or_default();
            let last_artist = st
                .queue
                .before_tail(1)
                .into_iter()
                .next()
                .map(|t| main_artist(&t).to_lowercase());
            st.autoplay_fetching = true;
            (st.queue_gen, seed_id, seed_artist, existing, last_artist)
        };

        let ctrl = self.clone();
        let (queue_gen, seed_id, seed_artist, existing, last_artist) = params;
        tauri::async_runtime::spawn(async move {
            let mut candidates = RecsService::new()
                .artist_radio_tracks(
                    &ctrl.inner.innertube,
                    &ctrl.inner.library,
                    &seed_artist,
                    AUTOPLAY_LIMIT + 5,
                )
                .await;

            if candidates.len() < MIN_RADIO_CANDIDATES {
                if let Ok(resp) = ctrl.inner.innertube.next(&seed_id).await {
                    let yt_fallback = spotibai_core::innertube::parser::parse_watch_queue(&resp);
                    if candidates.is_empty() {
                        candidates = yt_fallback;
                    } else {
                        let mut seen: HashSet<String> =
                            candidates.iter().map(|t| t.video_id.clone()).collect();
                        candidates.extend(
                            yt_fallback
                                .into_iter()
                                .filter(|t| seen.insert(t.video_id.clone())),
                        );
                    }
                }
            }

            let recent = ctrl.recent_video_ids(REPEAT_GAP_MS);
            let ordered = filter_recent_and_space(candidates, &recent, last_artist.as_deref());
            let picked = spotibai_core::queue::builder::extend_station_tracks(
                &existing,
                ordered,
                AUTOPLAY_LIMIT,
            );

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
                ctrl.maybe_prefetch_next();
            }
        });
    }

    fn recent_video_ids(&self, window_ms: i64) -> HashSet<String> {
        let Ok(history) = self.inner.library.list_play_records() else {
            return HashSet::new();
        };
        let now_ms = chrono::Utc::now().timestamp_millis();
        history
            .into_iter()
            .filter(|r| now_ms - r.played_at < window_ms)
            .map(|r| r.track.video_id)
            .collect()
    }
}

/// Drops tracks played within the recent window and avoids back-to-back same primary artist.
fn filter_recent_and_space(
    candidates: Vec<Track>,
    recent: &HashSet<String>,
    last_artist: Option<&str>,
) -> Vec<Track> {
    let mut pool: Vec<Track> = candidates
        .into_iter()
        .filter(|t| !recent.contains(&t.video_id))
        .collect();
    let mut prev = last_artist.map(str::to_lowercase);
    let mut out = Vec::with_capacity(pool.len());
    while !pool.is_empty() {
        let pick = pool
            .iter()
            .position(|t| {
                prev.as_deref() != Some(&main_artist(t).to_lowercase())
            })
            .unwrap_or(0);
        let track = pool.remove(pick);
        prev = Some(main_artist(&track).to_lowercase());
        out.push(track);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotibai_core::catalog::types::ArtistRef;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: vec![ArtistRef {
                name: artist.into(),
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
    fn filters_recent_and_avoids_back_to_back_same_artist() {
        let candidates = vec![
            track("recent", "B"),
            track("a1", "A"),
            track("a2", "A"),
            track("b1", "B"),
            track("c1", "C"),
        ];
        let recent = HashSet::from(["recent".to_owned()]);
        let out = filter_recent_and_space(candidates, &recent, Some("a"));
        let ids: Vec<&str> = out.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["b1", "a1", "c1", "a2"]);
    }

    #[test]
    fn keeps_remaining_tracks_when_only_one_artist() {
        let candidates = vec![track("1", "A"), track("2", "A")];
        let out = filter_recent_and_space(candidates, &HashSet::new(), Some("a"));
        let ids: Vec<&str> = out.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["1", "2"]);
    }
}
