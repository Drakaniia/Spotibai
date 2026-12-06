//! The Rust port of `src/lyrics/model.ts`.

#![forbid(unsafe_code)]

use crate::util::{js, utf16};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

const MIN_GAP_MS: f64 = 4000.0;
const MOSTLY_RIGHT: f64 = 0.85;
static LETTER_OR_NUM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{N}]").expect("valid regex"));

fn is_js_ws(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

fn is_unspaced(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9FFF}' | '\u{3040}'..='\u{30FF}' | '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}' | '\u{0E00}'..='\u{0E7F}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

fn is_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(v) if js::is_undefined(v) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(v) => js::as_number(v)
            .map(|n| n != 0.0 && !n.is_nan())
            .or_else(|| js::string_units(v).map(|u| !u.is_empty()))
            .unwrap_or(true),
    }
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_positive() || b.is_sign_positive() {
            0.0
        } else {
            -0.0
        }
    } else if a > b {
        a
    } else {
        b
    }
}

fn to_num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => {
            let t = js_trim(s);
            if t.is_empty() {
                0.0
            } else {
                t.parse().unwrap_or(f64::NAN)
            }
        }
        Some(v) if !js::is_undefined(v) => js::as_number(v).unwrap_or(f64::NAN),
        _ => f64::NAN,
    }
}

fn prop<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if is_nullish(v) {
        return Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        ));
    }
    Ok(v.as_object()
        .and_then(|o| o.get(key))
        .filter(|x| !js::is_undefined(x)))
}

fn prop_len(v: &Value, key: &str) -> Result<f64, String> {
    let target = prop(v, key)?.ok_or_else(|| {
        "TypeError: Cannot read properties of undefined (reading 'length')".to_string()
    })?;
    if is_nullish(target) {
        return Err("TypeError: Cannot read properties of null (reading 'length')".into());
    }
    Ok(match target {
        Value::String(s) => s.encode_utf16().count() as f64,
        Value::Array(a) => a.len() as f64,
        Value::Object(o) => js::string_units(target)
            .map(|u| u.len() as f64)
            .unwrap_or_else(|| to_num(o.get("length"))),
        _ => f64::NAN,
    })
}

fn make_line(time_ms: f64, text: String, extra: Option<Value>) -> Value {
    let mut map = Map::new();
    map.insert("timeMs".into(), js::number(time_ms));
    map.insert("text".into(), Value::String(text));
    map.insert("words".into(), Value::Array(Vec::new()));
    map.insert("sungUntilMs".into(), Value::Null);
    map.insert("background".into(), Value::Null);
    map.insert("alignment".into(), Value::String("start".into()));
    if let Some(val) = extra.filter(|v| !is_nullish(v)) {
        match val {
            Value::Object(o) => o.into_iter().for_each(|(k, v)| {
                map.insert(k, v);
            }),
            Value::Array(a) => a.into_iter().enumerate().for_each(|(i, v)| {
                map.insert(i.to_string(), v);
            }),
            Value::String(s) => utf16::units(&s).into_iter().enumerate().for_each(|(i, u)| {
                map.insert(i.to_string(), js::utf16_string(&[u]));
            }),
            _ => {}
        }
    }
    Value::Object(map)
}

/// Port of `line` (`src/lyrics/model.ts:38`).
pub fn line(time_ms: f64, text: String, extra: Option<Value>) -> Result<Value, String> {
    Ok(make_line(time_ms, text, extra))
}

/// Port of `isGap` (`src/lyrics/model.ts:42`).
pub fn is_gap(l: Value) -> Result<Value, String> {
    Ok(Value::Bool(prop_len(&l, "text")? == 0.0))
}

/// Port of `isWordSynced` (`src/lyrics/model.ts:43`).
pub fn is_word_synced(l: Value) -> Result<Value, String> {
    Ok(Value::Bool(prop_len(&l, "words")? > 0.0))
}

/// Port of `hasKnownEnd` (`src/lyrics/model.ts:45`).
pub fn has_known_end(l: Value) -> Result<Value, String> {
    Ok(Value::Bool(
        prop_len(&l, "words")? > 0.0
            || l.as_object().and_then(|o| o.get("sungUntilMs")) != Some(&Value::Null),
    ))
}

