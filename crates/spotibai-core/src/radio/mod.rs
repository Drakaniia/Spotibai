// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/radio/Radio.kt.
// Internet radio directory via Radio Browser (radio-browser.info).

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::catalog::types::{ArtistRef, Track, TrackSource};

pub const RADIO_PREFIX: &str = "radio:";
pub const CUSTOM_PREFIX: &str = "custom-";
pub const MAX_RECENT_STATIONS: usize = 50;

const SERVERS: [&str; 4] = [
    "de1.api.radio-browser.info",
    "de2.api.radio-browser.info",
    "fi1.api.radio-browser.info",
    "nl1.api.radio-browser.info",
];

pub const RADIO_TAGS: [&str; 16] = [
    "pop",
    "rock",
    "jazz",
    "classical",
    "electronic",
    "lo-fi",
    "hip hop",
    "news",
    "ambient",
    "chillout",
    "indie",
    "metal",
    "country",
    "blues",
    "r&b",
    "talk",
];

#[derive(Debug, Error)]
pub enum RadioError {
    #[error("network error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("radio browser unavailable: {0}")]
    Unavailable(String),
    #[error("invalid stream url: {0}")]
    InvalidUrl(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadioStation {
    pub uuid: String,
    pub name: String,
    pub stream_url: String,
    #[serde(default)]
    pub favicon: Option<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub bitrate: u32,
    #[serde(default)]
    pub hls: bool,
}

impl RadioStation {
    pub fn track_id(&self) -> String {
        format!("{RADIO_PREFIX}{}", self.uuid)
    }

    pub fn is_custom(&self) -> bool {
        self.uuid.starts_with(CUSTOM_PREFIX)
    }

    pub fn to_track(&self) -> Track {
        Track {
            video_id: self.track_id(),
            title: self.name.clone(),
            artists: vec![ArtistRef {
                name: "Live radio".into(),
                id: None,
            }],
            album: None,
            duration_sec: None,
            explicit: false,
            thumbnail: self.favicon.clone(),
            index: None,
            plays: None,
            set_video_id: None,
            source: Some(TrackSource::Url {
                url: self.stream_url.clone(),
                headers: Default::default(),
                live: true,
            }),
        }
    }
}

pub fn is_radio_id(video_id: &str) -> bool {
    video_id.starts_with(RADIO_PREFIX)
}

pub fn is_stream_url(url: &str) -> bool {
    let trimmed = url.trim();
    (trimmed.starts_with("http://") || trimmed.starts_with("https://"))
        && trimmed.len() > 10
        && !trimmed.chars().any(char::is_whitespace)
}

pub fn make_custom_station(name: &str, stream_url: &str) -> Result<RadioStation, RadioError> {
    let clean_name = name.trim();
    let clean_url = stream_url.trim();
    if clean_name.is_empty() {
        return Err(RadioError::InvalidUrl("station name is empty".into()));
    }
    if !is_stream_url(clean_url) {
        return Err(RadioError::InvalidUrl(
            "stream URL must start with http:// or https://".into(),
        ));
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let uuid = format!("{CUSTOM_PREFIX}{nanos:x}");
    Ok(RadioStation {
        uuid,
        name: clean_name.to_string(),
        stream_url: clean_url.to_string(),
        favicon: None,
        homepage: None,
        tags: Vec::new(),
        country: None,
        country_code: None,
        codec: None,
        bitrate: 0,
        hls: clean_url.to_ascii_lowercase().contains(".m3u8"),
    })
}

#[derive(Clone)]
pub struct RadioService {
    http: Client,
    server: Arc<Mutex<Option<&'static str>>>,
}

impl Default for RadioService {
    fn default() -> Self {
        Self::new()
    }
}

impl RadioService {
    pub fn new() -> Self {
        let http = Client::builder()
            .user_agent("Spotibai/0.2")
            .timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            http,
            server: Arc::new(Mutex::new(None)),
        }
    }

    async fn pick_server(&self) -> Result<&'static str, RadioError> {
        if let Some(s) = *self.server.lock().unwrap() {
            return Ok(s);
        }
        let start = (SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as usize)
            % SERVERS.len();
        for i in 0..SERVERS.len() {
            let host = SERVERS[(start + i) % SERVERS.len()];
            let url = format!("https://{host}/json/stats");
            if let Ok(resp) = self.http.get(&url).send().await {
                if resp.status().is_success() {
                    *self.server.lock().unwrap() = Some(host);
                    return Ok(host);
                }
            }
        }
        Err(RadioError::Unavailable("Radio Browser isn't answering".into()))
    }

    async fn fetch_json(
        &self,
        path: &str,
        params: &[(&str, String)],
    ) -> Result<String, RadioError> {
        let host = self.pick_server().await?;
        let url = format!("https://{host}/{path}");
        let resp = self.http.get(&url).query(params).send().await?;
        if !resp.status().is_success() {
            *self.server.lock().unwrap() = None;
            return Err(RadioError::Unavailable(format!(
                "Radio Browser answered {}",
                resp.status()
            )));
        }
        Ok(resp.text().await?)
    }

    pub async fn popular(&self, limit: usize) -> Result<Vec<RadioStation>, RadioError> {
        let body = self
            .fetch_json(
                &format!("json/stations/topclick/{}", limit.clamp(1, 100)),
                &[("hidebroken", "true".into())],
            )
            .await?;
        Ok(parse_stations(&body))
    }

    pub async fn search(
        &self,
        query: Option<&str>,
        tag: Option<&str>,
        country_code: Option<&str>,
        limit: usize,
    ) -> Result<Vec<RadioStation>, RadioError> {
        let mut params = vec![
            ("hidebroken", "true".into()),
            ("order", "clickcount".into()),
            ("reverse", "true".into()),
            ("limit", limit.clamp(1, 100).to_string()),
        ];
        if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
            params.push(("name", q.to_string()));
        }
        if let Some(t) = tag.map(str::trim).filter(|s| !s.is_empty()) {
            params.push(("tag", t.to_lowercase()));
        }
        if let Some(cc) = country_code.map(str::trim).filter(|s| s.len() == 2) {
            params.push(("countrycode", cc.to_uppercase()));
        }
        let body = self.fetch_json("json/stations/search", &params).await?;
        Ok(parse_stations(&body))
    }

