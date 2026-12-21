use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use super::Error;

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum LibrarySection {
    Playlists,
    LikedSongs,
    Albums,
    PlaylistTracks,
    AlbumTracks,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ResourceKind {
    Playlist,
    Album,
    Track,
    Episode,
}

impl ResourceKind {
    fn path(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Album => "album",
            Self::Track => "track",
            Self::Episode => "episode",
        }
    }

    pub fn url(self, id: &str) -> Result<String, Error> {
        validate_id(id)?;
        Ok(format!("https://open.spotify.com/{}/{id}", self.path()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryPage {
    pub items: Vec<LibraryItem>,
    pub next_offset: Option<u32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItem {
    pub id: String,
    pub kind: ResourceKind,
    pub title: String,
    pub subtitle: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_sec: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    items: Vec<Value>,
    next: Option<String>,
}

fn validate_id(id: &str) -> Result<(), Error> {
    if !id.is_empty() && id.len() <= 64 && id.bytes().all(|byte| byte.is_ascii_alphanumeric()) {
        Ok(())
    } else {
        Err(Error::InvalidItem)
    }
}

impl LibrarySection {
    pub(crate) fn path(self, id: Option<&str>) -> Result<String, Error> {
        Ok(match self {
            Self::Playlists => "me/playlists".into(),
            Self::LikedSongs => "me/tracks".into(),
            Self::Albums => "me/albums".into(),
            Self::PlaylistTracks | Self::AlbumTracks => {
                let id = id.ok_or(Error::InvalidItem)?;
                validate_id(id)?;
                match self {
                    Self::PlaylistTracks => format!("playlists/{id}/items"),
                    _ => format!("albums/{id}/tracks"),
                }
            }
        })
    }

    pub fn parse_page(
        self,
        value: Value,
        id: Option<&str>,
        offset: u32,
    ) -> Result<LibraryPage, Error> {
        let path = self.path(id)?;
        let page: Page = serde_json::from_value(value).map_err(|_| Error::Response)?;
        let next_offset = page
            .next
            .as_deref()
            .and_then(|next| Url::parse(next).ok())
            .filter(|next| {
                let expected_path = format!("/v1/{path}");
                let legacy_path = expected_path
                    .strip_suffix("/items")
                    .map(|path| format!("{path}/tracks"));
                next.scheme() == "https"
                    && next.host_str() == Some("api.spotify.com")
                    && (next.path() == expected_path || legacy_path.as_deref() == Some(next.path()))
            })
            .and_then(|next| {
                next.query_pairs()
                    .find(|(key, _)| key == "offset")?
                    .1
                    .parse::<u32>()
                    .ok()
            })
            .filter(|next| *next > offset);
        Ok(LibraryPage {
            items: page
                .items
                .iter()
                .filter_map(|value| self.parse_item(value))
                .collect(),
            next_offset,
        })
    }

    fn parse_item(self, value: &Value) -> Option<LibraryItem> {
        let default_kind = match self {
            Self::Playlists => ResourceKind::Playlist,
            Self::Albums => ResourceKind::Album,
            _ => ResourceKind::Track,
        };
        let item = match self {
            Self::Playlists | Self::AlbumTracks => value,
            Self::Albums => value.get("album")?,
            Self::LikedSongs | Self::PlaylistTracks => {
                if value["is_local"].as_bool() == Some(true) {
                    return None;
                }
                value
                    .get("item")
                    .filter(|item| !item.is_null())
                    .or_else(|| value.get("track"))?
            }
        };
        if item["is_local"].as_bool() == Some(true) {
            return None;
        }
        let id = item["id"].as_str()?;
        let kind = match item["type"].as_str() {
            Some("episode") => ResourceKind::Episode,
            Some("track" | "album" | "playlist") | None => default_kind,
            Some(_) => return None,
        };
        let title = item["name"].as_str()?.to_owned();
        let subtitle = match kind {
            ResourceKind::Playlist => item["owner"]["display_name"]
                .as_str()
                .unwrap_or("Playlist")
                .to_owned(),
            ResourceKind::Episode => item["show"]["name"]
                .as_str()
                .unwrap_or("Episode")
                .to_owned(),
            ResourceKind::Album | ResourceKind::Track => item["artists"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|artist| artist["name"].as_str())
                .collect::<Vec<_>>()
                .join(", "),
        };
        let album = match kind {
            ResourceKind::Track => item["album"]["name"].as_str().map(str::to_owned),
            _ => None,
        };
        let duration_sec = match kind {
            ResourceKind::Track | ResourceKind::Episode => item["duration_ms"]
                .as_u64()
                .map(|ms| ((ms + 500) / 1000) as u32)
                .filter(|sec| *sec > 0),
            _ => None,
        };
        let thumbnail = match kind {
            ResourceKind::Track => item["album"]["images"][0]["url"].as_str(),
            ResourceKind::Album | ResourceKind::Playlist | ResourceKind::Episode => {
                item["images"][0]["url"].as_str()
            }
        }
        .map(str::to_owned);
        Some(LibraryItem {
            id: id.to_owned(),
            kind,
            title,
            subtitle,
            url: kind.url(id).ok()?,
            album,
            duration_sec,
            thumbnail,
        })
    }
}
