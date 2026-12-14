// Modified 2026-12-05 for Spotibai.

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::lyrics::{model, parse, sources, ttml};

static ISRC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z]{2}[A-Z0-9]{3}\d{7}$").unwrap());
static LRCLIB_NOISE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\((?:from|feat\.?|official|lyrical|video|audio|remix)[^)]*\)|\[[^\]]*\]|\b(?:official (?:video|audio|music video)|lyrical|full song|4k video)\b",
    )
    .unwrap()
});
static SPACES_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsQuery {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub duration_ms: u64,
    pub album: Option<String>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub source: String,
    pub label: String,
    pub lines: Vec<Value>,
    pub ttml: String,
    pub word_synced: bool,
    pub synced: bool,
}

/// Providers wired in Rust with keyless HTTP access.
pub const IMPLEMENTED_SOURCES: &[&str] = &[
    "lrc-red",
    "bini",
    "better-lyrics",
    "better-lyrics-portato",
    "unison",
    "lrclib",
];

/// Resolves enabled implemented sources in the user's priority order.
pub fn resolve_source_order(source_order: &[String], disabled: &[String]) -> Vec<String> {
    let ordered = sources::ordered_sources(source_order.to_vec()).unwrap_or_default();
    ordered
        .into_iter()
        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
        .filter(|id| {
            IMPLEMENTED_SOURCES.contains(&id.as_str()) && !disabled.iter().any(|d| d == id)
        })
        .collect()
}

#[derive(Clone)]
pub struct LyricsRepository {
    http: Client,
}

impl Default for LyricsRepository {
    fn default() -> Self {
        Self::new()
    }
}

