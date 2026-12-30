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
            let (candidates, chips) = match ctrl.inner.innertube.next(&seed_id).await {
                Ok(resp) => (
                    spotibai_core::innertube::parser::parse_watch_queue(&resp),
                    spotibai_core::innertube::parser::parse_radio_chips(&resp),
                ),
                Err(_) => (Vec::new(), Vec::new()),
            };
            let picked = pick_autoplay_tracks(&seed_id, &existing, candidates, AUTOPLAY_LIMIT);

            let emit = {
                let mut st = ctrl.inner.state.lock().unwrap();
                st.autoplay_fetching = false;
                if st.queue_gen == queue_gen {
                    let chips_changed = !chips.is_empty() && st.radio_chips != chips;
                    if chips_changed {
                        st.radio_chips = chips;
                    }
                    let added = st.autoplay
                        && st.queue.repeat() == RepeatMode::Off
                        && st.queue.remaining_after_current() <= 2
                        && !picked.is_empty();
                    if added {
                        st.queue.append_autoplay(picked);
                    }
                    (added, chips_changed)
                } else {
                    (false, false)
                }
            };
            if emit.0 || emit.1 {
                ctrl.emit_both();
                if emit.0 {
                    ctrl.sync_navigation().await;
                    ctrl.maybe_prefetch_next();
                }
            }
        });
    }

    pub(super) fn maybe_fill_smart_shuffle(&self) {
        let params = {
            let mut st = self.inner.state.lock().unwrap();
            if !st.queue.smart_shuffle() || st.smart_fetching {
                return;
            }
            let Some(cur) = st.queue.current_track() else {
                return;
            };
            if is_radio_id(&cur.video_id)
                || matches!(cur.source, Some(TrackSource::Url { live: true, .. }))
            {
                return;
            }
            let seed_id = cur.video_id.clone();
            st.smart_fetching = true;
            (st.queue_gen, seed_id)
        };
        let ctrl = self.clone();
        let (queue_gen, seed_id) = params;
        tauri::async_runtime::spawn(async move {
            let (candidates, chips) = match ctrl.inner.innertube.next(&seed_id).await {
                Ok(resp) => (
                    spotibai_core::innertube::parser::parse_watch_queue(&resp),
                    spotibai_core::innertube::parser::parse_radio_chips(&resp),
                ),
                Err(_) => (Vec::new(), Vec::new()),
            };
            let should_emit = {
                let mut st = ctrl.inner.state.lock().unwrap();
                st.smart_fetching = false;
                if st.queue_gen != queue_gen || !st.queue.smart_shuffle() {
                    false
                } else {
                    let added = st.queue.mix_in(candidates) > 0;
                    let chips_changed = !chips.is_empty() && st.radio_chips != chips;
                    if chips_changed {
                        st.radio_chips = chips;
                    }
                    added || chips_changed
                }
            };
            if should_emit {
                ctrl.emit_both();
                ctrl.sync_navigation().await;
                ctrl.maybe_prefetch_next();
            }
        });
    }

    pub async fn select_radio_chip(&self, playlist_id: String) -> Result<(), String> {
        let (queue_gen, cur_id) = {
            let st = self.inner.state.lock().unwrap();
            (
                st.queue_gen,
                st.queue.current_track().map(|t| t.video_id.clone()),
            )
        };
        let resp = self
            .inner
            .innertube
            .next_radio_chip(cur_id.as_deref(), &playlist_id)
            .await
            .map_err(|e| e.to_string())?;
        let tracks = spotibai_core::innertube::parser::parse_watch_queue(&resp);
        let parsed_chips = spotibai_core::innertube::parser::parse_radio_chips(&resp);
        {
            let mut st = self.inner.state.lock().unwrap();
            if st.queue_gen != queue_gen {
                return Ok(());
            }
            if !tracks.is_empty() {
                st.queue.replace_radio_upcoming(tracks);
            }
            if !parsed_chips.is_empty() {
                st.radio_chips = parsed_chips;
            } else {
                for chip in &mut st.radio_chips {
                    chip.selected = chip.playlist_id == playlist_id;
                }
            }
        }
        self.emit_both();
        self.sync_navigation().await;
        self.maybe_prefetch_next();
        Ok(())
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
