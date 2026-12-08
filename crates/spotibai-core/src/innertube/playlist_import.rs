use std::collections::HashSet;
use std::time::Duration;

use serde_json::{Value, json};

use super::{InnertubeClient, InnertubeError, check_api_error, parser};
use crate::catalog::types::{MusicItem, PlaylistPage, Track};

const EDIT_BATCH_SIZE: usize = 50;
pub const YOUTUBE_PLAYLIST_LIMIT: usize = 5_000;

fn playlist_error(message: &str) -> InnertubeError {
    InnertubeError::Api(message.into())
}

fn editable_rows_error() -> InnertubeError {
    playlist_error(
        "Couldn’t read every editable track. Check that you own the playlist and remove any unavailable entries in YouTube Music.",
    )
}

fn entry_id(track: &Track) -> &str {
    // Editable playlist parsing requires a setVideoId for each row.
    track
        .set_video_id
        .as_deref()
        .expect("validated playlist entry")
}

impl InnertubeClient {
    pub async fn spotify_import_song_search(
        &self,
        query: &str,
    ) -> Result<Vec<MusicItem>, InnertubeError> {
        let resp = self
            .search_raw(query, Some("EgWKAQIIAWoKEAkQBRAKEAMQBA%3D%3D"))
            .await?;
        check_api_error(&resp)?;
        Ok(parser::parse_search(&resp).songs)
    }

    pub async fn editable_playlist(&self, id: &str) -> Result<PlaylistPage, InnertubeError> {
        self.require_session().await?;
        let browse_id = if id.starts_with("VL") {
            id.to_owned()
        } else {
            format!("VL{id}")
        };
        let resp = self.browse(&browse_id, None).await?;
        check_api_error(&resp)?;
        let mut page = parser::parse_playlist(id, &resp);
        let (mut tracks, mut next) =
            parser::parse_editable_playlist_rows(&resp, true).ok_or_else(editable_rows_error)?;
        let mut tokens = HashSet::new();
        while let Some(token) = next {
            if !tokens.insert(token.clone()) {
                return Err(playlist_error(
                    "YouTube Music repeated a playlist page. Try again.",
                ));
            }
            let resp = self.browse_continuation(&token).await?;
            check_api_error(&resp)?;
            let (more, following) = parser::parse_editable_playlist_rows(&resp, false)
                .ok_or_else(editable_rows_error)?;
            tracks.extend(more);
            next = following;
        }
        // entry_id() relies on this check.
        if tracks.iter().any(|track| track.set_video_id.is_none()) {
            return Err(editable_rows_error());
        }
        let mut entries = HashSet::new();
        if tracks.iter().any(|track| !entries.insert(entry_id(track))) {
            return Err(playlist_error(
                "YouTube Music returned repeated playlist entries. Try again.",
            ));
        }
        page.tracks = tracks;
        page.continuation = None;
        Ok(page)
    }

    async fn apply_playlist_edits(
        &self,
        id: &str,
        actions: &[Value],
    ) -> Result<(), InnertubeError> {
        for batch in actions.chunks(EDIT_BATCH_SIZE) {
            let resp = self.edit_playlist(id, json!(batch)).await?;
            if resp.get("status").and_then(Value::as_str) != Some("STATUS_SUCCEEDED") {
                return Err(playlist_error(
                    "YouTube Music did not confirm the playlist edit.",
                ));
            }
        }
        Ok(())
    }