impl LyricsRepository {
    pub fn new() -> Self {
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(6))
            .timeout(Duration::from_secs(8))
            .build()
            .expect("lyrics reqwest client");
        Self { http }
    }

    async fn get_text(&self, url: &str, params: &[(&str, String)]) -> Option<String> {
        let resp = self.http.get(url).query(params).send().await.ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let body = resp.text().await.ok()?;
        (!body.trim().is_empty()).then_some(body)
    }

    pub async fn fetch_lrc_red(&self, q: &LyricsQuery) -> Option<ParsedLyrics> {
        if let Some(url) = lrc_red_document(q.isrc.as_deref()) {
            if let Some(body) = self.get_text(&url, &[]).await {
                if let Some(p) = from_ttml(&body) {
                    return Some(p);
                }
            }
        }
        None
    }

    pub async fn fetch_bini(&self, q: &LyricsQuery) -> Option<(ParsedLyrics, Option<String>)> {
        let mut params = Vec::new();
        if let Some(ref isrc) = q.isrc {
            params.push(("isrc", isrc.clone()));
        } else {
            params.push(("track", q.title.clone()));
            params.push(("artist", q.artist.clone()));
            if let Some(ref album) = q.album {
                params.push(("album", album.clone()));
            }
            if q.duration_ms > 0 {
                params.push(("duration", (q.duration_ms / 1000).to_string()));
            }
        }
        let body = self
            .get_text("https://lyrics-api.binimum.org/", &params)
            .await?;
        let json: Value = serde_json::from_str(&body).ok()?;
        let hit = json.pointer("/results/0")?;
        let url = hit.get("lyricsUrl")?.as_str()?;
        let isrc = hit.get("isrc").and_then(Value::as_str).map(ToOwned::to_owned);
        let doc = self.get_text(url, &[]).await?;
        Some((from_ttml(&doc)?, isrc))
    }

    pub async fn fetch_better_lyrics(&self, endpoint: &str, q: &LyricsQuery) -> Option<ParsedLyrics> {
        let mut params = vec![("s", q.title.clone()), ("a", q.artist.clone())];
        if q.duration_ms > 0 {
            params.push(("d", (q.duration_ms / 1000).to_string()));
        }
        if let Some(ref album) = q.album {
            params.push(("al", album.clone()));
        }
        let body = self.get_text(endpoint, &params).await?;
        from_provider(&body)
    }

    pub async fn fetch_unison(&self, q: &LyricsQuery) -> Option<ParsedLyrics> {
        let mut params = vec![("song", q.title.clone()), ("artist", q.artist.clone())];
        if let Some(ref album) = q.album {
            params.push(("album", album.clone()));
        }
        if q.duration_ms > 0 {
            params.push(("duration", (q.duration_ms / 1000).to_string()));
        }
        let body = self
            .get_text("https://unison.boidu.dev/lyrics", &params)
            .await?;
        let json: Value = serde_json::from_str(&body).ok()?;
        if json.get("success").and_then(Value::as_bool) != Some(true) {
            return None;
        }
        let data = json.get("data")?;
        let text = data.get("lyrics")?.as_str()?.trim();
        if text.is_empty() {
            return None;
        }
        let format = data.get("format").and_then(Value::as_str).unwrap_or("");
        if format.eq_ignore_ascii_case("ttml") {
            return from_ttml(text);
        }
        let sync_type = data.get("syncType").and_then(Value::as_str).unwrap_or("");
        if sync_type.eq_ignore_ascii_case("plain") {
            let lines = parse::plain_lines(text.to_string()).ok()?;
            return from_lines(lines);
        }
        let enhanced = parse::parse_enhanced_lrc(text.to_string()).unwrap_or_default();
        let lines = if enhanced.is_empty() {
            parse::parse_lrc(text.to_string()).unwrap_or_default()
        } else {
            enhanced
        };
        from_lines(lines)
    }

    pub async fn fetch_lrclib(&self, q: &LyricsQuery) -> Option<ParsedLyrics> {
        let title = lrclib_clean(&q.title);
        let artist = lrclib_clean(&q.artist);
        let secs = q.duration_ms / 1000;
        let mut synced = None;
        if secs > 0 {
            let params = vec![
                ("track_name", title.clone()),
                ("artist_name", artist.clone()),
                ("duration", secs.to_string()),
            ];
            if let Some(body) = self.get_text("https://lrclib.net/api/get", &params).await {
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    synced = v
                        .get("syncedLyrics")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                }
            }
        }
        if synced.is_none() {
            let params = vec![("track_name", title), ("artist_name", artist)];
            if let Some(body) = self
                .get_text("https://lrclib.net/api/search", &params)
                .await
            {
                if let Ok(Value::Array(hits)) = serde_json::from_str::<Value>(&body) {
                    synced = pick_lrclib_hit(&hits, secs);
                }
            }
        }
        let lrc = synced?;
        from_lines(parse::parse_lrc(lrc).ok()?)
    }

    /// Queries enabled sources in default priority order.
    pub async fn lookup(&self, raw: &LyricsQuery) -> Option<LyricsResult> {
        self.lookup_with_preferences(raw, &[], &[]).await
    }

    /// Queries enabled sources honoring user priority order and disabled list.
    pub async fn lookup_with_preferences(
        &self,
        raw: &LyricsQuery,
        source_order: &[String],
        disabled: &[String],
    ) -> Option<LyricsResult> {
        let active = resolve_source_order(source_order, disabled);
        if active.is_empty() {
            return None;
        }
        let want = |id: &str| active.iter().any(|s| s == id);

        let cleaned = LyricsQuery {
            video_id: raw.video_id.clone(),
            title: sources::for_lyrics_search(raw.title.clone()).unwrap_or_else(|_| raw.title.clone()),
            artist: sources::artist_for_lyrics_search(raw.artist.clone())
                .unwrap_or_else(|_| raw.artist.clone()),
            duration_ms: raw.duration_ms,
            album: raw.album.clone(),
            isrc: raw.isrc.clone(),
        };

        let want_bini = want("bini") || (want("lrc-red") && cleaned.isrc.is_none());
        let (bini, better, portato, unison, lrclib, lrc_red_direct) = tokio::join!(
            async {
                if want_bini {
                    self.fetch_bini(&cleaned).await
                } else {
                    None
                }
            },
            async {
                if want("better-lyrics") {
                    self.fetch_better_lyrics("https://lyrics-api.boidu.dev/getLyrics", &cleaned)
                        .await
                } else {
                    None
                }
            },
            async {
                if want("better-lyrics-portato") {
                    self.fetch_better_lyrics("https://lyrics-api.boidu.dev/portato", &cleaned)
                        .await
                } else {
                    None
                }
            },
            async {
                if want("unison") {
                    self.fetch_unison(&cleaned).await
                } else {
                    None
                }
            },
            async {
                if want("lrclib") {
                    self.fetch_lrclib(&cleaned).await
                } else {
                    None
                }
            },
            async {
                if want("lrc-red") && cleaned.isrc.is_some() {
                    self.fetch_lrc_red(&cleaned).await
                } else {
                    None
                }
            },
        );

        let (bini_parsed, bini_isrc) = match bini {
            Some((p, isrc)) => (Some(p), isrc),
            None => (None, None),
        };
        let lrc_red = match lrc_red_direct {
            Some(p) => Some(p),
            None if want("lrc-red") && cleaned.isrc.is_none() && bini_isrc.is_some() => {
                let mut with_isrc = cleaned.clone();
                with_isrc.isrc = bini_isrc;
                self.fetch_lrc_red(&with_isrc).await
            }
            None => None,
        };

        let mut results: Vec<(&str, Option<ParsedLyrics>)> = vec![
            ("lrc-red", lrc_red),
            ("bini", bini_parsed),
            ("better-lyrics", better),
            ("better-lyrics-portato", portato),
            ("unison", unison),
            ("lrclib", lrclib),
        ];

        for source_id in &active {
            if let Some((_, slot)) = results.iter_mut().find(|(id, _)| *id == source_id.as_str()) {
                if let Some(parsed) = slot.take().filter(|p| fits_duration(p, cleaned.duration_ms)) {
                    return Some(to_result(source_id, parsed));
                }
            }
        }
        None
    }
}

