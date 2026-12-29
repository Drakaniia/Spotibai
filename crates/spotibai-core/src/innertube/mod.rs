// Modified 2026-12-05 for Spotibai.

pub mod clients;
pub mod parser;
mod playlist_import;
pub use playlist_import::YOUTUBE_PLAYLIST_LIMIT;
pub mod potoken;
pub mod walk;

use std::collections::{BTreeMap, HashSet};
use std::net::{IpAddr, Ipv6Addr};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
pub use reqwest::Client as HttpClient;

use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha1::{Digest, Sha1};
use thiserror::Error;
use tokio::sync::{Mutex, RwLock};

use crate::innertube::clients::{
    MUSIC_BASE, MUSIC_ORIGIN, PlayerClient, STREAM_CLIENTS, TVHTML5, WEB_REMIX, WEB_USER_AGENT,
};
use crate::innertube::potoken::PoTokenPair;

const PROBE_RANGE_BYTES: usize = 64 * 1024;
const PROBE_READ_BYTES: usize = 16 * 1024;
const TV_COOLDOWN_SECS: u64 = 10 * 60;

/// Returns true when YouTube's playability reason looks like an IP/VPN refusal or bot check.
pub(crate) fn is_vpn_refusal(reason: &str) -> bool {
    let lower = reason.to_ascii_lowercase();
    lower.contains("confirm you're not a bot")
        || lower.contains("confirm you’re not a bot")
        || lower.contains("not a bot")
        || lower.contains("this video is not available")
        || lower.contains("not made this video available in your country")
        || lower.contains("not available in your country")
        || lower.contains("sign in to confirm")
}

