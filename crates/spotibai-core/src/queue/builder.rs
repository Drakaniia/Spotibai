//! The Rust port of `src/playback/queue/builder.ts`.

#![forbid(unsafe_code)]

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::util::js;

pub const PER_ARTIST_LIMIT: usize = 2;
pub const SEED_ARTIST_LIMIT: usize = 4;

static NOISE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?iu)\((?:official|lyric|lyrics|lyrical|audio|video|visuali[sz]er|full song|hd|4k)[^)]*\)",
        r"|\(from[^)]*\)|\[[^\]]*\]",
        r"|(?-u:\b)(?:official (?:video|audio|music video)|lyrical video|full video|4k video)(?-u:\b)",
    ))
    .expect("valid NOISE regex")
});
static TOPIC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?iu)[\s\u{FEFF}]*-[\s\u{FEFF}]*topic(?-u:\b)").expect("valid TOPIC regex")
});
static PUNCTUATION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]+").expect("valid PUNCTUATION regex"));
static CREDIT_SEPARATORS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r",|&|·|•|;| feat| ft\.| ft | x | with ").expect("valid CREDIT_SEPARATORS regex")
});

fn js_truthy(v: &Value) -> bool {
    if v.is_null() || js::is_undefined(v) {
        return false;
    }
    if let Some(b) = v.as_bool() {
        return b;
    }
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    if let Some(u) = js::string_units(v) {
        return !u.is_empty();
    }
    true
}

fn js_prop(v: &Value, key: &str) -> Result<Value, String> {
    if v.is_null() || js::is_undefined(v) {
        return Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        ));
    }
    if js::as_number(v).is_some() || js::string_units(v).is_some() {
        return Ok(js::undefined());
    }
    Ok(v.as_object()
        .and_then(|m| m.get(key))
        .cloned()
        .unwrap_or_else(js::undefined))
}

fn js_strict_eq(a: &Value, b: &Value) -> bool {
    (js::is_undefined(a) && js::is_undefined(b))
        || (a.is_null() && b.is_null())
        || matches!((a.as_bool(), b.as_bool()), (Some(x), Some(y)) if x == y)
        || matches!((js::as_number(a), js::as_number(b)), (Some(x), Some(y)) if x == y)
        || matches!((js::string_units(a), js::string_units(b)), (Some(x), Some(y)) if x == y)
}

fn to_join_str(v: &Value) -> String {
    if v.is_null() || js::is_undefined(v) {
        String::new()
    } else if let Some(b) = v.as_bool() {
        b.to_string()
    } else if let Some(n) = js::as_number(v) {
        js::number_to_string(n)
    } else if let Some(s) = v.as_str() {
        s.to_string()
    } else if let Some(arr) = v.as_array() {
        arr.iter().map(to_join_str).collect::<Vec<_>>().join(",")
    } else {
        "[object Object]".to_string()
    }
}

fn artist_line_str(track: &Value) -> Result<String, String> {
    let artists = js_prop(track, "artists")?;
    let Value::Array(arr) = artists else {
        return Err("TypeError: Cannot read properties of undefined (reading 'map')".into());
    };
    arr.iter()
        .map(|a| js_prop(a, "name").map(|n| to_join_str(&n)))
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join(", "))
}

fn clean_words(s: &str) -> String {
    PUNCTUATION.replace_all(s, " ").trim().to_string()
}

fn artist_set_vec(raw: &str) -> Vec<String> {
    let lower = raw.to_lowercase();
    let no_topic = TOPIC.replace_all(&lower, " ");
    let mut seen = HashSet::new();
    CREDIT_SEPARATORS
        .split(&no_topic)
        .map(clean_words)
        .filter(|s| !s.is_empty() && seen.insert(s.clone()))
        .collect()
}