#[derive(Debug, Clone)]
pub struct ParsedLyrics {
    pub lines: Vec<Value>,
    pub ttml: Option<String>,
}

pub fn lrc_red_document(isrc: Option<&str>) -> Option<String> {
    let code = isrc?.trim().to_ascii_uppercase();
    ISRC_RE
        .is_match(&code)
        .then(|| format!("https://lrc.red/s/{code}.ttml"))
}

fn lrclib_clean(s: &str) -> String {
    let stripped = LRCLIB_NOISE_RE.replace_all(s, " ");
    let before_pipe = stripped.split(" | ").next().unwrap_or(&stripped);
    let collapsed = SPACES_RE.replace_all(before_pipe, " ").trim().to_string();
    if collapsed.is_empty() {
        s.to_string()
    } else {
        collapsed
    }
}

/// Max gap between track length and an lrclib search hit's length before it counts as another song or version.
const LRCLIB_DURATION_TOLERANCE_SECS: f64 = 10.0;
/// Slack for the last lyric line landing after the track ends (fade-outs, rounding).
const LYRICS_END_SLACK_MS: f64 = 5_000.0;

/// Closest-duration synced hit within tolerance; with unknown duration, lrclib's own relevance order wins.
fn pick_lrclib_hit(hits: &[Value], secs: u64) -> Option<String> {
    let synced = |h: &Value| {
        h.get("syncedLyrics")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(ToOwned::to_owned)
    };
    if secs == 0 {
        return hits.iter().find_map(synced);
    }
    hits.iter()
        .filter_map(|h| {
            let d = h.get("duration").and_then(Value::as_f64)?;
            let gap = (d - secs as f64).abs();
            (gap <= LRCLIB_DURATION_TOLERANCE_SECS).then_some((gap, synced(h)?))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, lrc)| lrc)
}

/// Rejects lyrics whose timeline runs past the end of the track: they belong to another song or version.
fn fits_duration(parsed: &ParsedLyrics, duration_ms: u64) -> bool {
    if duration_ms == 0 {
        return true;
    }
    let last_ms = parsed
        .lines
        .iter()
        .filter_map(|l| l.get("timeMs").and_then(Value::as_f64))
        .fold(0.0, f64::max);
    last_ms <= duration_ms as f64 + LYRICS_END_SLACK_MS
}

fn from_ttml(doc: &str) -> Option<ParsedLyrics> {
    let lines = parse::parse_ttml(doc.to_string()).ok()?;
    (!lines.is_empty()).then(|| ParsedLyrics {
        lines,
        ttml: Some(doc.to_string()),
    })
}

fn from_lines(lines: Vec<Value>) -> Option<ParsedLyrics> {
    let has_text = lines.iter().any(|l| {
        l.get("text")
            .and_then(Value::as_str)
            .is_some_and(|t| !t.trim().is_empty())
    });
    has_text.then_some(ParsedLyrics { lines, ttml: None })
}

