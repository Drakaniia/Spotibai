mod media;

pub use media::{noop_mp3_bytes, noop_mp4_bytes, parse_byte_range};
use media::{NOOP_MP3_B64, NOOP_MP4_B64};

use crate::policy;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::resources::{MimeType, PermissionMask, Resource, ResourceType};
use adblock::Engine;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};
use ureq::Agent;

const FALLBACK_RULES: &str = include_str!("../../assets/spotify_fallback.txt");

const FILTER_LIST_URLS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
    "https://ublockorigin.github.io/uAssets/filters/filters.txt",
    "https://ublockorigin.github.io/uAssets/filters/filters-2020.txt",
    "https://ublockorigin.github.io/uAssets/filters/privacy.txt",
    "https://ublockorigin.github.io/uAssets/filters/unbreak.txt",
];

const CACHE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_LIST_BYTES: u64 = 25 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkDecision {
    Allow,
    Block,
    Redirect {
        mime: &'static str,
        body: &'static [u8],
    },
}

#[derive(Clone)]
pub struct AdblockState {
    engine: Arc<RwLock<Engine>>,
    cache_path: PathBuf,
}

impl AdblockState {
    /// Loads cached compiled engine from disk when available, otherwise falls back
    /// immediately to the bundled Spotify ruleset so blocking starts at t=0.
    pub fn load(app_data_dir: &Path) -> (Self, bool) {
        let cache_dir = app_data_dir.join("adblock");
        let cache_path = cache_dir.join(cache_file_name());

        let (engine, needs_refresh) = match load_cached_engine(&cache_path) {
            Some((cached, is_fresh)) => (cached, !is_fresh),
            None => (build_engine(&[FALLBACK_RULES]), true),
        };

        let state = Self {
            engine: Arc::new(RwLock::new(engine)),
            cache_path,
        };
        (state, needs_refresh)
    }

    pub fn check_request(
        &self,
        url: &str,
        source_url: &str,
        resource_type: &str,
        method: &str,
    ) -> NetworkDecision {
        if policy::is_core_bypass(url, source_url, resource_type) {
            return NetworkDecision::Allow;
        }
        let Ok(request) = Request::new(url, source_url, resource_type, method) else {
            return NetworkDecision::Allow;
        };
        let Ok(engine) = self.engine.read() else {
            return NetworkDecision::Allow;
        };
        let res = engine.check_network_request(&request);
        if !res.should_block() {
            return NetworkDecision::Allow;
        }
        if let Some(redirect) = res.redirect.as_deref() {
            if redirect.starts_with("data:video/mp4;")
                || (resource_type == "media" && is_video_media_url(url))
            {
                return NetworkDecision::Redirect {
                    mime: "video/mp4",
                    body: noop_mp4_bytes(),
                };
            }
            if redirect.starts_with("data:audio/mp3;") {
                return NetworkDecision::Redirect {
                    mime: "audio/mpeg",
                    body: noop_mp3_bytes(),
                };
            }
        }
        // Never hard-block HTML5 media with HTTP 403; serving silent MP4/MP3 lets
        // <video>/<audio> fire `ended` cleanly instead of stalling at 0:00.
        if resource_type == "media" {
            if is_video_media_url(url) {
                return NetworkDecision::Redirect {
                    mime: "video/mp4",
                    body: noop_mp4_bytes(),
                };
            }
            return NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            };
        }
        NetworkDecision::Block
    }

    pub fn cosmetic_css_for(&self, url: &str) -> String {
        let Ok(engine) = self.engine.read() else {
            return String::new();
        };
        let resources = engine.url_cosmetic_resources(url);
        if resources.hide_selectors.is_empty() {
            return String::new();
        }
        let selectors: Vec<String> = resources.hide_selectors.into_iter().collect();
        format!("{} {{ display: none !important; }}", selectors.join(", "))
    }

    /// Fetches EasyList + EasyPrivacy + uBlock filters, rebuilds the engine,
    /// swaps it in live, and writes the serialized engine atomically to disk.
    /// shortcut: refreshes at most once per 24h in background with no manual UI button.
    pub fn refresh_from_upstream(&self) -> Result<(), String> {
        let config = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(30)))
            .timeout_per_read(Some(Duration::from_secs(10)))
            .build();
        let agent: Agent = config.into();

        let mut downloaded = Vec::with_capacity(FILTER_LIST_URLS.len());
        for url in FILTER_LIST_URLS {
            let mut resp = agent
                .get(*url)
                .call()
                .map_err(|e| format!("failed to fetch {url}: {e}"))?;
            let text = resp
                .body_mut()
                .with_config()
                .limit(MAX_LIST_BYTES)
                .read_to_string()
                .map_err(|e| format!("failed to read {url}: {e}"))?;
            downloaded.push(text);
        }

        let mut all_lists: Vec<&str> = Vec::with_capacity(downloaded.len() + 1);
        all_lists.push(FALLBACK_RULES);
        for text in &downloaded {
            all_lists.push(text.as_str());
        }

        let new_engine = build_engine(&all_lists);
        let bytes = new_engine.serialize();

        if let Some(parent) = self.cache_path.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("mkdir failed: {e}"))?;
            cleanup_stale_caches(parent, &self.cache_path);
        }
        let tmp_path = self.cache_path.with_extension("dat.tmp");
        fs::write(&tmp_path, bytes).map_err(|e| format!("cache write failed: {e}"))?;
        fs::rename(&tmp_path, &self.cache_path).map_err(|e| format!("cache rename failed: {e}"))?;

        if let Ok(mut guard) = self.engine.write() {
            *guard = new_engine;
        }
        Ok(())
    }
}