    pub async fn report_click(&self, uuid: &str) {
        if uuid.starts_with(CUSTOM_PREFIX) || uuid.trim().is_empty() {
            return;
        }
        if let Ok(host) = self.pick_server().await {
            let url = format!("https://{host}/json/url/{uuid}");
            let _ = self.http.get(&url).send().await;
        }
    }
}

pub fn parse_stations(body: &str) -> Vec<RadioStation> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    items
        .into_iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let uuid = str_field(obj, "stationuuid")?;
            let stream_url = str_field(obj, "url_resolved")
                .or_else(|| str_field(obj, "url"))
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"))?;
            let name = str_field(obj, "name")?;
            let favicon = str_field(obj, "favicon")
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
            let homepage = str_field(obj, "homepage")
                .filter(|u| u.starts_with("http://") || u.starts_with("https://"));
            let tags = str_field(obj, "tags")
                .map(|raw| {
                    raw.split(',')
                        .map(|t| t.trim().to_string())
                        .filter(|t| !t.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            let country = str_field(obj, "country");
            let country_code = str_field(obj, "countrycode");
            let codec = str_field(obj, "codec").filter(|c| !c.eq_ignore_ascii_case("UNKNOWN"));
            let bitrate = obj
                .get("bitrate")
                .and_then(Value::as_u64)
                .map(|b| b as u32)
                .unwrap_or(0);
            let hls = obj
                .get("hls")
                .and_then(|v| v.as_u64().map(|n| n != 0).or_else(|| v.as_bool()))
                .unwrap_or_else(|| stream_url.to_ascii_lowercase().contains(".m3u8"));
            Some(RadioStation {
                uuid,
                name,
                stream_url,
                favicon,
                homepage,
                tags,
                country,
                country_code,
                codec,
                bitrate,
                hls,
            })
        })
        .collect()
}

fn str_field(obj: &serde_json::Map<String, Value>, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_radio_browser_stations_and_filters_invalid() {
        let json = r#"[
            {
                "stationuuid": "abc-123",
                "name": "  Jazz FM 93.5 ",
                "url_resolved": "https://stream.example.com/jazz.m3u8",
                "favicon": "https://stream.example.com/logo.png",
                "tags": "jazz, smooth, , lounge",
                "country": "United Kingdom",
                "countrycode": "GB",
                "codec": "AAC",
                "bitrate": 128,
                "hls": 1
            },
            {
                "stationuuid": "bad-1",
                "name": "No Stream",
                "url": "ftp://invalid"
            }
        ]"#;
        let stations = parse_stations(json);
        assert_eq!(stations.len(), 1);
        let s = &stations[0];
        assert_eq!(s.uuid, "abc-123");
        assert_eq!(s.name, "Jazz FM 93.5");
        assert!(s.hls);
        assert_eq!(s.tags, vec!["jazz", "smooth", "lounge"]);
        let track = s.to_track();
        assert_eq!(track.video_id, "radio:abc-123");
        assert!(is_radio_id(&track.video_id));
        match track.source {
            Some(TrackSource::Url { url, live, .. }) => {
                assert_eq!(url, "https://stream.example.com/jazz.m3u8");
                assert!(live);
            }
            _ => panic!("expected live url source"),
        }
    }

    #[test]
    fn validates_custom_stream_urls() {
        assert!(is_stream_url("https://ice.somafm.com/groovesalad-128-mp3"));
        assert!(!is_stream_url("ftp://bad.example.com/stream"));
        assert!(!is_stream_url("https://has space.com/stream"));

        let st = make_custom_station("SomaFM", "https://ice.somafm.com/gs.m3u8").unwrap();
        assert!(st.is_custom());
        assert!(st.hls);
        assert!(make_custom_station("", "https://example.com/live").is_err());
    }
}
