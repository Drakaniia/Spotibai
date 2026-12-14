//! Deezer's public API (no key, no account): artist lookup, artist radio and charts.

use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::matching::normalize;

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

    pub async fn chart(&self) -> Result<Vec<DeezerTrack>, DeezerError> {
        self.list("/chart/0/tracks", &[("limit", "30")]).await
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