fn vpn_refusal_message(signed_in: bool) -> &'static str {
    if signed_in {
        "YouTube is refusing this connection. If you're on a VPN, try turning it off."
    } else {
        "YouTube is refusing this connection. If you're on a VPN, try turning it off. Signing in may help too."
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn tv_in_cooldown(until: u64, now: u64) -> bool {
    until > now
}

#[derive(Debug, Error)]
pub enum InnertubeError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unplayable: {0}")]
    Unplayable(String),
    #[error("no playable audio stream found ({0})")]
    NoStream(String),
    #[error("sign in to YouTube Music to do that")]
    NotSignedIn,
    #[error("YouTube Music refused the request: {0}")]
    Api(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackItem {
    pub video_id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrowseItem {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: String,
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SearchItem {
    Track(TrackItem),
    Browse(BrowseItem),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlbumDetail {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub tracks: Vec<TrackItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResolvedStream {
    pub video_id: String,
    pub url: String,
    pub kbps: u32,
    pub mime_type: String,
    pub client_name: String,
    pub headers: BTreeMap<String, String>,
    pub used_po_token: bool,
    /// YouTube format id of the chosen audio rendition (251 = Opus ~160 kbps, 140 = AAC 128).
    #[serde(default)]
    pub itag: Option<u32>,
    /// YouTube's own loudness measurement for the track (dB vs its reference), from the player response.
    #[serde(default)]
    pub loudness_db: Option<f64>,
    #[serde(default)]
    pub sample_rate: Option<u32>,
    #[serde(default)]
    pub channels: Option<u32>,
    /// Codec named in the mime type (`opus`, `mp4a.40.2`).
    #[serde(default)]
    pub codec: Option<String>,
    #[serde(default)]
    pub approx_duration_ms: Option<u64>,
    #[serde(default)]
    pub content_length: Option<u64>,
}

/// Which audio rendition `resolve_stream_with` aims for. `Default` = best available (the
/// historical `resolve_stream` ranking).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamQuality {
    /// Ceiling in kbps: the best rendition at or under it, else the cheapest above it
    /// (Android `StreamResolver.rankByQuality`).
    #[serde(default)]
    pub max_kbps: Option<u32>,
    /// Only AAC-in-MP4 renditions (exported downloads).
    #[serde(default)]
    pub require_mp4: bool,
}

/// A muted video rendition of a track for the synced picture (`videoDeck.ts`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoStream {
    pub video_id: String,
    pub url: String,
    pub itag: Option<u32>,
    pub mime_type: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub client_name: String,
    pub headers: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionScope {
    pub data_sync_id: Option<String>,
    pub page_id: Option<String>,
    pub auth_user: String,
    pub client_version: Option<String>,
    pub visitor_data: Option<String>,
}

#[derive(Clone)]
pub struct InnertubeClient {
    http: Client,
    http_v6: Option<Client>,
    prober: Client,
    prober_v6: Option<Client>,
    prefer_ipv6: Arc<AtomicBool>,
    tv_cooldown_until: Arc<AtomicU64>,
    visitor_data: Arc<RwLock<Option<String>>>,
    /// Separate www.youtube.com/sw.js_data visitorData for /player so WEB_REMIX browse/auth doesn't trigger FAILED_PRECONDITION.
    player_visitor_data: Arc<RwLock<Option<String>>>,
    cookie: Arc<RwLock<Option<String>>>,
    scope: Arc<RwLock<Option<SessionScope>>>,
    scope_lock: Arc<Mutex<()>>,
    hl: String,
    gl: String,
}

impl Default for InnertubeClient {
    fn default() -> Self {
        Self::new()
    }
}

impl InnertubeClient {
    pub fn new() -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(20))
            .build()
            .expect("reqwest client build");
        let http_v6 = Client::builder()
            .local_address(IpAddr::V6(Ipv6Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .build()
            .ok();
        let prober = Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(10))
            .build()
            .expect("reqwest prober build");
        let prober_v6 = Client::builder()
            .local_address(IpAddr::V6(Ipv6Addr::UNSPECIFIED))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(10))
            .build()
            .ok();
        Self {
            http,
            http_v6,
            prober,
            prober_v6,
            prefer_ipv6: Arc::new(AtomicBool::new(false)),
            tv_cooldown_until: Arc::new(AtomicU64::new(0)),
            visitor_data: Arc::new(RwLock::new(None)),
            player_visitor_data: Arc::new(RwLock::new(None)),
            cookie: Arc::new(RwLock::new(None)),
            scope: Arc::new(RwLock::new(None)),
            scope_lock: Arc::new(Mutex::new(())),
            hl: "en".into(),
            gl: "US".into(),
        }
    }

    fn active_http(&self, use_v6: bool) -> &Client {
        if use_v6 {
            self.http_v6.as_ref().unwrap_or(&self.http)
        } else {
            &self.http
        }
    }

    fn active_prober(&self) -> &Client {
        if self.prefer_ipv6.load(Ordering::Acquire) {
            self.prober_v6.as_ref().unwrap_or(&self.prober)
        } else {
            &self.prober
        }
    }

    pub fn http(&self) -> &Client {
        &self.http
    }

    pub async fn set_cookie(&self, cookie: Option<String>) {
        *self.cookie.write().await = cookie;
        *self.visitor_data.write().await = None;
        *self.scope.write().await = None;
    }

    pub async fn cookie(&self) -> Option<String> {
        self.cookie.read().await.clone()
    }

    pub async fn is_signed_in(&self) -> bool {
        self.cookie.read().await.is_some()
    }

    /// Reads ytcfg from the signed-in music.youtube.com shell once per cookie so
    /// requests carry the right `onBehalfOfUser`, `X-Goog-PageId`, and `X-Goog-AuthUser`.
    /// Fails open so a transient shell fetch error never breaks browse/library.
    pub async fn ensure_session_scope(&self) {
        let Some(session) = self.cookie.read().await.clone() else {
            return;
        };
        if self.scope.read().await.is_some() {
            return;
        }
        let _guard = self.scope_lock.lock().await;
        if self.scope.read().await.is_some() || self.cookie.read().await.as_deref() != Some(&session) {
            return;
        }
        let mut req = self
            .http
            .get(format!("{MUSIC_ORIGIN}/"))
            .header("User-Agent", WEB_USER_AGENT)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("Cookie", &session);
        if let Some(auth) = sapisid_auth_header(&session, MUSIC_ORIGIN) {
            req = req.header("Authorization", auth);
        }
        let Ok(resp) = req.send().await else {
            return;
        };
        let Ok(html) = resp.text().await else {
            return;
        };
        if self.cookie.read().await.as_deref() != Some(&session) {
            return;
        }
        if let Some(parsed) = parse_session_scope(&html) {
            if let Some(ref vd) = parsed.visitor_data {
                *self.visitor_data.write().await = Some(vd.clone());
            }
            *self.scope.write().await = Some(parsed);
        }
    }

    async fn fetch_sw_visitor_data(&self) -> Result<Option<String>, InnertubeError> {
        let body = self
            .http
            .get("https://www.youtube.com/sw.js_data")
            .header("User-Agent", WEB_USER_AGENT)
            .send()
            .await?
            .text()
            .await?;
        let trimmed = body
            .split_once('\n')
            .map(|(_, rest)| rest)
            .unwrap_or_else(|| body.get(5..).unwrap_or(&body));
        let parsed: Value = serde_json::from_str(trimmed)?;
        Ok(find_visitor_data(&parsed))
    }

    /// Mints or returns the cached Google visitorData token via `sw.js_data`.
    pub async fn ensure_visitor_data(&self, refresh: bool) -> Result<Option<String>, InnertubeError> {
        if !refresh {
            if let Some(existing) = self.visitor_data.read().await.clone() {
                return Ok(Some(existing));
            }
        }
        let found = self.fetch_sw_visitor_data().await?;
        if let Some(ref v) = found {
            *self.visitor_data.write().await = Some(v.clone());
        }
        Ok(found)
    }

    async fn ensure_player_visitor_data(&self, refresh: bool) -> Result<Option<String>, InnertubeError> {
        if !refresh {
            if let Some(existing) = self.player_visitor_data.read().await.clone() {
                return Ok(Some(existing));
            }
        }
        let found = self.fetch_sw_visitor_data().await?;
        if let Some(ref v) = found {
            *self.player_visitor_data.write().await = Some(v.clone());
        }
        Ok(found)
    }

    async fn post_music(&self, endpoint: &str, body_extras: Value) -> Result<Value, InnertubeError> {
        self.post_music_with_query(endpoint, &[], body_extras).await
    }

    async fn post_music_with_query(
        &self,
        endpoint: &str,
        query: &[(&str, &str)],
        mut body_extras: Value,
    ) -> Result<Value, InnertubeError> {
        if self.cookie.read().await.is_some() {
            self.ensure_session_scope().await;
        }
        let visitor = self.visitor_data.read().await.clone();
        let cookie = self.cookie.read().await.clone();
        let scope = self.scope.read().await.clone();
        let client_version = scope
            .as_ref()
            .and_then(|s| s.client_version.as_deref())
            .unwrap_or(WEB_REMIX.client_version);

        let mut client_ctx = json!({
            "clientName": WEB_REMIX.client_name,
            "clientVersion": client_version,
            "hl": self.hl,
            "gl": self.gl,
        });
        if let Some(ref v) = visitor {
            client_ctx["visitorData"] = Value::String(v.clone());
        }

        let mut user_ctx = json!({ "lockedSafetyMode": false });
        if let Some(ref dsid) = scope.as_ref().and_then(|s| s.data_sync_id.as_ref()) {
            user_ctx["onBehalfOfUser"] = Value::String((*dsid).clone());
        }

        let mut payload = json!({
            "context": {
                "client": client_ctx,
                "user": user_ctx,
                "request": { "useSsl": true }
            }
        });
        if let (Some(dst), Some(src)) = (payload.as_object_mut(), body_extras.as_object_mut()) {
            for (k, v) in src.iter() {
                dst.insert(k.clone(), v.clone());
            }
        }

        let mut req = self
            .http
            .post(format!("{MUSIC_BASE}/{endpoint}"))
            .query(&[("prettyPrint", "false"), ("hl", self.hl.as_str())])
            .query(query)
            .header("Content-Type", "application/json")
            .header("User-Agent", WEB_USER_AGENT)
            .header("Accept-Language", "en-US,en;q=0.9")
            .header("X-Origin", MUSIC_ORIGIN)
            .header("Origin", MUSIC_ORIGIN)
            .header("Referer", format!("{MUSIC_ORIGIN}/"))
            .header("X-YouTube-Client-Name", WEB_REMIX.client_id)
            .header("X-YouTube-Client-Version", client_version);

        if let Some(ref v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        if let Some(ref c) = cookie {
            let auth_user = scope
                .as_ref()
                .map(|s| s.auth_user.as_str())
                .unwrap_or("0");
            req = req.header("Cookie", c).header("X-Goog-AuthUser", auth_user);
            if let Some(ref page_id) = scope.as_ref().and_then(|s| s.page_id.as_ref()) {
                req = req.header("X-Goog-PageId", page_id.as_str());
            }
            if let Some(auth) = sapisid_auth_header(c, MUSIC_ORIGIN) {
                req = req.header("Authorization", auth);
            }
        }

        let http_resp = req.json(&payload).send().await?;
        if cookie.is_some() && http_resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            return Err(InnertubeError::NotSignedIn);
        }
        let resp: Value = http_resp.error_for_status()?.json().await?;
        if self.visitor_data.read().await.is_none() {
            if let Some(v) = resp
                .pointer("/responseContext/visitorData")
                .and_then(Value::as_str)
            {
                *self.visitor_data.write().await = Some(v.to_string());
            }
        }
        Ok(resp)
    }

    async fn require_session(&self) -> Result<(), InnertubeError> {
        if self.cookie.read().await.is_none() {
            return Err(InnertubeError::NotSignedIn);
        }
        Ok(())
    }

    pub async fn browse(
        &self,
        browse_id: &str,
        params: Option<&str>,
    ) -> Result<Value, InnertubeError> {
        let mut body = json!({ "browseId": browse_id });
        if let Some(p) = params {
            body["params"] = json!(p);
        }
        self.post_music("browse", body).await
    }

    pub async fn browse_continuation(&self, token: &str) -> Result<Value, InnertubeError> {
        self.post_music_with_query(
            "browse",
            &[("ctoken", token), ("continuation", token), ("type", "next")],
            json!({ "continuation": token }),
        )
        .await
    }

    pub async fn rate_video(&self, video_id: &str, liked: bool) -> Result<(), InnertubeError> {
        self.require_session().await?;
        let endpoint = if liked { "like/like" } else { "like/removelike" };
        let resp = self
            .post_music(endpoint, json!({ "target": { "videoId": video_id } }))
            .await?;
        check_api_error(&resp)
    }

    pub async fn rate_playlist(&self, playlist_id: &str, saved: bool) -> Result<(), InnertubeError> {
        self.require_session().await?;
        let raw_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let endpoint = if saved { "like/like" } else { "like/removelike" };
        let resp = self
            .post_music(endpoint, json!({ "target": { "playlistId": raw_id } }))
            .await?;
        check_api_error(&resp)
    }

    pub async fn set_subscribed(&self, channel_id: &str, subscribed: bool) -> Result<(), InnertubeError> {
        self.require_session().await?;
        let endpoint = if subscribed {
            "subscription/subscribe"
        } else {
            "subscription/unsubscribe"
        };
        let resp = self
            .post_music(endpoint, json!({ "channelIds": [channel_id] }))
            .await?;
        check_api_error(&resp)
    }

    pub async fn create_playlist(
        &self,
        title: &str,
        description: Option<&str>,
    ) -> Result<String, InnertubeError> {
        self.require_session().await?;
        let resp = self
            .post_music(
                "playlist/create",
                json!({
                    "title": title,
                    "description": description.unwrap_or(""),
                    "privacyStatus": "PRIVATE",
                }),
            )
            .await?;
        check_api_error(&resp)?;
        resp.get("playlistId")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| find_json_string(&resp, "playlistId"))
            .ok_or_else(|| InnertubeError::Api("playlist created but no playlistId returned".into()))
    }

    pub async fn rename_playlist(&self, playlist_id: &str, title: &str) -> Result<(), InnertubeError> {
        self.edit_playlist(
            playlist_id,
            json!([{
                "action": "ACTION_SET_PLAYLIST_NAME",
                "playlistName": title,
            }]),
        )
        .await?;
        Ok(())
    }

    pub async fn delete_playlist(&self, playlist_id: &str) -> Result<(), InnertubeError> {
        self.require_session().await?;
        let raw_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let resp = self
            .post_music("playlist/delete", json!({ "playlistId": raw_id }))
            .await?;
        check_api_error(&resp)
    }

    pub async fn add_to_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<Option<String>, InnertubeError> {
        let resp = self
            .edit_playlist(
                playlist_id,
                json!([{
                    "action": "ACTION_ADD_VIDEO",
                    "addedVideoId": video_id,
                    "dedupeOption": "DEDUPE_OPTION_SKIP",
                }]),
            )
            .await?;
        let set_video_id = resp
            .get("playlistEditResults")
            .and_then(Value::as_array)
            .and_then(|arr| {
                arr.iter().find_map(|entry| {
                    let added = entry.get("playlistEditVideoAddedResultData")?;
                    if added.get("videoId").and_then(Value::as_str) == Some(video_id) {
                        added.get("setVideoId").and_then(Value::as_str).map(ToOwned::to_owned)
                    } else {
                        None
                    }
                })
            });
        Ok(set_video_id)
    }

    pub async fn remove_from_playlist(
        &self,
        playlist_id: &str,
        set_video_id: &str,
        video_id: &str,
    ) -> Result<(), InnertubeError> {
        self.edit_playlist(
            playlist_id,
            json!([{
                "action": "ACTION_REMOVE_VIDEO",
                "setVideoId": set_video_id,
                "removedVideoId": video_id,
            }]),
        )
        .await?;
        Ok(())
    }

    async fn edit_playlist(&self, playlist_id: &str, actions: Value) -> Result<Value, InnertubeError> {
        self.require_session().await?;
        let raw_id = playlist_id.strip_prefix("VL").unwrap_or(playlist_id);
        let resp = self
            .post_music(
                "browse/edit_playlist",
                json!({
                    "playlistId": raw_id,
                    "actions": actions,
                }),
            )
            .await?;
        check_api_error(&resp)?;
        if let Some(status) = resp.get("status").and_then(Value::as_str) {
            if status != "STATUS_SUCCEEDED" {
                return Err(InnertubeError::Api(format!("edit_playlist failed ({status})")));
            }
        }
        Ok(resp)
    }

    pub async fn charts(&self, country: Option<&str>) -> Result<Value, InnertubeError> {
        // The params select the chart tabs (top songs, trending, top artists); without them only artists come back.
        let mut body = json!({ "browseId": "FEmusic_charts", "params": "sgYPRkVtdXNpY19leHBsb3Jl" });
        if let Some(c) = country {
            body["formData"] = json!({ "selectedValues": [c] });
        }
        self.post_music("browse", body).await
    }

    pub async fn search_raw(
        &self,
        query: &str,
        params: Option<&str>,
    ) -> Result<Value, InnertubeError> {
        let mut body = json!({ "query": query });
        if let Some(p) = params {
            body["params"] = json!(p);
        }
        self.post_music("search", body).await
    }

    pub async fn search_suggestions_raw(&self, input: &str) -> Result<Value, InnertubeError> {
        self.post_music("music/get_search_suggestions", json!({ "input": input }))
            .await
    }

    pub async fn next(&self, video_id: &str) -> Result<Value, InnertubeError> {
        self.post_music(
            "next",
            json!({
                "videoId": video_id,
                "playlistId": format!("RDAMVM{video_id}"),
                "isAudioOnly": true,
            }),
        )
        .await
    }

    pub async fn mix_queue(&self, playlist_id: &str) -> Result<Value, InnertubeError> {
        self.post_music(
            "next",
            json!({
                "playlistId": playlist_id,
                "isAudioOnly": true,
            }),
        )
        .await
    }

    pub async fn next_radio_chip(
        &self,
        video_id: Option<&str>,
        playlist_id: &str,
    ) -> Result<Value, InnertubeError> {
        let mut body = json!({
            "playlistId": playlist_id,
            "params": "wAEB",
            "enablePersistentPlaylistPanel": true,
            "isAudioOnly": true,
        });
        if let Some(vid) = video_id.filter(|s| !s.is_empty()) {
            body["videoId"] = json!(vid);
        }
        self.post_music("next", body).await
    }

    pub async fn search(&self, query: &str) -> Result<Vec<SearchItem>, InnertubeError> {
        let resp = self.post_music("search", json!({ "query": query })).await?;
        Ok(parse_search(&resp))
    }

    pub async fn album(&self, browse_id: &str) -> Result<AlbumDetail, InnertubeError> {
        let resp = self
            .post_music("browse", json!({ "browseId": browse_id }))
            .await?;
        Ok(parse_album(browse_id, &resp))
    }

    pub async fn account_menu(&self) -> Result<Value, InnertubeError> {
        self.post_music("account/account_menu", json!({})).await
    }

    pub async fn player(
        &self,
        video_id: &str,
        client: &PlayerClient,
        po_token: Option<&str>,
    ) -> Result<Value, InnertubeError> {
        let visitor = match self.player_visitor_data.read().await.clone() {
            Some(v) => Some(v),
            None => self.visitor_data.read().await.clone(),
        };
        let mut client_ctx = json!({
            "clientName": client.client_name,
            "clientVersion": client.client_version,
            "hl": self.hl,
            "gl": self.gl,
        });
        if let Some(v) = client.os_name {
            client_ctx["osName"] = json!(v);
        }
        if let Some(v) = client.os_version {
            client_ctx["osVersion"] = json!(v);
        }
        if let Some(v) = client.device_make {
            client_ctx["deviceMake"] = json!(v);
        }
        if let Some(v) = client.device_model {
            client_ctx["deviceModel"] = json!(v);
        }
        if let Some(v) = client.android_sdk_version {
            client_ctx["androidSdkVersion"] = json!(v);
        }
        if let Some(ref v) = visitor {
            client_ctx["visitorData"] = json!(v);
        }

        let mut payload = json!({
            "context": { "client": client_ctx },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        if let Some(pot) = po_token {
            payload["serviceIntegrityDimensions"] = json!({ "poToken": pot });
        }

        let use_v6 = self.prefer_ipv6.load(Ordering::Acquire) && self.http_v6.is_some();
        match self
            .send_player_request(client, &payload, visitor.as_deref(), use_v6)
            .await
        {
            Ok(resp) => Ok(resp),
            Err(first_err) => {
                // On VPNs whose IPv4 address YouTube refuses or drops, retry over IPv6 and latch
                // it so subsequent Google/audio requests use the same address family (#1273).
                let should_try_v6 = !use_v6 && self.http_v6.is_some() && should_retry_ipv6(&first_err);
                let should_fallback_v4 = use_v6 && matches!(first_err, InnertubeError::Http(_));
                if should_try_v6 {
                    if let Ok(resp) = self
                        .send_player_request(client, &payload, visitor.as_deref(), true)
                        .await
                    {
                        self.prefer_ipv6.store(true, Ordering::Release);
                        eprintln!("[spotibai] player {}: switched to IPv6 after IPv4 refusal", client.client_name);
                        return Ok(resp);
                    }
                } else if should_fallback_v4 {
                    if let Ok(resp) = self
                        .send_player_request(client, &payload, visitor.as_deref(), false)
                        .await
                    {
                        self.prefer_ipv6.store(false, Ordering::Release);
                        eprintln!("[spotibai] player {}: fell back to IPv4", client.client_name);
                        return Ok(resp);
                    }
                }
                Err(first_err)
            }
        }
    }

    async fn send_player_request(
        &self,
        client: &PlayerClient,
        payload: &Value,
        visitor: Option<&str>,
        use_v6: bool,
    ) -> Result<Value, InnertubeError> {
        let mut req = self
            .active_http(use_v6)
            .post(format!("{}/player?prettyPrint=false", client.api_base()))
            .header("Content-Type", "application/json")
            .header("User-Agent", client.user_agent)
            .header("X-YouTube-Client-Name", client.client_id)
            .header("X-YouTube-Client-Version", client.client_version);

        if let Some(origin) = client.origin {
            req = req.header("Origin", origin);
        }
        if let Some(referer) = client.referer() {
            req = req.header("Referer", referer);
        }
        if let Some(v) = visitor {
            req = req.header("X-Goog-Visitor-Id", v);
        }
        // Attach session cookies to TVHTML5 when signed in so non-Premium accounts resolve faster (#1272).
        if client.client_name == TVHTML5.client_name {
            if let Some(session) = self.cookie.read().await.clone() {
                req = req.header("Cookie", &session);
                if let Some(auth) = sapisid_auth_header(&session, client.origin.unwrap_or(MUSIC_ORIGIN)) {
                    req = req.header("Authorization", auth);
                }
            }
        }

        let resp: Value = req.json(payload).send().await?.error_for_status()?.json().await?;
        let status = resp
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str);
        if let Some(st) = status {
            if st != "OK" {
                let reason = resp
                    .pointer("/playabilityStatus/reason")
                    .and_then(Value::as_str)
                    .unwrap_or(st);
                return Err(InnertubeError::Unplayable(reason.to_string()));
            }
        }
        Ok(resp)
    }

    /// Walks unciphered PlayerClients, optionally attaching a webview-minted PoToken,
    /// selects the best audio format, and probes 16 KB from a 2 MB Range request to prove playability.
    pub async fn resolve_stream(
        &self,
        video_id: &str,
        po_token: Option<&PoTokenPair>,
    ) -> Result<ResolvedStream, InnertubeError> {
        self.resolve_stream_with(video_id, po_token, StreamQuality::default())
            .await
    }

    /// `resolve_stream` with a rendition preference (quality ceiling, MP4-only).
    pub async fn resolve_stream_with(
        &self,
        video_id: &str,
        po_token: Option<&PoTokenPair>,
        quality: StreamQuality,
    ) -> Result<ResolvedStream, InnertubeError> {
        let had_cached = self.player_visitor_data.read().await.is_some();
        let _ = self.ensure_player_visitor_data(false).await;
        match self.try_resolve_stream_with(video_id, po_token, quality).await {
            Ok(stream) => Ok(stream),
            Err(first_err) => {
                // Retry once with a fresh sw.js_data visitorData if the cached one was stale or rejected.
                if had_cached && self.ensure_player_visitor_data(true).await.is_ok() {
                    self.try_resolve_stream_with(video_id, po_token, quality)
                        .await
                } else {
                    Err(first_err)
                }
            }
        }
    }

    async fn try_resolve_stream_with(
        &self,
        video_id: &str,
        po_token: Option<&PoTokenPair>,
        quality: StreamQuality,
    ) -> Result<ResolvedStream, InnertubeError> {
        let mut errors = Vec::new();
        let mut saw_refusal = false;
        let signed_in = self.is_signed_in().await;
        let mut tried_tv_early = false;

        for &client in STREAM_CLIENTS {
            if client.client_name == TVHTML5.client_name {
                if tried_tv_early || tv_in_cooldown(self.tv_cooldown_until.load(Ordering::Acquire), now_secs()) {
                    continue;
                }
            }
            // Web BotGuard PoTokens apply to browser-shaped clients (origin.is_some()),
            // not native device clients like VISIONOS / ANDROID_VR.
            let uses_web_po = client.origin.is_some();
            let player_pot = if uses_web_po {
                po_token.map(|p| p.player_request_po_token.as_str())
            } else {
                None
            };
            let resp = match self.player(video_id, client, player_pot).await {
                Ok(r) => r,
                Err(e) => {
                    let msg = e.to_string();
                    let is_refusal = is_vpn_refusal(&msg);
                    if is_refusal {
                        saw_refusal = true;
                    }
                    if client.client_name == TVHTML5.client_name {
                        self.tv_cooldown_until
                            .store(now_secs() + TV_COOLDOWN_SECS, Ordering::Release);
                    }
                    errors.push(format!("{}: {e}", client.client_name));
                    // When signed in and a native client hits a bot-check refusal, try TVHTML5 right away (#1272).
                    if signed_in
                        && is_refusal
                        && !tried_tv_early
                        && client.client_name != TVHTML5.client_name
                        && !tv_in_cooldown(self.tv_cooldown_until.load(Ordering::Acquire), now_secs())
                    {
                        tried_tv_early = true;
                        if let Ok(tv_resp) = self.player(video_id, &TVHTML5, None).await {
                            if let Some(stream) = self
                                .pick_and_probe_stream(video_id, &TVHTML5, &tv_resp, po_token, quality, &mut errors)
                                .await
                            {
                                return Ok(stream);
                            }
                        } else {
                            self.tv_cooldown_until
                                .store(now_secs() + TV_COOLDOWN_SECS, Ordering::Release);
                        }
                    }
                    continue;
                }
            };

            if let Some(stream) = self
                .pick_and_probe_stream(video_id, client, &resp, po_token, quality, &mut errors)
                .await
            {
                return Ok(stream);
            }
        }

        if saw_refusal {
            return Err(InnertubeError::Unplayable(vpn_refusal_message(signed_in).to_string()));
        }
        Err(InnertubeError::NoStream(errors.join("; ")))
    }

    async fn pick_and_probe_stream(
        &self,
        video_id: &str,
        client: &PlayerClient,
        resp: &Value,
        po_token: Option<&PoTokenPair>,
        quality: StreamQuality,
        errors: &mut Vec<String>,
    ) -> Option<ResolvedStream> {
        let uses_web_po = client.origin.is_some();
        let formats = rank_audio_formats_with(resp, quality);
        let loudness_db = loudness_db_of(resp);
        if formats.is_empty() {
            errors.push(format!("{}: no direct audio formats", client.client_name));
            return None;
        }

        let mut last_probe = String::new();
        for fmt in formats {
            let url = match po_token {
                Some(p) if uses_web_po && !fmt.url.contains("pot=") => {
                    let sep = if fmt.url.contains('?') { '&' } else { '?' };
                    format!("{}{sep}pot={}", fmt.url, p.streaming_data_po_token)
                }
                _ => fmt.url.clone(),
            };
            let headers = PlayerClient::for_stream_url(&url).media_headers();
            match self.probe_stream(&url, &headers).await {
                Ok(()) => {
                    let codec = codec_of(&fmt.mime_type);
                    return Some(ResolvedStream {
                        video_id: video_id.to_string(),
                        url,
                        kbps: fmt.kbps,
                        mime_type: fmt.mime_type,
                        client_name: client.client_name.to_string(),
                        headers,
                        used_po_token: po_token.is_some(),
                        itag: fmt.itag,
                        loudness_db,
                        sample_rate: fmt.sample_rate,
                        channels: fmt.channels,
                        codec,
                        approx_duration_ms: fmt.approx_duration_ms,
                        content_length: fmt.content_length,
                    });
                }
                Err(reason) => last_probe = reason,
            }
        }
        errors.push(format!("{}: probe failed ({last_probe})", client.client_name));
        None
    }

    async fn probe_stream(&self, url: &str, headers: &BTreeMap<String, String>) -> Result<(), String> {
        let mut req = self
            .active_prober()
            .get(url)
            .header("Range", format!("bytes=0-{}", PROBE_RANGE_BYTES - 1));
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let mut resp = req.send().await.map_err(|e| format!("send: {e}"))?;
        let code = resp.status().as_u16();
        if !(200..=299).contains(&code) && code != 416 {
            return Err(format!("HTTP {code}"));
        }
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();
        if !ct.starts_with("audio/") {
            return Err(format!("HTTP {code} ct={ct}"));
        }
        let mut got = 0usize;
        while got < PROBE_READ_BYTES {
            match resp.chunk().await {
                Ok(Some(chunk)) => got += chunk.len(),
                Ok(None) => break,
                Err(e) => return Err(format!("read after {got}B: {e}")),
            }
        }
        if got > 0 {
            Ok(())
        } else {
            Err(format!("HTTP {code} empty body"))
        }
    }

    /// A muted video rendition (≤720p, H.264 preferred for `<video>`) from the native clients,
    /// for a picture synced to the audio the player is sounding.
    pub async fn video_stream(&self, video_id: &str) -> Result<VideoStream, InnertubeError> {
        let _ = self.ensure_player_visitor_data(false).await;
        let mut errors = Vec::new();
        for &client in STREAM_CLIENTS.iter().filter(|c| c.origin.is_none()) {
            let resp = match self.player(video_id, client, None).await {
                Ok(r) => r,
                Err(e) => {
                    errors.push(format!("{}: {e}", client.client_name));
                    continue;
                }
            };
            let formats = rank_video_formats(&resp);
            if formats.is_empty() {
                errors.push(format!("{}: no direct video formats", client.client_name));
                continue;
            }
            let mut last_probe = String::new();
            for fmt in formats {
                let headers = PlayerClient::for_stream_url(&fmt.url).media_headers();
                match self.probe_video(&fmt.url, &headers).await {
                    Ok(()) => {
                        return Ok(VideoStream {
                            video_id: video_id.to_string(),
                            url: fmt.url,
                            itag: fmt.itag,
                            mime_type: fmt.mime_type,
                            width: fmt.width,
                            height: fmt.height,
                            client_name: client.client_name.to_string(),
                            headers,
                        });
                    }
                    Err(reason) => last_probe = reason,
                }
            }
            errors.push(format!("{}: probe failed ({last_probe})", client.client_name));
        }
        Err(InnertubeError::NoStream(errors.join("; ")))
    }

    async fn probe_video(&self, url: &str, headers: &BTreeMap<String, String>) -> Result<(), String> {
        let mut req = self.prober.get(url).header("Range", "bytes=0-4095");
        for (k, v) in headers {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req.send().await.map_err(|e| format!("send: {e}"))?;
        let code = resp.status().as_u16();
        if !(200..=299).contains(&code) {
            return Err(format!("HTTP {code}"));
        }
        let ct = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if ct.starts_with("video/") {
            Ok(())
        } else {
            Err(format!("HTTP {code} ct={ct}"))
        }
    }

    /// The signed-in account's playlists a video can be saved to (YouTube Music's "Save to playlist").
    pub async fn add_to_playlist_options(&self, video_id: &str) -> Result<Value, InnertubeError> {
        self.require_session().await?;
        let resp = self
            .post_music("playlist/get_add_to_playlist", json!({ "videoIds": [video_id] }))
            .await?;
        check_api_error(&resp)?;
        Ok(resp)
    }
}

/// Returns true when an error from an IPv4 player request warrants retrying over IPv6.
fn should_retry_ipv6(err: &InnertubeError) -> bool {
    match err {
        InnertubeError::Unplayable(reason) => is_vpn_refusal(reason),
        InnertubeError::Http(e) => {
            e.is_timeout()
                || e.is_connect()
                || e.status().is_some_and(|s| s.as_u16() == 403)
        }
        _ => false,
    }
}

#[derive(Debug, Clone)]
struct AudioFormat {
    url: String,
    kbps: u32,
    mime_type: String,
    itag: Option<u32>,
    sample_rate: Option<u32>,
    channels: Option<u32>,
    approx_duration_ms: Option<u64>,
    content_length: Option<u64>,
}

impl AudioFormat {
    fn quality_score(&self) -> f64 {
        if self.mime_type.to_ascii_lowercase().contains("opus") {
            (self.kbps as f64) * 1.5
        } else {
            self.kbps as f64
        }
    }
}

/// A JSON number or numeric string (YouTube sends both).
fn num_field(item: &Value, key: &str) -> Option<u64> {
    let v = item.get(key)?;
    v.as_u64().or_else(|| v.as_str()?.parse().ok())
}

#[cfg(test)]
fn rank_audio_formats(resp: &Value) -> Vec<AudioFormat> {
    rank_audio_formats_with(resp, StreamQuality::default())
}

fn rank_audio_formats_with(resp: &Value, quality: StreamQuality) -> Vec<AudioFormat> {
    let Some(arr) = resp
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let list: Vec<AudioFormat> = arr
        .iter()
        .filter_map(|item| {
            let mime = item.get("mimeType")?.as_str()?;
            if !mime.starts_with("audio/") || (quality.require_mp4 && !mime.starts_with("audio/mp4")) {
                return None;
            }
            let url = item.get("url")?.as_str()?;
            let bitrate = num_field(item, "bitrate").unwrap_or(0);
            Some(AudioFormat {
                url: url.to_string(),
                kbps: (bitrate / 1000) as u32,
                mime_type: mime.to_string(),
                itag: num_field(item, "itag").map(|v| v as u32),
                sample_rate: num_field(item, "audioSampleRate").map(|v| v as u32),
                channels: num_field(item, "audioChannels").map(|v| v as u32),
                approx_duration_ms: num_field(item, "approxDurationMs"),
                content_length: num_field(item, "contentLength"),
            })
        })
        .collect();
    let by_score = |a: &AudioFormat, b: &AudioFormat| {
        b.quality_score()
            .partial_cmp(&a.quality_score())
            .unwrap_or(std::cmp::Ordering::Equal)
    };
    match quality.max_kbps {
        None => {
            let mut list = list;
            list.sort_by(by_score);
            list
        }
        Some(max) => {
            let (mut within, mut over): (Vec<_>, Vec<_>) = list.into_iter().partition(|f| f.kbps <= max);
            within.sort_by(by_score);
            over.sort_by_key(|f| f.kbps);
            within.extend(over);
            within
        }
    }
}

/// YouTube's loudness figure: `playerConfig.audioConfig.loudnessDb`, else the first audio
/// format carrying one (Android `StreamResolver.rememberLoudness`).
fn loudness_db_of(resp: &Value) -> Option<f64> {
    resp.pointer("/playerConfig/audioConfig/loudnessDb")
        .and_then(Value::as_f64)
        .or_else(|| {
            resp.pointer("/streamingData/adaptiveFormats")?
                .as_array()?
                .iter()
                .filter(|f| f.get("mimeType").and_then(Value::as_str).is_some_and(|m| m.starts_with("audio/")))
                .find_map(|f| f.get("loudnessDb").and_then(Value::as_f64))
        })
}

fn codec_of(mime: &str) -> Option<String> {
    let start = mime.find("codecs=\"")? + 8;
    let rest = &mime[start..];
    Some(rest[..rest.find('"')?].to_string())
}

struct VideoFormat {
    url: String,
    itag: Option<u32>,
    mime_type: String,
    width: Option<u32>,
    height: Option<u32>,
}

/// Video-only renditions worth showing: at most 720p (a picture behind lyrics, not a film),
/// tallest first, H.264 ahead of other codecs at the same height for `<video>` support.
fn rank_video_formats(resp: &Value) -> Vec<VideoFormat> {
    let Some(arr) = resp
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let mut list: Vec<VideoFormat> = arr
        .iter()
        .filter_map(|item| {
            let mime = item.get("mimeType")?.as_str()?;
            if !mime.starts_with("video/") {
                return None;
            }
            let height = num_field(item, "height").map(|v| v as u32);
            if height.is_some_and(|h| h > 720) {
                return None;
            }
            Some(VideoFormat {
                url: item.get("url")?.as_str()?.to_string(),
                itag: num_field(item, "itag").map(|v| v as u32),
                mime_type: mime.to_string(),
                width: num_field(item, "width").map(|v| v as u32),
                height,
            })
        })
        .collect();
    list.sort_by_key(|f| {
        (
            std::cmp::Reverse(f.height.unwrap_or(0)),
            !f.mime_type.contains("avc1"),
        )
    });
    list
}

fn find_visitor_data(val: &Value) -> Option<String> {
    match val {
        Value::Array(arr) => arr.iter().find_map(find_visitor_data),
        Value::String(s) => is_visitor_data(s).then(|| s.clone()),
        _ => None,
    }
}

fn is_visitor_data(s: &str) -> bool {
    s.starts_with("Cg")
        && s.len() >= 42
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'%' | b'-'))
}

fn check_api_error(resp: &Value) -> Result<(), InnertubeError> {
    if let Some(err) = resp.get("error") {
        let code = err.get("code").and_then(Value::as_u64);
        let status = err.get("status").and_then(Value::as_str);
        if code == Some(401) || status == Some("UNAUTHENTICATED") {
            return Err(InnertubeError::NotSignedIn);
        }
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| err.to_string());
        return Err(InnertubeError::Api(msg));
    }
    Ok(())
}

fn find_json_string(val: &Value, key: &str) -> Option<String> {
    match val {
        Value::Object(map) => map
            .get(key)
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .or_else(|| map.values().find_map(|v| find_json_string(v, key))),
        Value::Array(arr) => arr.iter().find_map(|v| find_json_string(v, key)),
        _ => None,
    }
}

static CONFIG_LOGGED_IN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""LOGGED_IN"\s*:\s*(true|false)"#).unwrap());
static CONFIG_DATASYNC_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""DATASYNC_ID"\s*:\s*"([^"]+)""#).unwrap());
static CONFIG_PAGE_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""DELEGATED_SESSION_ID"\s*:\s*"([^"]+)""#).unwrap());
static CONFIG_SESSION_INDEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""SESSION_INDEX"\s*:\s*"?(\d+)"#).unwrap());
static CONFIG_VISITOR_DATA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""VISITOR_DATA"\s*:\s*"([^"]+)""#).unwrap());
static CONFIG_CLIENT_VERSION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""INNERTUBE_CLIENT_VERSION"\s*:\s*"([^"]+)""#).unwrap());

pub(crate) fn parse_session_scope(html: &str) -> Option<SessionScope> {
    let signed_in = CONFIG_LOGGED_IN
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str() == "true")
        .unwrap_or(false);
    let client_version = CONFIG_CLIENT_VERSION
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());

    if !signed_in {
        return client_version.map(|cv| SessionScope {
            data_sync_id: None,
            page_id: None,
            auth_user: "0".into(),
            client_version: Some(cv),
            visitor_data: None,
        });
    }

    let data_sync_id = CONFIG_DATASYNC_ID
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().split("||").next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());
    let page_id = CONFIG_PAGE_ID
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty());
    let auth_user = CONFIG_SESSION_INDEX
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| "0".into());
    let visitor_data = CONFIG_VISITOR_DATA
        .captures(html)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .filter(|s| !s.is_empty());

    Some(SessionScope {
        data_sync_id,
        page_id,
        auth_user,
        client_version,
        visitor_data,
    })
}

fn cookie_map(cookie_header: &str) -> BTreeMap<&str, &str> {
    let mut map = BTreeMap::new();
    for part in cookie_header.split(';') {
        if let Some((k, v)) = part.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            if !k.is_empty() && !v.is_empty() {
                map.insert(k, v);
            }
        }
    }
    map
}

pub fn sapisid_from(cookie_header: &str) -> Option<String> {
    let map = cookie_map(cookie_header);
    for key in ["SAPISID", "__Secure-3PAPISID", "__Secure-1PAPISID"] {
        if let Some(v) = map.get(key) {
            return Some((*v).to_string());
        }
    }
    None
}

pub fn sapisid_hash(sapisid: &str, origin: &str) -> String {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    sapisid_hash_at(sapisid, origin, ts)
}

fn sapisid_hash_at(sapisid: &str, origin: &str, ts: u64) -> String {
    sapisid_scheme_hash_at("SAPISIDHASH", sapisid, origin, ts)
}

fn sapisid_scheme_hash_at(scheme: &str, sapisid: &str, origin: &str, ts: u64) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("{ts} {sapisid} {origin}").as_bytes());
    let digest = hasher.finalize();
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!("{scheme} {ts}_{hex}")
}

/// Builds the Innertube `Authorization` header using the matching scheme for each SAPISID cookie present.
pub fn sapisid_auth_header(cookie_header: &str, origin: &str) -> Option<String> {
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    sapisid_auth_header_at(cookie_header, origin, ts)
}

fn sapisid_auth_header_at(cookie_header: &str, origin: &str, ts: u64) -> Option<String> {
    let map = cookie_map(cookie_header);
    let parts: Vec<String> = [
        ("SAPISID", "SAPISIDHASH"),
        ("__Secure-1PAPISID", "SAPISID1PHASH"),
        ("__Secure-3PAPISID", "SAPISID3PHASH"),
    ]
    .into_iter()
    .filter_map(|(key, scheme)| {
        map.get(key)
            .map(|v| sapisid_scheme_hash_at(scheme, v, origin, ts))
    })
    .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

fn collect_renderers<'a>(root: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match root {
        Value::Object(map) => {
            if let Some(hit) = map.get(name) {
                if hit.is_object() {
                    out.push(hit);
                }
            }
            for v in map.values() {
                collect_renderers(v, name, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_renderers(v, name, out);
            }
        }
        _ => {}
    }
}

fn runs_text(val: Option<&Value>) -> String {
    val.and_then(|v| v.get("runs"))
        .and_then(Value::as_array)
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

fn best_thumb(renderer: &Value) -> Option<String> {
    renderer
        .pointer("/thumbnail/musicThumbnailRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|t| {
            let url = t.get("url")?.as_str()?;
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((w, url))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, u)| u.to_string())
}

fn parse_search(resp: &Value) -> Vec<SearchItem> {
    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);

    let mut seen = HashSet::new();
    let mut out = Vec::new();

    for r in rows {
        let cols = r.get("flexColumns").and_then(Value::as_array);
        let title = runs_text(
            cols.and_then(|c| c.first())
                .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
        );
        if title.trim().is_empty() {
            continue;
        }
        let subtitle = runs_text(
            cols.and_then(|c| c.get(1))
                .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
        );

        if let Some(browse_id) = r
            .pointer("/navigationEndpoint/browseEndpoint/browseId")
            .and_then(Value::as_str)
        {
            let page_type = r
                .pointer("/navigationEndpoint/browseEndpoint/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
                .and_then(Value::as_str)
                .unwrap_or("");
            let kind = if page_type.contains("ALBUM") {
                "album"
            } else if page_type.contains("ARTIST") {
                "artist"
            } else if page_type.contains("PLAYLIST") {
                "playlist"
            } else {
                "other"
            };
            if seen.insert(format!("b:{browse_id}")) {
                out.push(SearchItem::Browse(BrowseItem {
                    browse_id: browse_id.to_string(),
                    title,
                    subtitle,
                    kind: kind.to_string(),
                    thumbnail_url: best_thumb(r),
                }));
            }
            continue;
        }

        if let Some(video_id) = find_video_id(r) {
            if seen.insert(format!("v:{video_id}")) {
                out.push(SearchItem::Track(TrackItem {
                    video_id,
                    title,
                    subtitle,
                    thumbnail_url: best_thumb(r),
                }));
            }
        }
    }
    out
}

fn parse_album(browse_id: &str, resp: &Value) -> AlbumDetail {
    let header = resp
        .pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer")
        .or_else(|| resp.pointer("/header/musicDetailHeaderRenderer"));
    let title = runs_text(header.and_then(|h| h.get("title")));
    let subtitle = runs_text(header.and_then(|h| h.get("subtitle")));

    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);

    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for r in rows {
        let Some(video_id) = find_video_id(r) else {
            continue;
        };
        if !seen.insert(video_id.clone()) {
            continue;
        }
        let cols = r.get("flexColumns").and_then(Value::as_array);
        let row_title = runs_text(
            cols.and_then(|c| c.first())
                .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
        );
        if row_title.trim().is_empty() {
            continue;
        }
        let row_sub = runs_text(
            cols.and_then(|c| c.get(1))
                .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
        );
        tracks.push(TrackItem {
            video_id,
            title: row_title,
            subtitle: row_sub,
            thumbnail_url: best_thumb(r),
        });
    }

    AlbumDetail {
        browse_id: browse_id.to_string(),
        title,
        subtitle,
        tracks,
    }
}