fn end_ms_ref(l: &Value) -> Result<f64, String> {
    let words = prop(l, "words")?
        .and_then(Value::as_array)
        .ok_or_else(|| "TypeError: Cannot read properties of null (reading 'at')".to_string())?;
    let last_end = words
        .last()
        .filter(|w| !is_nullish(w))
        .and_then(|w| w.as_object()?.get("endMs"))
        .filter(|v| !is_nullish(v));
    let lead = to_num(
        last_end
            .or_else(|| l.as_object()?.get("sungUntilMs").filter(|v| !is_nullish(v)))
            .or_else(|| l.as_object()?.get("timeMs")),
    );
    let bg = l.as_object().and_then(|o| o.get("background"));
    let rhs = match bg.filter(|b| is_truthy(Some(b))) {
        Some(b) => end_ms_ref(b)?,
        None => lead,
    };
    Ok(js_max(lead, rhs))
}

/// Port of `endMs` (`src/lyrics/model.ts:48`).
pub fn end_ms(l: Value) -> Result<f64, String> {
    end_ms_ref(&l)
}

/// Port of `normalizedSyllables` (`src/lyrics/model.ts:54`).
pub fn normalized_syllables(parts: Vec<Value>, length: f64) -> Result<Vec<Value>, String> {
    let mut usable = Vec::new();
    for p in &parts {
        if is_nullish(p) {
            return Err("TypeError: Cannot read properties of null (reading 'endChar')".into());
        }
        let sc_raw = p.as_object().and_then(|o| o.get("startChar"));
        let (sc, ec) = (
            to_num(sc_raw),
            to_num(p.as_object().and_then(|o| o.get("endChar"))),
        );
        if ec > sc && sc < length {
            usable.push((
                to_num(p.as_object().and_then(|o| o.get("startMs"))),
                to_num(p.as_object().and_then(|o| o.get("endMs"))),
                sc,
                sc_raw.is_none_or(is_nullish),
            ));
        }
    }
    js::sort(&mut usable, |a, b| a.2 - b.2);
    if usable.len() < 2 {
        return Ok(Vec::new());
    }
    Ok(usable
        .iter()
        .enumerate()
        .map(|(i, &(sm, em, sc, _))| {
            let end_char = match usable.get(i + 1) {
                Some(&(_, _, next_sc, false)) => next_sc,
                _ => length,
            };
            json!({ "startMs": js::number(sm), "endMs": js::number(js_max(sm, em)), "startChar": js::number(if i == 0 { 0.0 } else { sc }), "endChar": js::number(end_char) })
        })
        .collect())
}

/// Port of `wordsFromRuns` (`src/lyrics/model.ts:83`).
pub fn words_from_runs(
    runs: Vec<Value>,
    spacing_is_explicit: Option<bool>,
) -> Result<Vec<Value>, String> {
    let mut glue = spacing_is_explicit.unwrap_or(false);
    if !glue {
        for r in &runs {
            if is_nullish(r) {
                return Err("TypeError: Cannot read properties of null (reading 'raw')".into());
            }
            if r.as_object()
                .and_then(|o| o.get("raw"))
                .and_then(Value::as_str)
                .is_some_and(|s| s.chars().any(is_js_ws))
            {
                glue = true;
                break;
            }
        }
    }
    let (mut words, mut current, mut parts) = (Vec::new(), String::new(), Vec::new());
    let (mut cur_u16, mut start, mut end) = (0usize, 0.0_f64, 0.0_f64);
    let mut flush = |cur: &mut String,
                     len: &mut usize,
                     pts: &mut Vec<Value>,
                     s: f64,
                     e: f64|
     -> Result<(), String> {
        if !cur.is_empty() {
            let syls = normalized_syllables(std::mem::take(pts), *len as f64)?;
            words.push(json!({ "startMs": js::number(s), "endMs": js::number(js_max(s, e)), "text": std::mem::take(cur), "syllables": syls }));
        } else {
            pts.clear();
        }
        *len = 0;
        Ok(())
    };
    for run in &runs {
        if is_nullish(run) {
            return Err("TypeError: Cannot read properties of null (reading 'raw')".into());
        }
        let raw = run
            .as_object()
            .and_then(|o| o.get("raw"))
            .and_then(Value::as_str)
            .ok_or_else(|| "TypeError: run.raw.trim is not a function".to_string())?;
        let content = js_trim(raw);
        if content.is_empty() {
            flush(&mut current, &mut cur_u16, &mut parts, start, end)?;
            continue;
        }
        let joins = glue
            && !current.is_empty()
            && !raw.chars().next().is_some_and(is_js_ws)
            && !current.chars().next_back().is_some_and(is_unspaced)
            && !content.chars().next().is_some_and(is_unspaced);
        if !joins {
            flush(&mut current, &mut cur_u16, &mut parts, start, end)?;
        }
        let run_start = to_num(run.as_object().and_then(|o| o.get("startMs")));
        let run_end = js_max(
            run_start,
            to_num(run.as_object().and_then(|o| o.get("endMs"))),
        );
        if current.is_empty() {
            start = run_start;
            end = run_start;
        }
        let from = cur_u16;
        current.push_str(content);
        cur_u16 += content.encode_utf16().count();
        parts.push(json!({ "startMs": js::number(run_start), "endMs": js::number(run_end), "startChar": js::number(from as f64), "endChar": js::number(cur_u16 as f64) }));
        end = js_max(end, run_end);
        if !glue || raw.chars().next_back().is_some_and(is_js_ws) {
            flush(&mut current, &mut cur_u16, &mut parts, start, end)?;
        }
    }
    flush(&mut current, &mut cur_u16, &mut parts, start, end)?;
    Ok(words)
}

