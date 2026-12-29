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
    "youtube-music",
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
        let search_params = vec![("track_name", title.clone()), ("artist_name", artist.clone())];
        let mut search_hits: Vec<Value> = Vec::new();
        if let Some(body) = self
            .get_text("https://lrclib.net/api/search", &search_params)
            .await
        {
            if let Ok(Value::Array(hits)) = serde_json::from_str::<Value>(&body) {
                if let Some(word_synced) = pick_lrclib_words(&hits, &title, secs) {
                    return Some(word_synced);
                }
                search_hits = hits;
            }
        }
        let mut synced = None;
        if secs > 0 {
            let params = vec![
                ("track_name", title),
                ("artist_name", artist),
                ("duration", secs.to_string()),
            ];
            if let Some(body) = self.get_text("https://lrclib.net/api/get", &params).await {
                if let Ok(v) = serde_json::from_str::<Value>(&body) {
                    if let Some(lf) = v.get("lyricsfile").and_then(Value::as_str) {
                        if let Some(word_synced) = parse_lyricsfile(lf) {
                            return Some(word_synced);
                        }
                    }
                    synced = v
                        .get("syncedLyrics")
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned);
                }
            }
        }
        if synced.is_none() {
            synced = pick_lrclib_hit(&search_hits, secs);
        }
        let lrc = synced?;
        from_lines(parse::parse_lrc(lrc).ok()?)
    }

    /// Signed-out YouTube Music Lyrics tab (`MPLY...`), preferring ANDROID_MUSIC synced timings.
    pub async fn fetch_youtube_music(
        &self,
        video_id: &str,
        duration_ms: u64,
    ) -> Option<ParsedLyrics> {
        if video_id.trim().is_empty() {
            return None;
        }
        let watch: Value = self
            .http
            .post("https://music.youtube.com/youtubei/v1/next")
            .query(&[("prettyPrint", "false")])
            .json(&serde_json::json!({
                "context": { "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20260401.01.00", "hl": "en", "gl": "US" } },
                "videoId": video_id,
            }))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let browse_id = watch
            .pointer("/contents/singleColumnMusicWatchNextResultsRenderer/tabbedRenderer/watchNextTabbedResultsRenderer/tabs")
            .and_then(Value::as_array)?
            .iter()
            .filter_map(|t| t.pointer("/tabRenderer/endpoint/browseEndpoint/browseId").and_then(Value::as_str))
            .find(|id| id.starts_with("MPLY"))?;

        const ANDROID_VER: &str = "9.50.51";
        const FIELDS: &str = "contents/elementRenderer/newElement/type/componentType/model/timedLyricsModel/lyricsData/timedLyricsData(lyricLine,cueRange)";
        let timed_resp = self
            .http
            .post("https://music.youtube.com/youtubei/v1/browse")
            .query(&[("prettyPrint", "false"), ("fields", FIELDS)])
            .header(
                "User-Agent",
                format!("com.google.android.apps.youtube.music/{ANDROID_VER} (Linux; U; Android 14) gzip"),
            )
            .header("X-YouTube-Client-Name", "21")
            .header("X-YouTube-Client-Version", ANDROID_VER)
            .json(&serde_json::json!({
                "context": { "client": { "clientName": "ANDROID_MUSIC", "clientVersion": ANDROID_VER, "hl": "en", "gl": "US" } },
                "browseId": browse_id,
            }))
            .send()
            .await
            .ok();
        if let Some(resp) = timed_resp.filter(|r| r.status().is_success()) {
            if let Ok(tab) = resp.json::<Value>().await {
                if let Some(parsed) = parse_youtube_timed_lyrics(&tab, duration_ms) {
                    return Some(parsed);
                }
            }
        }
        // Fallback: plain lyrics from WEB_REMIX browse page.
        let page: Value = self
            .http
            .post("https://music.youtube.com/youtubei/v1/browse")
            .query(&[("prettyPrint", "false")])
            .json(&serde_json::json!({
                "context": { "client": { "clientName": "WEB_REMIX", "clientVersion": "1.20260401.01.00", "hl": "en", "gl": "US" } },
                "browseId": browse_id,
            }))
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?
            .json()
            .await
            .ok()?;
        let text: String = page
            .pointer("/contents/sectionListRenderer/contents")
            .and_then(Value::as_array)?
            .iter()
            .filter_map(|s| s.pointer("/musicDescriptionShelfRenderer/description/runs").and_then(Value::as_array))
            .flatten()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect();
        if text.trim().is_empty() {
            return None;
        }
        from_lines(parse::plain_lines(text).ok()?)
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
        let (bini, better, portato, unison, youtube, lrclib, lrc_red_direct) = tokio::join!(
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
                if want("youtube-music") {
                    self.fetch_youtube_music(&cleaned.video_id, cleaned.duration_ms)
                        .await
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
            ("youtube-music", youtube),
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

/// Max gap for LRCLib word-synced matching; tighter than line-synced since word timings are version-sensitive.
const LRCLIB_WORD_TOLERANCE_SECS: f64 = 3.0;

fn lrclib_name(s: &str) -> String {
    SPACES_RE
        .replace_all(s.trim(), " ")
        .to_ascii_lowercase()
}

fn pick_lrclib_words(hits: &[Value], title: &str, secs: u64) -> Option<ParsedLyrics> {
    if secs == 0 {
        return None;
    }
    let want_title = lrclib_name(title);
    let mut near: Vec<(f64, &str)> = hits
        .iter()
        .filter_map(|h| {
            if h.get("hasWordSync").and_then(Value::as_bool) != Some(true) {
                return None;
            }
            let d = h.get("duration").and_then(Value::as_f64)?;
            let gap = (d - secs as f64).abs();
            if gap > LRCLIB_WORD_TOLERANCE_SECS {
                return None;
            }
            let name = h.get("trackName").and_then(Value::as_str)?;
            if lrclib_name(name) != want_title {
                return None;
            }
            let lf = h.get("lyricsfile").and_then(Value::as_str)?;
            Some((gap, lf))
        })
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.into_iter().find_map(|(_, lf)| parse_lyricsfile(lf))
}

fn unquote_yaml(raw: &str) -> String {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')) {
        return inner.replace("''", "'");
    }
    if let Some(inner) = s.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        return inner.replace("\\\"", "\"").replace("\\\\", "\\");
    }
    s.to_string()
}