fn is_same_recording_ref(a: &Value, b: &Value) -> Result<bool, String> {
    if js_strict_eq(&js_prop(a, "videoId")?, &js_prop(b, "videoId")?) {
        return Ok(true);
    }
    let a_title = js_prop(a, "title")?;
    let Some(a_s) = a_title.as_str() else {
        return Err("TypeError: raw.toLowerCase is not a function".into());
    };
    let title = normalised_title(a_s.to_string())?;
    if title.is_empty() {
        return Ok(false);
    }
    let b_title = js_prop(b, "title")?;
    let Some(b_s) = b_title.as_str() else {
        return Err("TypeError: raw.toLowerCase is not a function".into());
    };
    if title != normalised_title(b_s.to_string())? {
        return Ok(false);
    }
    let left = artist_set_vec(&artist_line_str(a)?);
    let right: HashSet<String> = artist_set_vec(&artist_line_str(b)?).into_iter().collect();
    Ok(left.is_empty() || right.is_empty() || left.iter().any(|name| right.contains(name)))
}

/// Port of `artistLine` (`src/playback/queue/builder.ts:37`).
pub fn artist_line(track: Value) -> Result<Value, String> {
    Ok(Value::String(artist_line_str(&track)?))
}

/// Port of `normalisedTitle` (`src/playback/queue/builder.ts:40`).
pub fn normalised_title(raw: String) -> Result<String, String> {
    let lower = raw.to_lowercase();
    let head = lower.split(" | ").next().unwrap_or("");
    Ok(clean_words(&NOISE.replace_all(head, " ")))
}

/// Port of `artistSet` (`src/playback/queue/builder.ts:45`).
pub fn artist_set(raw: String) -> Result<Value, String> {
    Ok(serde_json::json!({ "$set": artist_set_vec(&raw) }))
}

/// Port of `isSameRecording` (`src/playback/queue/builder.ts:57`).
pub fn is_same_recording(a: Value, b: Value) -> Result<bool, String> {
    is_same_recording_ref(&a, &b)
}

/// Port of `extendStation` (`src/playback/queue/builder.ts:68`).
pub fn extend_station(
    existing: Vec<Value>,
    candidates: Vec<Value>,
    limit: f64,
) -> Result<Vec<Value>, String> {
    let mut taken = existing;
    let mut per_artist: HashMap<String, usize> = HashMap::new();
    let seed_artists: HashSet<String> = match taken.last() {
        Some(last) if js_truthy(last) => artist_set_vec(&artist_line_str(last)?)
            .into_iter()
            .collect(),
        _ => HashSet::new(),
    };
    let mut songs = Vec::new();
    for c in &candidates {
        if !js_truthy(&js_prop(c, "isVideo")?) {
            songs.push(c);
        }
    }
    let ordered: Vec<Value> = (if songs.is_empty() {
        candidates.iter().collect()
    } else {
        songs
    })
    .into_iter()
    .map(|c| js_prop(c, "track"))
    .collect::<Result<_, _>>()?;

    let mut out = Vec::new();
    for candidate in ordered {
        if (out.len() as f64) >= limit {
            break;
        }
        if taken.iter().try_fold(false, |dup, t| {
            if dup {
                Ok(true)
            } else {
                is_same_recording_ref(t, &candidate)
            }
        })? {
            continue;
        }
        let mut artists = artist_set_vec(&artist_line_str(&candidate)?);
        artists.sort_by(|x, y| x.encode_utf16().cmp(y.encode_utf16()));
        if let Some(key) = artists.first() {
            let cap = if artists.iter().any(|a| seed_artists.contains(a)) {
                SEED_ARTIST_LIMIT
            } else {
                PER_ARTIST_LIMIT
            };
            let played = *per_artist.get(key).unwrap_or(&0);
            if played >= cap {
                continue;
            }
            per_artist.insert(key.clone(), played + 1);
        }
        taken.push(candidate.clone());
        out.push(candidate);
    }
    Ok(out)
}

/// Typed wrapper over `extend_station` for Rust callers (`PlaybackController`).
pub fn extend_station_tracks(
    existing: &[crate::catalog::types::Track],
    candidates: Vec<crate::catalog::types::Track>,
    limit: usize,
) -> Vec<crate::catalog::types::Track> {
    let existing_val: Vec<Value> = existing
        .iter()
        .filter_map(|t| serde_json::to_value(t).ok())
        .collect();
    let cand_val: Vec<Value> = candidates
        .into_iter()
        .filter_map(|t| serde_json::to_value(t).ok())
        .map(|track| serde_json::json!({ "track": track, "isVideo": false }))
        .collect();
    extend_station(existing_val, cand_val, limit as f64)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|v| serde_json::from_value(v).ok())
        .collect()
}