/// Port of `withInstrumentalGaps` (`src/lyrics/model.ts:125`).
pub fn with_instrumental_gaps(lines: Value) -> Result<Value, String> {
    if is_nullish(&lines) {
        return Err("TypeError: Cannot read properties of null (reading 'length')".into());
    }
    let arr = match &lines {
        Value::Array(a) if a.is_empty() => return Ok(lines),
        Value::Array(a) => a,
        Value::String(s) if s.is_empty() => return Ok(lines),
        Value::String(_) => return Err("TypeError: lines.forEach is not a function".into()),
        Value::Object(o) if is_truthy(o.get("length")) => {
            return Err("TypeError: lines.forEach is not a function".into());
        }
        _ => return Ok(lines),
    };
    let mut out = Vec::with_capacity(arr.len() + 1);
    if to_num(prop(&arr[0], "timeMs")?) >= MIN_GAP_MS {
        out.push(make_line(0.0, String::new(), None));
    }
    for (i, l) in arr.iter().enumerate() {
        out.push(l.clone());
        let Some(next) = arr.get(i + 1) else { continue };
        if has_known_end(l.clone())? != Value::Bool(true) {
            continue;
        }
        let (end, next_t, cur_t) = (
            end_ms_ref(l)?,
            to_num(prop(next, "timeMs")?),
            to_num(prop(l, "timeMs")?),
        );
        if next_t - end >= MIN_GAP_MS && end > cur_t {
            out.push(make_line(end, String::new(), None));
        }
    }
    Ok(Value::Array(out))
}

fn bracket_start_byte(text: &str) -> Option<usize> {
    if !text.ends_with(')') {
        return None;
    }
    let mut depth = 0i32;
    for (idx, b) in text.bytes().enumerate().rev() {
        if b == b')' {
            depth += 1;
        } else if b == b'(' {
            depth -= 1;
            if depth == 0 {
                return (idx > 0).then_some(idx);
            }
        }
    }
    None
}

fn word_starting_at(words: &[Value], offset: usize) -> Result<Option<usize>, String> {
    let mut at = 0usize;
    for (i, w) in words.iter().enumerate() {
        if at == offset {
            return Ok(Some(i));
        }
        if at > offset {
            return Ok(None);
        }
        let len = prop_len(w, "text")?;
        if !len.is_finite() || len < 0.0 {
            return Ok(None);
        }
        at = at.saturating_add(len as usize + 1);
    }
    Ok(None)
}