/// Minimal parser for LRCLib's `Lyricsfile 1.0` YAML word-timed format without adding `serde_yaml`.
fn parse_lyricsfile(text: &str) -> Option<ParsedLyrics> {
    #[derive(Default)]
    struct Cue {
        text: String,
        start_ms: Option<f64>,
        end_ms: Option<f64>,
        words: Vec<(String, Option<f64>, Option<f64>)>,
    }

    let mut is_v1 = false;
    let mut in_lines = false;
    let mut in_words = false;
    let mut line_indent: Option<usize> = None;
    let mut cues: Vec<Cue> = Vec::new();

    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.bytes().take_while(|&b| b == b' ').count();
        if indent == 0 && !trimmed.starts_with("- ") {
            if let Some(val) = trimmed.strip_prefix("version:") {
                is_v1 = unquote_yaml(val) == "1.0";
            } else if trimmed == "lines:" {
                in_lines = true;
                in_words = false;
                line_indent = None;
            } else {
                in_lines = false;
                in_words = false;
                line_indent = None;
            }
            continue;
        }
        if !in_lines {
            continue;
        }
        if trimmed.starts_with("- ") && line_indent.is_none_or(|li| indent <= li) {
            line_indent = Some(indent);
            in_words = false;
            let mut cue = Cue::default();
            if let Some(val) = trimmed[2..].trim().strip_prefix("text:") {
                cue.text = unquote_yaml(val);
            } else if let Some(val) = trimmed[2..].trim().strip_prefix("start_ms:") {
                cue.start_ms = val.trim().parse::<f64>().ok();
            } else if let Some(val) = trimmed[2..].trim().strip_prefix("end_ms:") {
                cue.end_ms = val.trim().parse::<f64>().ok();
            }
            cues.push(cue);
            continue;
        }
        let Some(cur) = cues.last_mut() else {
            continue;
        };
        if !in_words {
            if trimmed == "words:" {
                in_words = true;
            } else if let Some(val) = trimmed.strip_prefix("text:") {
                cur.text = unquote_yaml(val);
            } else if let Some(val) = trimmed.strip_prefix("start_ms:") {
                cur.start_ms = val.trim().parse::<f64>().ok();
            } else if let Some(val) = trimmed.strip_prefix("end_ms:") {
                cur.end_ms = val.trim().parse::<f64>().ok();
            }
            continue;
        }
        if let Some(after) = trimmed.strip_prefix("- ") {
            let mut w = (String::new(), None, None);
            if let Some(val) = after.trim().strip_prefix("text:") {
                w.0 = unquote_yaml(val);
            } else if let Some(val) = after.trim().strip_prefix("start_ms:") {
                w.1 = val.trim().parse::<f64>().ok();
            } else if let Some(val) = after.trim().strip_prefix("end_ms:") {
                w.2 = val.trim().parse::<f64>().ok();
            }
            cur.words.push(w);
        } else if let Some(w) = cur.words.last_mut() {
            if let Some(val) = trimmed.strip_prefix("text:") {
                w.0 = unquote_yaml(val);
            } else if let Some(val) = trimmed.strip_prefix("start_ms:") {
                w.1 = val.trim().parse::<f64>().ok();
            } else if let Some(val) = trimmed.strip_prefix("end_ms:") {
                w.2 = val.trim().parse::<f64>().ok();
            }
        }
    }

    if !is_v1 || cues.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for (i, cue) in cues.iter().enumerate() {
        let start = cue.start_ms?;
        if start < 0.0 || cue.text.trim().is_empty() {
            continue;
        }
        let next_start = cues.get(i + 1).and_then(|n| n.start_ms).unwrap_or(start);
        let line_end = cue.end_ms.unwrap_or(next_start).max(start);
        let mut word_vals = Vec::new();
        for (j, (wtext, ws, we)) in cue.words.iter().enumerate() {
            let Some(w_start) = *ws else { continue };
            if w_start < 0.0 {
                return None;
            }
            let w_next = cue
                .words
                .get(j + 1)
                .and_then(|(_, ns, _)| *ns)
                .unwrap_or(line_end);
            let w_end = we.unwrap_or(w_next).max(w_start);
            let t = wtext.trim();
            if !t.is_empty() {
                word_vals.push(serde_json::json!({
                    "startMs": w_start,
                    "endMs": w_end,
                    "text": t,
                    "syllables": [],
                }));
            }
        }
        lines.push(serde_json::json!({
            "timeMs": start,
            "text": cue.text.trim(),
            "words": word_vals,
            "sungUntilMs": line_end,
            "background": Value::Null,
            "alignment": "start",
        }));
    }
    let has_words = lines
        .iter()
        .any(|l| l.get("words").and_then(Value::as_array).is_some_and(|w| !w.is_empty()));
    has_words.then_some(ParsedLyrics { lines, ttml: None })
}