fn is_video_media_url(raw_url: &str) -> bool {
    let lower = raw_url.to_ascii_lowercase();
    let path = lower.split(['?', '#']).next().unwrap_or("");
    path.ends_with(".mp4")
        || path.ends_with(".webm")
        || path.ends_with(".m4v")
        || path.contains("/video/")
        || lower.contains("video-fa.scdn.co")
}

fn cache_file_name() -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    for chunk in std::iter::once(FALLBACK_RULES).chain(FILTER_LIST_URLS.iter().copied()) {
        for &b in chunk.as_bytes() {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x100000001b3);
        }
    }
    format!("engine-{hash:016x}.dat")
}

fn cleanup_stale_caches(dir: &Path, keep: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path == keep {
            continue;
        }
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.starts_with("engine") && name.ends_with(".dat") {
                let _ = fs::remove_file(path);
            }
        }
    }
}

fn attach_resources(engine: &mut Engine) {
    engine.use_resources([
        Resource {
            name: "noop-1s.mp4".to_string(),
            aliases: vec!["noopmp4-1s".to_string()],
            kind: ResourceType::Mime(MimeType::VideoMp4),
            content: NOOP_MP4_B64.to_string(),
            dependencies: vec![],
            permission: PermissionMask::default(),
        },
        Resource {
            name: "noop-0.1s.mp3".to_string(),
            aliases: vec!["noopmp3-0.1s".to_string()],
            kind: ResourceType::Mime(MimeType::AudioMp3),
            content: NOOP_MP3_B64.to_string(),
            dependencies: vec![],
            permission: PermissionMask::default(),
        },
    ]);
}

fn build_engine(lists: &[&str]) -> Engine {
    let mut filter_set = FilterSet::new(false);
    let opts = ParseOptions::default();
    for list in lists {
        filter_set.add_filter_list((*list).to_string(), opts);
    }
    let mut engine = Engine::new_with_filter_set(filter_set);
    attach_resources(&mut engine);
    engine
}

