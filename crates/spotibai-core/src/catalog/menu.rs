// Ported from OpenTune (GPL-3.0): web/app/src/data/music/api.ts (fetchPlaylistOptions) and
// web/app/src/components/music/TrackMenu.tsx (Start Radio). Modified for Spotibai, 2026-12-05.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::innertube::parser;
use crate::innertube::InnertubeError;

use super::types::Track;
use super::CatalogService;

/// A playlist a song can be added to, as YouTube Music's "Save to playlist" lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistOption {
    pub playlist_id: String,
    pub title: String,
}

/// The "Liked Music" entry is really a like, which Favorite already does.
const LIKED_MUSIC_PLAYLIST: &str = "LM";

impl CatalogService {
    /// The signed-in account's editable playlists, in YouTube Music's order.
    pub async fn playlist_options(&self, video_id: &str) -> Result<Vec<PlaylistOption>, InnertubeError> {
        let resp = self.client().add_to_playlist_options(video_id).await?;
        Ok(parse_playlist_options(&resp))
    }

    /// A song's radio: the song, then YouTube Music's endless mix after it (`RDAMVM<videoId>`).
    pub async fn song_radio(&self, video_id: &str) -> Result<Vec<Track>, InnertubeError> {
        let resp = self.client().next(video_id).await?;
        Ok(parser::parse_watch_queue(&resp))
    }
}

pub fn parse_playlist_options(resp: &Value) -> Vec<PlaylistOption> {
    let mut found = Vec::new();
    collect(resp, "playlistAddToOptionRenderer", &mut found);
    found
        .into_iter()
        .filter_map(|option| {
            let playlist_id = option.get("playlistId").and_then(Value::as_str)?.to_string();
            let title = text(option.get("title"));
            (!playlist_id.is_empty() && playlist_id != LIKED_MUSIC_PLAYLIST && !title.is_empty())
                .then_some(PlaylistOption { playlist_id, title })
        })
        .collect()
}

fn collect<'a>(value: &'a Value, key: &str, out: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                if k == key {
                    out.push(v);
                } else {
                    collect(v, key, out);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| collect(v, key, out)),
        _ => {}
    }
}

fn text(value: Option<&Value>) -> String {
    let Some(v) = value else { return String::new() };
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        return runs
            .iter()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect::<String>()
            .trim()
            .to_string();
    }
    v.get("simpleText")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reads_options_and_drops_liked_music() {
        let resp = json!({
            "contents": [{ "addToPlaylistRenderer": { "playlists": [
                { "playlistAddToOptionRenderer": { "playlistId": "LM", "title": { "simpleText": "Liked Music" } } },
                { "playlistAddToOptionRenderer": { "playlistId": "PLabc", "title": { "runs": [{ "text": "Road " }, { "text": "Trip" }] } } },
                { "playlistAddToOptionRenderer": { "playlistId": "", "title": { "simpleText": "Broken" } } }
            ] } }]
        });
        assert_eq!(
            parse_playlist_options(&resp),
            vec![PlaylistOption { playlist_id: "PLabc".into(), title: "Road Trip".into() }]
        );
    }
}