    pub async fn mirror_spotify_tracks(
        &self,
        id: &str,
        before: Vec<Track>,
        desired: &[Track],
    ) -> Result<(), InnertubeError> {
        if desired.len() > YOUTUBE_PLAYLIST_LIMIT
            || before.iter().any(|track| track.set_video_id.is_none())
        {
            return Err(playlist_error(
                "The playlist can’t be edited in YouTube Music.",
            ));
        }
        let desired_ids: Vec<_> = desired
            .iter()
            .map(|track| track.video_id.as_str())
            .collect();
        if before
            .iter()
            .map(|track| track.video_id.as_str())
            .eq(desired_ids.iter().copied())
        {
            return Ok(());
        }

        let desired_set: HashSet<_> = desired_ids.iter().copied().collect();
        let existing: HashSet<_> = before.iter().map(|track| track.video_id.as_str()).collect();
        let adds: Vec<_> = desired_ids.iter().filter(|id| !existing.contains(**id)).map(|video_id| {
            json!({"action": "ACTION_ADD_VIDEO", "addedVideoId": video_id, "dedupeOption": "DEDUPE_OPTION_SKIP"})
        }).collect();
        let (mut removals, _) = split_entries(&before, &desired_set);

        let excess = (before.len() + adds.len()).saturating_sub(YOUTUBE_PLAYLIST_LIMIT);
        let early_removals = removals.len().min(excess);
        self.apply_playlist_edits(id, &removals[..early_removals])
            .await?;
        self.apply_playlist_edits(id, &adds).await?;

        let current = if adds.is_empty() {
            before
        } else {
            self.editable_playlist(id).await?.tracks
        };
        let (remaining, retained) = split_entries(&current, &desired_set);
        let mut ordered_entries = Vec::with_capacity(desired.len());
        for video_id in &desired_ids {
            let Some(set_id) = retained
                .iter()
                .find_map(|(id, set_id)| (id == video_id).then_some(*set_id))
            else {
                return Err(playlist_error(
                    "YouTube Music couldn’t add every matched track.",
                ));
            };
            ordered_entries.push(set_id);
        }
        if !adds.is_empty() {
            // Remove only the entries the preview approved, even if another client edited the playlist.
            removals.drain(..early_removals);
            if remaining != removals {
                return Err(playlist_error(
                    "The playlist changed during refresh. Preview the refresh again.",
                ));
            }
        }
        self.apply_playlist_edits(id, &remaining).await?;
        let current_order = retained.into_iter().map(|(_, set_id)| set_id).collect();
        if !order_edits(current_order, &ordered_entries).is_empty() {
            // YouTube Music applies moves only in manual sort mode.
            self.apply_playlist_edits(
                id,
                &[json!({
                    "action": "ACTION_SET_PLAYLIST_VIDEO_ORDER", "playlistVideoOrder": 0
                })],
            )
            .await?;
            let manual = self.editable_playlist(id).await?.tracks;
            let manual_order: Vec<_> = manual.iter().map(entry_id).collect();
            let manual_ids: HashSet<_> = manual_order.iter().copied().collect();
            if manual_ids.len() != ordered_entries.len()
                || ordered_entries.iter().any(|id| !manual_ids.contains(id))
            {
                return Err(playlist_error(
                    "The playlist changed during refresh. Preview the refresh again.",
                ));
            }
            self.apply_playlist_edits(id, &order_edits(manual_order, &ordered_entries))
                .await?;
        }

        let mut last = None;
        for attempt in 0..2 {
            if attempt > 0 {
                tokio::time::sleep(Duration::from_millis(400)).await;
            }
            let actual = self.editable_playlist(id).await?;
            if actual
                .tracks
                .iter()
                .map(|track| track.video_id.as_str())
                .eq(desired_ids.iter().copied())
            {
                return Ok(());
            }
            last = Some(actual.tracks);
        }
        let relinked = last.is_some_and(|tracks| {
            tracks.iter().any(|track| !desired_set.contains(track.video_id.as_str()))
        });
        Err(playlist_error(if relinked {
            "YouTube Music swapped some tracks for other versions. The changes were applied; further refreshes may keep showing them."
        } else {
            "YouTube Music didn’t return the requested track order. Preview again before retrying."
        }))
    }
}

fn split_entries<'a>(
    tracks: &'a [Track],
    desired: &HashSet<&str>,
) -> (Vec<Value>, Vec<(&'a str, &'a str)>) {
    let mut seen = HashSet::new();
    let mut removals = Vec::new();
    let mut retained = Vec::new();
    for track in tracks {
        let video_id = track.video_id.as_str();
        let set_id = entry_id(track);
        if desired.contains(video_id) && seen.insert(video_id) {
            retained.push((video_id, set_id));
        } else {
            removals.push(json!({"action": "ACTION_REMOVE_VIDEO", "setVideoId": set_id, "removedVideoId": video_id}));
        }
    }
    (removals, retained)
}

fn order_edits<'a>(mut current: Vec<&'a str>, desired: &[&'a str]) -> Vec<Value> {
    let mut actions = Vec::new();
    for (index, &id) in desired.iter().enumerate().rev() {
        let old_index = current
            .iter()
            .position(|&entry| entry == id)
            .expect("retained entry");
        let successor = desired.get(index + 1);
        if current.get(old_index + 1) == successor {
            continue;
        }
        let mut move_action = json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": id});
        current.remove(old_index);
        if let Some(&next) = successor {
            let insert_index = current
                .iter()
                .position(|&entry| entry == next)
                .expect("retained successor");
            current.insert(insert_index, id);
            move_action["movedSetVideoIdSuccessor"] = json!(next);
        } else {
            current.push(id);
        }
        actions.push(move_action);
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_order_uses_entry_ids_and_moves_to_the_end() {
        assert_eq!(
            order_edits(vec!["c", "b", "a"], &["a", "b", "c"]),
            vec![
                json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": "c"}),
                json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": "b", "movedSetVideoIdSuccessor": "c"}),
            ],
        );
        assert!(order_edits(vec!["a", "b"], &["a", "b"]).is_empty());
    }

    #[test]
    fn order_moves_the_misplaced_entry_to_the_end() {
        assert_eq!(
            order_edits(vec!["a", "c", "b"], &["a", "b", "c"]),
            vec![json!({"action": "ACTION_MOVE_VIDEO_BEFORE", "setVideoId": "c"})],
        );
    }

    fn track(video_id: &str, set_id: &str) -> Track {
        serde_json::from_value(json!({
            "videoId": video_id, "setVideoId": set_id, "title": video_id, "artists": [], "explicit": false
        }))
        .unwrap()
    }

    #[test]
    fn split_entries_removes_duplicates_and_unwanted_tracks() {
        let tracks = [track("a", "1"), track("x", "2"), track("a", "3"), track("b", "4")];
        let desired: HashSet<_> = ["a", "b"].into_iter().collect();
        let (removals, retained) = split_entries(&tracks, &desired);
        assert_eq!(retained, vec![("a", "1"), ("b", "4")]);
        assert_eq!(removals.iter().map(|r| r["setVideoId"].as_str().unwrap()).collect::<Vec<_>>(), ["2", "3"]);
    }
}
