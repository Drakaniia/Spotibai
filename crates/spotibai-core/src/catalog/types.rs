// Modified 2026-12-05 for Spotibai.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ItemKind {
    Song,
    Video,
    Album,
    Playlist,
    Artist,
    Episode,
    Podcast,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistRef {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumRef {
    pub name: String,
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicItem {
    pub kind: ItemKind,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub thumbnail: Option<String>,
    pub wide: bool,
    pub duration_sec: Option<u32>,
    pub explicit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ShelfLayout {
    Tracks,
    Square,
    Video,
    Circle,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseLink {
    pub browse_id: String,
    pub params: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Shelf {
    pub title: String,
    pub strapline: Option<String>,
    pub layout: ShelfLayout,
    pub items: Vec<MusicItem>,
    pub see_all: Option<BrowseLink>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub video_id: String,
    pub title: String,
    pub artists: Vec<ArtistRef>,
    pub album: Option<AlbumRef>,
    pub duration_sec: Option<u32>,
    pub explicit: bool,
    pub thumbnail: Option<String>,
    pub index: Option<u32>,
    pub plays: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_video_id: Option<String>,
    /// Where the audio comes from when it is not a YouTube video resolved by `video_id`
    /// (radio, podcast episode, Subsonic, device file, download export). `None` = YouTube.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<TrackSource>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum TrackSource {
    /// A direct stream URL, played as-is (no YouTube resolution). `live` = no duration/seek.
    #[serde(rename_all = "camelCase")]
    Url {
        url: String,
        #[serde(default)]
        headers: std::collections::BTreeMap<String, String>,
        #[serde(default)]
        live: bool,
    },
    /// A file on this device (absolute path or `content://` URI).
    #[serde(rename_all = "camelCase")]
    File { path: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryToggle {
    pub playlist_id: String,
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeaderInfo {
    pub title: String,
    pub subtitle: String,
    pub meta: String,
    pub description: Option<String>,
    pub thumbnail: Option<String>,
    pub artists: Vec<ArtistRef>,
    pub explicit: bool,
    pub library: Option<LibraryToggle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeChip {
    pub title: String,
    pub params: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomePage {
    #[serde(default)]
    pub chips: Vec<HomeChip>,
    pub shelves: Vec<Shelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForYouPage {
    pub signed_in: bool,
    pub chips: Vec<HomeChip>,
    pub recap_shelves: Vec<Shelf>,
    pub mixed_shelves: Vec<Shelf>,
    pub home_shelves: Vec<Shelf>,
    pub history_shelves: Vec<Shelf>,
    pub continuation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub title: String,
    pub color: String,
    pub link: BrowseLink,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryGroup {
    pub title: String,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorePage {
    pub shelves: Vec<Shelf>,
    pub categories: Vec<CategoryGroup>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumPage {
    pub id: String,
    #[serde(flatten)]
    pub header: HeaderInfo,
    pub tracks: Vec<Track>,
    pub playlist_id: Option<String>,
    pub more: Vec<Shelf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaylistPage {
    pub id: String,
    #[serde(flatten)]
    pub header: HeaderInfo,
    pub tracks: Vec<Track>,
    pub continuation: Option<String>,
    pub is_local: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionInfo {
    pub channel_id: String,
    pub subscribed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtistPage {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub hero_image: Option<String>,
    pub audience: Option<String>,
    pub subscription: Option<SubscriptionInfo>,
    pub top_songs: Vec<Track>,
    pub top_songs_see_all: Option<BrowseLink>,
    pub shelves: Vec<Shelf>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub top: Vec<MusicItem>,
    pub songs: Vec<MusicItem>,
    pub artists: Vec<MusicItem>,
    pub albums: Vec<MusicItem>,
    pub playlists: Vec<MusicItem>,
    pub videos: Vec<MusicItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionQuery {
    pub text: String,
    pub typed: String,
    pub rest: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestions {
    pub queries: Vec<SuggestionQuery>,
    pub items: Vec<MusicItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowsePage {
    pub title: String,
    pub shelves: Vec<Shelf>,
    pub grid: Vec<MusicItem>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountProfile {
    pub name: String,
    pub email: String,
    pub thumbnail: Option<String>,
}