fn find_video_id(renderer: &Value) -> Option<String> {
    renderer
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            renderer.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .or_else(|| {
            renderer.pointer(
                "/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId",
            )
        })
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visitor_data_shape() {
        let v = json!([["noise", ["Cgt4YzV2YjFuM200ayjB8c69BjIKCgJVUxIEGgAgWg%3D%3D"]]]);
        assert_eq!(
            find_visitor_data(&v).as_deref(),
            Some("Cgt4YzV2YjFuM200ayjB8c69BjIKCgJVUxIEGgAgWg%3D%3D")
        );
    }

    #[test]
    fn sapisid_extraction_and_hash() {
        let cookie = "PREF=1; __Secure-3PAPISID=fallback; SAPISID=primary/abc";
        assert_eq!(sapisid_from(cookie).as_deref(), Some("primary/abc"));
        let h = sapisid_hash_at("secret", MUSIC_ORIGIN, 1700000000);
        assert!(h.starts_with("SAPISIDHASH 1700000000_"));
        assert_eq!(h.len(), "SAPISIDHASH 1700000000_".len() + 40);

        let only_3p = sapisid_auth_header_at("__Secure-3PAPISID=tok3", MUSIC_ORIGIN, 1700000000).unwrap();
        assert!(only_3p.starts_with("SAPISID3PHASH 1700000000_"));

        let multi = sapisid_auth_header_at("SAPISID=a; __Secure-1PAPISID=b; __Secure-3PAPISID=c", MUSIC_ORIGIN, 1700000000).unwrap();
        assert!(multi.contains("SAPISIDHASH 1700000000_"));
        assert!(multi.contains("SAPISID1PHASH 1700000000_"));
        assert!(multi.contains("SAPISID3PHASH 1700000000_"));
    }

    #[test]
    fn api_error_maps_401_to_not_signed_in() {
        let unauth = json!({ "error": { "code": 401, "status": "UNAUTHENTICATED", "message": "Request is missing required authentication credential." } });
        assert!(matches!(check_api_error(&unauth), Err(InnertubeError::NotSignedIn)));
    }

    #[test]
    fn session_scope_parses_signed_in_and_signed_out_shells() {
        let html = r#"ytcfg.set({"LOGGED_IN":true,"DATASYNC_ID":"12345||99999","DELEGATED_SESSION_ID":"page_7","SESSION_INDEX":"1","VISITOR_DATA":"Cgtabc123","INNERTUBE_CLIENT_VERSION":"1.20261201.01.00"});"#;
        let scope = parse_session_scope(html).unwrap();
        assert_eq!(scope.data_sync_id.as_deref(), Some("12345"));
        assert_eq!(scope.page_id.as_deref(), Some("page_7"));
        assert_eq!(scope.auth_user, "1");
        assert_eq!(scope.visitor_data.as_deref(), Some("Cgtabc123"));
        assert_eq!(scope.client_version.as_deref(), Some("1.20261201.01.00"));

        let out_html = r#"ytcfg.set({"LOGGED_IN":false,"DATASYNC_ID":"bogus||1","INNERTUBE_CLIENT_VERSION":"1.20261201.01.00"});"#;
        let out = parse_session_scope(out_html).unwrap();
        assert!(out.data_sync_id.is_none());
        assert!(out.page_id.is_none());
        assert_eq!(out.auth_user, "0");
    }

    #[test]
    fn opus_outranks_same_bitrate_aac() {
        let resp = json!({
            "streamingData": {
                "adaptiveFormats": [
                    { "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "url": "https://a" },
                    { "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 130000, "url": "https://b" }
                ]
            }
        });
        let ranked = rank_audio_formats(&resp);
        assert_eq!(ranked[0].url, "https://b");
    }

    #[tokio::test]
    async fn player_visitor_data_isolated_from_music_cookie_reset() {
        let client = InnertubeClient::new();
        *client.visitor_data.write().await = Some("music_vd".into());
        *client.player_visitor_data.write().await = Some("player_vd".into());
        client.set_cookie(Some("SAPISID=abc".into())).await;
        assert!(client.visitor_data.read().await.is_none());
        assert_eq!(
            client.player_visitor_data.read().await.as_deref(),
            Some("player_vd")
        );
    }

    #[tokio::test]
    #[ignore = "live network check for M0 spike 1"]
    async fn live_search_album_and_stream() {
        let client = InnertubeClient::new();
        let visitor = client.ensure_visitor_data(false).await.unwrap();
        println!("visitor_data = {visitor:?}");
        assert!(visitor.is_some());

        let results = client.search("Daft Punk Discovery").await.unwrap();
        println!("search count = {}", results.len());
        assert!(!results.is_empty());

        let album_id = results
            .iter()
            .find_map(|r| match r {
                SearchItem::Browse(b) if b.kind == "album" => Some(b.browse_id.clone()),
                _ => None,
            })
            .expect("expected an album in search results");
        println!("album_id = {album_id}");

        let album = client.album(&album_id).await.unwrap();
        println!("album title = {:?}, tracks = {}", album.title, album.tracks.len());
        assert!(!album.tracks.is_empty());

        let video_id = &album.tracks[0].video_id;
        println!("resolving video_id = {video_id} ({})", album.tracks[0].title);

        for c in [&clients::ANDROID_VR, &clients::IOS, &clients::ANDROID_MUSIC, &clients::TVHTML5] {
            match client.player(video_id, c, None).await {
                Ok(resp) => {
                    let sd = resp.get("streamingData");
                    let keys: Vec<&str> = sd
                        .and_then(Value::as_object)
                        .map(|m| m.keys().map(String::as_str).collect())
                        .unwrap_or_default();
                    let fmts = rank_audio_formats(&resp);
                    println!(
                        "client={} OK streamingData keys={keys:?} direct_audio={}",
                        c.client_name,
                        fmts.len()
                    );
                    if let Some(f) = fmts.first() {
                        let parsed = url::Url::parse(&f.url).ok();
                        let qkeys: Vec<String> = parsed
                            .map(|u| u.query_pairs().map(|(k, _)| k.into_owned()).collect())
                            .unwrap_or_default();
                        println!("  top fmt: {} kbps {} qkeys={qkeys:?}", f.kbps, f.mime_type);
                    }
                }
                Err(e) => println!("client={} ERR {e}", c.client_name),
            }
        }

        let challenge = potoken::fetch_challenge(client.http()).await.unwrap();
        println!("botguard challenge globalName = {}", challenge["globalName"]);
        assert!(challenge["globalName"].is_string());

        match client.resolve_stream(video_id, None).await {
            Ok(stream) => {
                println!(
                    "resolved via {} @ {} kbps ({}) url_len={}",
                    stream.client_name,
                    stream.kbps,
                    stream.mime_type,
                    stream.url.len()
                );
            }
            Err(e) => {
                println!("resolve_stream without PoToken: {e}");
            }
        }
    }

    #[test]
    fn vpn_refusal_and_tv_cooldown_helpers() {
        assert!(is_vpn_refusal("Sign in to confirm you're not a bot"));
        assert!(is_vpn_refusal("Sign in to confirm you’re not a bot"));
        assert!(is_vpn_refusal("This video is not available"));
        assert!(is_vpn_refusal("The uploader has not made this video available in your country"));
        assert!(!is_vpn_refusal("Private video"));
        assert!(tv_in_cooldown(200, 100));
        assert!(!tv_in_cooldown(100, 100));
        assert!(!tv_in_cooldown(0, 100));
        assert!(vpn_refusal_message(false).contains("Signing in may help"));
        assert!(!vpn_refusal_message(true).contains("Signing in may help"));
    }
}
