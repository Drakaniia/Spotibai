use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadAndPlayRequest {
    pub url: String,
    #[serde(default)]
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    #[serde(default)]
    pub album: Option<String>,
    #[serde(default)]
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub duration_ms: Option<i64>,
    #[serde(default)]
    pub start_position_ms: Option<i64>,
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub has_next: bool,
    #[serde(default)]
    pub has_previous: bool,
    #[serde(default)]
    pub evict_cache: bool,
    /// Fade the playing track out and this one in over this many ms (an automatic advance).
    #[serde(default)]
    pub crossfade_ms: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeekRequest {
    pub position_ms: i64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NavigationRequest {
    pub has_next: bool,
    pub has_previous: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatus {
    pub is_playing: bool,
    pub playback_state: String,
    pub position_ms: i64,
    pub duration_ms: i64,
    #[serde(default)]
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub error: Option<String>,
}

/// Native player events streamed from Media3 (Android) or AVPlayer (iOS) directly into Rust.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum PlayerEvent {
    #[serde(rename_all = "camelCase")]
    State {
        is_playing: bool,
        playback_state: String,
        position_ms: i64,
        duration_ms: i64,
        #[serde(default)]
        video_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Ended {
        #[serde(default)]
        video_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Error {
        #[serde(default)]
        video_id: Option<String>,
        #[serde(default)]
        http_status: Option<u16>,
        #[serde(default)]
        code: String,
        #[serde(default)]
        message: String,
    },
    #[serde(rename_all = "camelCase")]
    RemoteCommand {
        command: String,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelSlice {
    pub start_ms: i64,
    pub rate: i32,
    pub rms: f32,
    pub db: Vec<f32>,
}
