//! Autoplay: tops up the queue using YouTube Music's own `next()` radio (`RDAMVM<videoId>`).

use std::collections::HashSet;

use super::*;

const AUTOPLAY_LIMIT: usize = 15;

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
            let candidates = match ctrl.inner.innertube.next(&seed_id).await {
                Ok(resp) => spotibai_core::innertube::parser::parse_watch_queue(&resp),
                Err(_) => Vec::new(),
            };
            let picked = pick_autoplay_tracks(&seed_id, &existing, candidates, AUTOPLAY_LIMIT);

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
}

/// Keeps YouTube Music's order while dropping the seed and tracks already in the queue.
fn pick_autoplay_tracks(
    seed_id: &str,
    existing: &[Track],
    candidates: Vec<Track>,
    limit: usize,
) -> Vec<Track> {
    let mut seen: HashSet<String> = existing.iter().map(|t| t.video_id.clone()).collect();
    seen.insert(seed_id.to_owned());
    candidates
        .into_iter()
        .filter(|t| seen.insert(t.video_id.clone()))
        .take(limit)
        .collect()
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
    fn preserves_yt_order_and_drops_seed_and_existing() {
        let existing = vec![track("q1", "A")];
        let candidates = vec![
            track("seed", "A"),
            track("y1", "A"),
            track("y2", "A"),
            track("q1", "A"),
            track("y3", "B"),
            track("y1", "A"),
        ];
        let out = pick_autoplay_tracks("seed", &existing, candidates, 2);
        let ids: Vec<&str> = out.iter().map(|t| t.video_id.as_str()).collect();
        assert_eq!(ids, ["y1", "y2"]);
    }
}