fn from_provider(raw: &str) -> Option<ParsedLyrics> {
    let parsed = parse::parse_provider(raw.to_string()).ok()??;
    let lines = parsed.get("lines")?.as_array()?.clone();
    let ttml = parsed.get("ttml").and_then(Value::as_str).map(ToOwned::to_owned);
    Some(ParsedLyrics { lines, ttml })
}

fn to_result(source_id: &str, parsed: ParsedLyrics) -> LyricsResult {
    let lines = model::with_background_vocals(parsed.lines.clone()).unwrap_or(parsed.lines);
    let lines = model::with_instrumental_gaps(Value::Array(lines.clone()))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or(lines);
    let label = sources::source_by_id(source_id.to_string())
        .ok()
        .and_then(|v| v.get("label").and_then(Value::as_str).map(ToOwned::to_owned))
        .unwrap_or_else(|| source_id.to_string());
    let rendered_ttml = parsed
        .ttml
        .unwrap_or_else(|| ttml::write_ttml(lines.clone(), None).unwrap_or_default());
    let word_synced = lines.iter().any(|l| {
        l.get("words")
            .and_then(Value::as_array)
            .is_some_and(|w| !w.is_empty())
    });
    let synced = lines.iter().any(|l| {
        l.get("timeMs").and_then(Value::as_f64).unwrap_or(0.0) > 0.0
            || l.get("words")
                .and_then(Value::as_array)
                .is_some_and(|w| !w.is_empty())
    });
    LyricsResult {
        source: source_id.to_string(),
        label,
        lines,
        ttml: rendered_ttml,
        word_synced,
        synced,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_isrc_and_cleans_lrclib_titles() {
        assert_eq!(
            lrc_red_document(Some("usrc17607839")).as_deref(),
            Some("https://lrc.red/s/USRC17607839.ttml")
        );
        assert_eq!(lrc_red_document(Some("invalid")), None);
        assert_eq!(
            lrclib_clean("One More Time (Official Video) | Daft Punk"),
            "One More Time"
        );
    }

    #[test]
    fn parses_lrc_into_ttml_result() {
        let parsed = from_provider("[00:10.00]Hello world\n[00:15.50]Second line").unwrap();
        let res = to_result("lrclib", parsed);
        assert_eq!(res.label, "LRCLIB");
        assert!(res.synced);
        assert!(!res.word_synced);
        assert!(res.ttml.contains("Hello world"));
        // Leading instrumental gap inserted before 10s first line.
        assert_eq!(res.lines[0].get("text").and_then(Value::as_str), Some(""));
    }

    #[test]
    fn lrclib_hit_respects_duration() {
        let hits = vec![
            serde_json::json!({ "duration": 95.0, "syncedLyrics": "[00:01.00]short" }),
            serde_json::json!({ "duration": 212.0, "syncedLyrics": "[00:01.00]right" }),
            serde_json::json!({ "duration": 210.0, "syncedLyrics": "" }),
        ];
        // Unknown duration: first synced hit, not the shortest.
        assert_eq!(pick_lrclib_hit(&hits, 0).as_deref(), Some("[00:01.00]short"));
        assert_eq!(pick_lrclib_hit(&hits, 210).as_deref(), Some("[00:01.00]right"));
        // Nothing within tolerance: no lyrics beats wrong lyrics.
        assert_eq!(pick_lrclib_hit(&hits, 400), None);
    }

    #[test]
    fn rejects_lyrics_longer_than_track() {
        let parsed = from_provider("[00:10.00]a\n[04:00.00]b").unwrap();
        assert!(fits_duration(&parsed, 0));
        assert!(fits_duration(&parsed, 240_000));
        assert!(!fits_duration(&parsed, 180_000));
    }

    #[test]
    fn resolves_source_order_and_disabled_filters() {
        let default = resolve_source_order(&[], &[]);
        assert_eq!(default[0], "lrc-red");
        assert_eq!(default.last().map(String::as_str), Some("lrclib"));

        let custom = resolve_source_order(
            &["lrclib".into(), "bini".into()],
            &["lrc-red".into(), "unison".into()],
        );
        assert_eq!(custom[0], "lrclib");
        assert_eq!(custom[1], "bini");
        assert!(!custom.contains(&"lrc-red".to_string()));
        assert!(!custom.contains(&"unison".to_string()));
    }
}