/// Parses YouTube Music ANDROID_MUSIC `timedLyricsData`, skipping `♪` placeholders and mismatched durations.
pub fn parse_youtube_timed_lyrics(tab: &Value, song_ms: u64) -> Option<ParsedLyrics> {
    let raw = tab
        .pointer("/contents/elementRenderer/newElement/type/componentType/model/timedLyricsModel/lyricsData/timedLyricsData")
        .and_then(Value::as_array)?;
    let mut lines = Vec::new();
    for item in raw {
        let start = item
            .pointer("/cueRange/startTimeMilliseconds")
            .and_then(Value::as_str)?
            .parse::<f64>()
            .ok()?;
        let end = item
            .pointer("/cueRange/endTimeMilliseconds")
            .and_then(Value::as_str)?
            .parse::<f64>()
            .ok()?;
        if song_ms > 0 && start >= song_ms as f64 + 1000.0 {
            return None;
        }
        let text = item.get("lyricLine").and_then(Value::as_str)?.trim();
        if text.is_empty() || text == "♪" {
            continue;
        }
        lines.push(serde_json::json!({
            "timeMs": start,
            "text": text,
            "words": [],
            "sungUntilMs": end.max(start),
            "background": Value::Null,
            "alignment": "start",
        }));
    }
    from_lines(lines)
}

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

    #[test]
    fn parses_lrclib_lyricsfile_word_timings() {
        let yaml = "\
version: '1.0'
metadata:
  title: Song
lines:
- text: I've been callin
  start_ms: 1000
  end_ms: 2500
  words:
  - text: 'I''ve '
    start_ms: 1000
  - text: 'been '
    start_ms: 1400
  - text: 'callin'
    start_ms: 1800
";
        let parsed = parse_lyricsfile(yaml).unwrap();
        let res = to_result("lrclib", parsed);
        assert!(res.word_synced);
        let words = res.lines[0]["words"].as_array().unwrap();
        assert_eq!(words.len(), 3);
        assert_eq!(words[0]["text"], "I've");
        assert_eq!(words[0]["endMs"], 1400.0);
        assert_eq!(words[2]["endMs"], 2500.0);

        let hits = vec![serde_json::json!({
            "trackName": "Song",
            "duration": 180.0,
            "hasWordSync": true,
            "lyricsfile": yaml,
        })];
        assert!(pick_lrclib_words(&hits, "song", 181).is_some());
        assert!(pick_lrclib_words(&hits, "song", 190).is_none());
        assert!(pick_lrclib_words(&hits, "other", 180).is_none());
    }

    #[test]
    fn parses_youtube_timed_lyrics_and_rejects_mismatched_version() {
        let cue = |text: &str, start: &str, end: &str| {
            serde_json::json!({
                "lyricLine": text,
                "cueRange": { "startTimeMilliseconds": start, "endTimeMilliseconds": end }
            })
        };
        let tab = serde_json::json!({
            "contents": { "elementRenderer": { "newElement": { "type": { "componentType": { "model": {
                "timedLyricsModel": { "lyricsData": { "timedLyricsData": [
                    cue("♪", "0", "5000"),
                    cue("One", "5000", "8000"),
                    cue("Two", "8000", "11000"),
                ] } }
            } } } } } }
        });
        let parsed = parse_youtube_timed_lyrics(&tab, 20_000).unwrap();
        let res = to_result("youtube-music", parsed);
        assert!(res.synced);
        assert!(!res.word_synced);
        assert_eq!(res.lines[0]["text"], "");
        assert_eq!(res.lines[1]["text"], "One");
        // Mismatched shorter track length rejects out-of-range timings.
        assert!(parse_youtube_timed_lyrics(&tab, 5_000).is_none());
    }
}