/// Port of `withBackgroundVocals` (`src/lyrics/model.ts:165`).
pub fn with_background_vocals(lines: Vec<Value>) -> Result<Vec<Value>, String> {
    let mut out = Vec::with_capacity(lines.len());
    for l in lines {
        if is_truthy(prop(&l, "background")?) || prop_len(&l, "text")? == 0.0 {
            out.push(l);
            continue;
        }
        let Some(text) = l
            .as_object()
            .and_then(|o| o.get("text"))
            .and_then(Value::as_str)
        else {
            out.push(l);
            continue;
        };
        let Some(open) = bracket_start_byte(text) else {
            out.push(l);
            continue;
        };
        let (lead, backing) = (
            text[..open].trim_end_matches(is_js_ws).to_string(),
            js_trim(&text[open..]).to_string(),
        );
        if lead.is_empty() || !LETTER_OR_NUM.is_match(&backing) {
            out.push(l);
            continue;
        }
        let words = prop(&l, "words")?
            .and_then(Value::as_array)
            .ok_or_else(|| {
                "TypeError: Cannot read properties of null (reading 'length')".to_string()
            })?;
        if words.is_empty() {
            let time_ms = to_num(l.as_object().and_then(|o| o.get("timeMs")));
            let su = l
                .as_object()
                .and_then(|o| o.get("sungUntilMs"))
                .cloned()
                .unwrap_or_else(js::undefined);
            let bg = make_line(time_ms, backing, Some(json!({ "sungUntilMs": su })));
            let mut next = l.as_object().cloned().unwrap_or_default();
            next.insert("text".into(), Value::String(lead));
            next.insert("background".into(), bg);
            out.push(Value::Object(next));
            continue;
        }
        let Some(split) =
            word_starting_at(words, utf16::utf16_offset(text, open))?.filter(|&s| s > 0)
        else {
            out.push(l);
            continue;
        };
        let backing_words = words[split..].to_vec();
        let bg_start = to_num(prop(&backing_words[0], "startMs")?);
        let bg = make_line(bg_start, backing, Some(json!({ "words": backing_words })));
        let mut next = l.as_object().cloned().unwrap_or_default();
        next.insert("text".into(), Value::String(lead));
        next.insert("words".into(), Value::Array(words[..split].to_vec()));
        next.insert("background".into(), bg);
        out.push(Value::Object(next));
    }
    Ok(out)
}

/// Port of `lineAlignments` (`src/lyrics/model.ts:191`).
pub fn line_alignments(singers: Vec<Option<String>>, types: Value) -> Result<Vec<String>, String> {
    let (mut left, mut last_voice, mut rightward, mut placed) =
        (true, None::<String>, 0usize, 0usize);
    let mut sides = Vec::with_capacity(singers.len());
    for singer_opt in singers {
        let Some(singer) = singer_opt.filter(|s| !s.is_empty()) else {
            sides.push("start");
            continue;
        };
        if is_nullish(&types) {
            return Err(format!(
                "TypeError: Cannot read properties of null (reading '{singer}')"
            ));
        }
        let kind = types
            .as_object()
            .and_then(|o| o.get(&singer))
            .filter(|v| !is_nullish(v))
            .and_then(Value::as_str)
            .unwrap_or(match singer.as_str() {
                "v1000" => "group",
                "v2000" => "other",
                _ => "person",
            });
        placed += 1;
        if kind == "group" {
            sides.push("start");
            continue;
        }
        match &last_voice {
            None => left = kind != "other",
            Some(prev) if prev != &singer => left = !left,
            _ => {}
        }
        last_voice = Some(singer);
        if !left {
            rightward += 1;
        }
        sides.push(if left { "start" } else { "end" });
    }
    let flip = placed > 0 && (rightward as f64) / (placed as f64) >= MOSTLY_RIGHT;
    Ok(sides
        .into_iter()
        .map(|s| {
            if flip {
                if s == "start" { "end" } else { "start" }
            } else {
                s
            }
            .into()
        })
        .collect())
}

/// Port of `isSectionHeader` (`src/lyrics/model.ts:212`).
pub fn is_section_header(text: String) -> Result<bool, String> {
    let t = js_trim(&text);
    Ok(t.starts_with('[') && t.ends_with(']') && (3..=60).contains(&t.encode_utf16().count()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert!(is_section_header(" [Chorus] ".into()).unwrap());
        assert!(!is_section_header("[]".into()).unwrap());
        assert_eq!(
            line_alignments(vec![Some("v1".into()), Some("v2".into())], json!({})).unwrap(),
            vec!["start", "end"]
        );
        let l = line(5000.0, "hi (yeah)".into(), None).unwrap();
        let bg = with_background_vocals(vec![l]).unwrap();
        assert_eq!(bg[0]["text"], "hi");
        assert_eq!(bg[0]["background"]["text"], "(yeah)");
    }
}
