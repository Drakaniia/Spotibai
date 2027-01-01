use serde::{Deserialize, Serialize};
use spotibai_core::catalog::types::{MusicItem, Track};
use spotibai_core::library::{
    DownloadEntry, DownloadQuality, DownloadSettings, DownloadedList, StorageStats,
};

use super::DEFAULT_CONCURRENCY;
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SpotibaiConfig {
    pub(super) concurrency: usize,
    #[serde(default)]
    pub(super) paused: bool,
    #[serde(default)]
    pub(super) custom_downloads_dir: Option<String>,
}

impl Default for SpotibaiConfig {
    fn default() -> Self {
        Self {
            concurrency: DEFAULT_CONCURRENCY,
            paused: false,
            custom_downloads_dir: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsSnapshot {
    pub entries: Vec<DownloadEntry>,
    pub lists: Vec<DownloadedList>,
    pub settings: DownloadSettings,
    pub stats: StorageStats,
    pub concurrency: usize,
    pub paused: bool,
    pub downloads_dir: String,
    pub default_downloads_dir: String,
    pub platform: &'static str,
    pub matching_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SpotifyTrackQuery {
    #[serde(default)]
    pub(super) key: Option<String>,
    pub(super) title: String,
    pub(super) artist: String,
    #[serde(default)]
    pub(super) album: Option<String>,
    #[serde(default)]
    pub(super) duration_sec: Option<u32>,
    #[serde(default)]
    pub(super) thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PreviewTrack {
    pub(super) key: String,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) album: Option<String>,
    pub(super) duration_sec: Option<u32>,
    pub(super) thumbnail: Option<String>,
    /// Present when resolved directly from YouTube Music.
    pub(super) track: Option<Track>,
    /// Present when resolved from a public Spotify URL and awaiting match-on-enqueue.
    pub(super) source: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ResolvedPreview {
    pub(super) kind: String,
    pub(super) id: String,
    pub(super) title: String,
    pub(super) subtitle: String,
    pub(super) thumbnail: Option<String>,
    pub(super) source: &'static str,
    pub(super) tracks: Vec<PreviewTrack>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct SearchResponse {
    pub(super) songs: Vec<MusicItem>,
    pub(super) albums: Vec<MusicItem>,
    pub(super) playlists: Vec<MusicItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BatchListMeta {
    pub(super) id: String,
    pub(super) kind: String,
    pub(super) title: String,
    pub(super) subtitle: String,
    #[serde(default)]
    pub(super) thumbnail: Option<String>,
    #[serde(default)]
    pub(super) meta: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub(super) enum Command {
    Snapshot,
    Search {
        query: String,
    },
    ResolveUrl {
        url: String,
    },
    EnqueueTrack {
        track: Track,
    },
    EnqueueSpotifyTrack {
        #[serde(flatten)]
        query: SpotifyTrackQuery,
    },
    EnqueueBatch {
        #[serde(default)]
        list: Option<BatchListMeta>,
        #[serde(default)]
        tracks: Vec<Track>,
        #[serde(default, rename = "spotifyTracks")]
        spotify_tracks: Vec<SpotifyTrackQuery>,
    },
    CancelOrRemove {
        #[serde(rename = "videoId")]
        video_id: String,
    },
    RemoveMany {
        #[serde(rename = "videoIds")]
        video_ids: Vec<String>,
    },
    CancelAll,
    ClearFailed,
    SetPaused {
        paused: bool,
    },
    Retry {
        #[serde(rename = "videoId")]
        video_id: String,
    },
    RetryMany {
        #[serde(rename = "videoIds")]
        video_ids: Vec<String>,
    },
    RetryFailed,
    ClearCompleted,
    ClearCache,
    SetDownloadsDir {
        #[serde(default)]
        path: Option<String>,
    },
    RemoveList {
        id: String,
    },
    UpdateSettings {
        #[serde(default)]
        quality: Option<DownloadQuality>,
        #[serde(default, rename = "saveOpusAsOgg")]
        save_opus_as_ogg: Option<bool>,
        #[serde(default, rename = "wifiOnly")]
        wifi_only: Option<bool>,
        #[serde(default, rename = "smartDownloads")]
        smart_downloads: Option<bool>,
        #[serde(default, rename = "smartDownloadLimit")]
        smart_download_limit: Option<u32>,
        #[serde(default)]
        concurrency: Option<usize>,
    },
    OpenFolder {
        #[serde(default, rename = "videoId")]
        video_id: Option<String>,
    },
    CheckUpdate,
    InstallUpdate,
    OpenReleaseUrl {
        url: String,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BridgeEnvelope {
    pub(super) id: String,
    #[serde(flatten)]
    pub(super) command: Command,
}