fn load_cached_engine(path: &Path) -> Option<(Engine, bool)> {
    let bytes = fs::read(path).ok()?;
    let mut engine = Engine::default();
    engine.deserialize(&bytes).ok()?;
    attach_resources(&mut engine);

    let is_fresh = fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|mtime| SystemTime::now().duration_since(mtime).ok())
        .is_some_and(|age| age < CACHE_MAX_AGE);

    Some((engine, is_fresh))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fallback_state() -> AdblockState {
        AdblockState {
            engine: Arc::new(RwLock::new(build_engine(&[FALLBACK_RULES]))),
            cache_path: PathBuf::from("unused.dat"),
        }
    }

    #[test]
    fn fallback_blocks_trackers_without_stalling_ad_state_xhrs() {
        let state = fallback_state();
        assert_eq!(
            state.check_request(
                "https://adeventtracker.spotify.com/v1/event",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "POST"
            ),
            NetworkDecision::Block
        );
        assert_eq!(
            state.check_request(
                "https://gae2-spclient.spotify.com/gabo-receiver-service/v3/events",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "POST"
            ),
            NetworkDecision::Block
        );
        assert_eq!(
            state.check_request(
                "https://securepubads.g.doubleclick.net/gampad/ads",
                "https://open.spotify.com/",
                "script",
                "GET"
            ),
            NetworkDecision::Block
        );
        // Ad-state XHR handshakes must not 403-stall the player's ad-break state machine.
        assert_eq!(
            state.check_request(
                "https://spclient.wg.spotify.com/ad-logic/state/config",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "GET"
            ),
            NetworkDecision::Allow
        );
        assert_eq!(
            state.check_request(
                "https://gae2-spclient.spotify.com/ads/v2/config",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "GET"
            ),
            NetworkDecision::Allow
        );
    }

    #[test]
    fn redirects_spotify_media_ads_to_silent_mp3_while_allowing_mse_music() {
        let state = fallback_state();
        assert_eq!(
            state.check_request(
                "https://audio-ak.spotifycdn.com/audio/0123456789abcdef0123456789abcdef01234567",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            }
        );
        assert_eq!(
            state.check_request(
                "https://creativeservice-production.scdn.co/mp3-ad/ad123.mp3",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            }
        );
        // Even a third-party blocked domain requested as `media` must return silent audio/video, never 403.
        assert_eq!(
            state.check_request(
                "https://pubads.g.doubleclick.net/media/ad.mp3",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            }
        );
        assert_eq!(
            state.check_request(
                "https://video-fa.scdn.co/video/ad123.mp4",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "video/mp4",
                body: noop_mp4_bytes(),
            }
        );
        assert_eq!(
            state.check_request(
                "https://pubads.g.doubleclick.net/media/ad.mp4?foo=1",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "video/mp4",
                body: noop_mp4_bytes(),
            }
        );
        // Real encrypted music uses MSE via xmlhttprequest/fetch, never HTMLMediaElement media.
        assert_eq!(
            state.check_request(
                "https://audio-ak.spotifycdn.com/audio/0123456789abcdef0123456789abcdef01234567",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "GET"
            ),
            NetworkDecision::Allow
        );
    }

    #[test]
    fn fallback_allows_core_spotify_and_drm() {
        let state = fallback_state();
        assert_eq!(
            state.check_request(
                "https://open.spotify.com/",
                "https://open.spotify.com/",
                "document",
                "GET"
            ),
            NetworkDecision::Allow
        );
        assert_eq!(
            state.check_request(
                "https://accounts.spotify.com/en/login",
                "https://open.spotify.com/",
                "document",
                "GET"
            ),
            NetworkDecision::Allow
        );
        assert_eq!(
            state.check_request(
                "https://gae2-spclient.spotify.com/widevine-license/v1/audio/license",
                "https://open.spotify.com/",
                "xmlhttprequest",
                "POST"
            ),
            NetworkDecision::Allow
        );
    }

    #[test]
    fn engine_serialize_round_trips_and_keeps_media_redirects() {
        let engine = build_engine(&[FALLBACK_RULES]);
        let bytes = engine.serialize();
        let mut restored = Engine::default();
        restored.deserialize(&bytes).expect("deserialize should succeed");
        attach_resources(&mut restored);

        let state = AdblockState {
            engine: Arc::new(RwLock::new(restored)),
            cache_path: PathBuf::from("unused.dat"),
        };
        assert_eq!(
            state.check_request(
                "https://audio-fa.scdn.co/audio/abcdef",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            }
        );
    }

    #[test]
    fn parses_http_byte_ranges() {
        assert_eq!(parse_byte_range("bytes=0-", 813), Some((0, 812)));
        assert_eq!(parse_byte_range("bytes=10-20", 813), Some((10, 20)));
        assert_eq!(parse_byte_range("bytes=800-9999", 813), Some((800, 812)));
        assert_eq!(parse_byte_range("bytes=-100", 813), Some((713, 812)));
        assert_eq!(parse_byte_range("bytes=900-", 813), None);
        assert_eq!(parse_byte_range("bytes=20-10", 813), None);
        assert_eq!(parse_byte_range("items=0-5", 813), None);
    }

    #[test]
    fn decodes_valid_silent_media_headers() {
        let mp4 = noop_mp4_bytes();
        assert!(mp4.len() > 100);
        assert_eq!(&mp4[4..8], b"ftyp");

        let mp3 = noop_mp3_bytes();
        assert!(mp3.len() > 100);
        assert_eq!(&mp3[0..3], b"ID3");
    }

    #[test]
    fn supports_ubo_priority_redirect_syntax() {
        let ubo_rule = "||spotifycdn.com/audio/$media,redirect=noop-1s.mp4:10,domain=open.spotify.com";
        let state = AdblockState {
            engine: Arc::new(RwLock::new(build_engine(&[ubo_rule]))),
            cache_path: PathBuf::from("unused.dat"),
        };
        assert_eq!(
            state.check_request(
                "https://audio-ak.spotifycdn.com/audio/abc",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "video/mp4",
                body: noop_mp4_bytes(),
            }
        );

        // Our :20 noop-0.1s.mp3 fallback must beat uBO's :10 noop-1s.mp4 for instant skipping.
        let combined = AdblockState {
            engine: Arc::new(RwLock::new(build_engine(&[FALLBACK_RULES, ubo_rule]))),
            cache_path: PathBuf::from("unused.dat"),
        };
        assert_eq!(
            combined.check_request(
                "https://audio-ak.spotifycdn.com/audio/abc",
                "https://open.spotify.com/",
                "media",
                "GET"
            ),
            NetworkDecision::Redirect {
                mime: "audio/mpeg",
                body: noop_mp3_bytes(),
            }
        );
    }

    #[test]
    fn generates_cosmetic_css_for_spotify() {
        let state = fallback_state();
        let css = state.cosmetic_css_for("https://open.spotify.com/");
        assert!(css.contains("upgrade-button"));
        assert!(css.contains("Advertisement"));
        assert!(css.contains("display: none !important;"));
    }
}
