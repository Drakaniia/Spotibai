//! Deezer's public API (no key, no account): artist lookup, artist radio and charts.

use std::collections::HashMap;
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::matching::normalize;
use crate::catalog::types::Track;

const API: &str = "https://api.deezer.com";

#[derive(Debug, thiserror::Error)]
pub enum DeezerError {
    #[error("Deezer request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("Deezer error: {0}")]
    Api(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeezerArtist {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct DeezerAlbum {
    #[serde(default)]
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DeezerTrack {
    pub id: i64,
    pub title: String,
    pub artist: DeezerArtist,
    #[serde(default)]
    pub album: DeezerAlbum,
    /// Deezer's popularity score; about 900k and up for chart hits, under 200k for obscure songs.
    #[serde(default)]
    pub rank: u64,
}

#[derive(Deserialize)]
struct Page<T> {
    #[serde(default = "Vec::new")]
    data: Vec<T>,
    // Deezer reports errors (quota, bad id) in a 200 body.
    error: Option<Value>,
}

impl<T> Page<T> {
    fn into_data(self) -> Result<Vec<T>, DeezerError> {
        match self.error {
            Some(error) => Err(DeezerError::Api(error.to_string())),
            None => Ok(self.data),
        }
    }
}

pub struct DeezerClient {
    http: Client,
}

impl Default for DeezerClient {
    fn default() -> Self {
        Self::new()
    }
}

impl DeezerClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("Spotibai/0.2")
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self { http }
    }

    async fn list<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Vec<T>, DeezerError> {
        let page: Page<T> = self
            .http
            .get(format!("{API}{path}"))
            .query(query)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        page.into_data()
    }

    /// The Deezer artist named exactly `name` (ignoring case and accents), so a
    /// near-namesake never seeds the wrong radio.
    pub async fn find_artist(&self, name: &str) -> Result<Option<DeezerArtist>, DeezerError> {
        let found: Vec<DeezerArtist> = self
            .list("/search/artist", &[("q", name), ("limit", "5")])
            .await?;
        let wanted = normalize(name);
        Ok(found.into_iter().find(|artist| normalize(&artist.name) == wanted))
    }

    /// A shuffled mix of the artist and similar artists; different on every call.
    pub async fn artist_radio(&self, artist_id: i64) -> Result<Vec<DeezerTrack>, DeezerError> {
        self.list(&format!("/artist/{artist_id}/radio"), &[]).await
    }

    /// Popularity rank of the song, or `None` when Deezer has no exact title and artist match.
    pub async fn track_rank(&self, artist: &str, title: &str) -> Option<u64> {
        let query = format!("artist:\"{}\" track:\"{}\"", artist.replace('"', ""), title.replace('"', ""));
        let found: Vec<DeezerTrack> = self.list("/search/track", &[("q", &query), ("limit", "3")]).await.ok()?;
        let (artist, title) = (normalize(artist), normalize(title));
        found
            .into_iter()
            .find(|t| normalize(&t.artist.name) == artist && normalize(&t.title) == title)
            .map(|t| t.rank)
    }

    /// Popularity ranks by video id for the `tracks` Deezer matches; the rest are left out.
    pub async fn track_ranks(&self, tracks: &[Track]) -> HashMap<String, u64> {
        let lookups = tracks.iter().map(|t| async {
            let artist = t.artists.first()?.name.as_str();
            Some((t.video_id.clone(), self.track_rank(artist, &t.title).await?))
        });
        futures_util::future::join_all(lookups).await.into_iter().flatten().collect()
    }

    pub async fn chart(&self) -> Result<Vec<DeezerTrack>, DeezerError> {
        self.list("/chart/0/tracks", &[("limit", "30")]).await
    }

    /// Deezer Charts' "Top <country>" playlist, in rank order. Empty when Deezer has none.
    pub async fn country_top(&self, country: &str, limit: usize) -> Result<Vec<DeezerTrack>, DeezerError> {
        #[derive(Deserialize)]
        struct Playlist {
            id: i64,
            title: String,
            user: Option<DeezerUser>,
        }
        #[derive(Deserialize)]
        struct DeezerUser {
            name: String,
        }
        let want = format!("Top {country}");
        let found: Vec<Playlist> = self.list("/search/playlist", &[("q", &want), ("limit", "10")]).await?;
        // Search also returns user playlists; only Deezer's own chart account counts.
        let Some(playlist) = found.into_iter().find(|p| {
            p.title.eq_ignore_ascii_case(&want) && p.user.as_ref().is_some_and(|u| u.name == "Deezer Charts")
        }) else {
            return Ok(Vec::new());
        };
        self.list(&format!("/playlist/{}/tracks", playlist.id), &[("limit", &limit.to_string())]).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tracks_and_reports_body_errors() {
        let page: Page<DeezerTrack> = serde_json::from_str(
            r#"{"data":[{"id":3135556,"title":"Harder, Better, Faster, Stronger",
                "artist":{"id":27,"name":"Daft Punk"},"album":{"id":302127,"title":"Discovery"}}],"total":1}"#,
        )
        .unwrap();
        let tracks = page.into_data().unwrap();
        assert_eq!(tracks[0].artist.name, "Daft Punk");
        assert_eq!(tracks[0].album.title, "Discovery");

        let quota: Page<DeezerTrack> = serde_json::from_str(
            r#"{"error":{"type":"Exception","message":"Quota limit exceeded","code":4}}"#,
        )
        .unwrap();
        assert!(matches!(quota.into_data(), Err(DeezerError::Api(_))));
    }
}
