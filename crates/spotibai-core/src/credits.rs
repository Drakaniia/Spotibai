//! The Rust port of `src/lib/artistCredits.ts`.

#![forbid(unsafe_code)]

use std::cmp::Reverse;
use std::collections::HashSet;
use std::sync::OnceLock;

use regex::Regex;
use serde_json::{Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::util::{js, utf16};

fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}'
            | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

fn credit_joiner() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let ws = r"[\t-\r \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
        Regex::new(&format!(
            "{ws}*,{ws}*|{ws}*，{ws}*|{ws}+&{ws}+|{ws}+＆{ws}+|{ws}*•{ws}*|{ws}*·{ws}*|{ws}*・{ws}*|{ws}*、{ws}*"
        ))
        .expect("valid credit joiner regex")
    })
}

fn is_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) => true,
        Value::Object(_) => {
            !js::is_undefined(v)
                && js::as_number(v).is_none_or(|x| x != 0.0 && !x.is_nan())
                && js::string_units(v).is_none_or(|u| !u.is_empty())
        }
    }
}

fn get_name(item: &Value) -> Result<String, String> {
    if item.is_null() || js::is_undefined(item) {
        return Err("TypeError: Cannot read properties of null/undefined (reading 'name')".into());
    }
    let name_val = item
        .as_object()
        .filter(|o| !(o.len() == 1 && o.keys().next().is_some_and(|k| k.starts_with('$'))))
        .and_then(|o| o.get("name"))
        .ok_or_else(|| {
            "TypeError: Cannot read properties of undefined (reading 'trim')".to_string()
        })?;
    name_val
        .as_str()
        .map(str::to_owned)
        .or_else(|| js::string_units(name_val).map(|u| String::from_utf16_lossy(&u)))
        .ok_or_else(|| "TypeError: a.name.trim is not a function".into())
}

fn normalize_str(raw: &str) -> String {
    let stripped: String = raw
        .nfd()
        .filter(|&c| !('\u{0300}'..='\u{036F}').contains(&c))
        .collect();
    let mut out = String::with_capacity(stripped.len());
    let mut need_space = false;
    for c in stripped.to_lowercase().chars() {
        if is_js_ws(c) {
            need_space = !out.is_empty();
        } else {
            if need_space {
                out.push(' ');
                need_space = false;
            }
            out.push(c);
        }
    }
    out
}

fn utf16_to_lower(units: &[u16]) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.len());
    let mut buf = String::new();
    for decoded in char::decode_utf16(units.iter().copied()) {
        match decoded {
            Ok(c) => buf.push(c),
            Err(u) => {
                out.extend(buf.to_lowercase().encode_utf16());
                buf.clear();
                out.push(u.unpaired_surrogate());
            }
        }
    }
    if !buf.is_empty() {
        out.extend(buf.to_lowercase().encode_utf16());
    }
    out
}

fn split_credit_line(artist: &str) -> Vec<Value> {
    credit_joiner()
        .split(js_trim(artist))
        .map(js_trim)
        .filter(|name| !name.is_empty())
        .map(|name| json!({ "name": name, "id": null }))
        .collect()
}

/// Port of `normalizedArtistName` (`src/lib/artistCredits.ts:27`).
pub fn normalized_artist_name(raw: String) -> Result<String, String> {
    Ok(normalize_str(&raw))
}

/// Port of `isExactArtistMatch` (`src/lib/artistCredits.ts:32`).
pub fn is_exact_artist_match(answer: String, wanted: String) -> Result<bool, String> {
    let name = normalize_str(&wanted);
    Ok(!name.is_empty() && normalize_str(&answer) == name)
}

/// Port of `artistCredits` (`src/lib/artistCredits.ts:59`).
pub fn artist_credits(artist: String, artists: Vec<Value>) -> Result<Vec<Value>, String> {
    let mut stated: Vec<(Value, String)> = Vec::new();
    for a in artists {
        let name = get_name(&a)?;
        if !js_trim(&name).is_empty() {
            stated.push((a, name));
        }
    }
    let whole_line = stated.len() == 1
        && !stated[0]
            .0
            .as_object()
            .and_then(|o| o.get("id"))
            .is_some_and(is_truthy)
        && credit_joiner().is_match(&stated[0].1);
    if !stated.is_empty() && !whole_line {
        Ok(stated.into_iter().map(|(v, _)| v).collect())
    } else {
        let line = stated.first().map_or(artist.as_str(), |(_, n)| n.as_str());
        Ok(split_credit_line(line))
    }
}

/// Port of `creditSegments` (`src/lib/artistCredits.ts:72`).
pub fn credit_segments(text: String, credits: Vec<Value>) -> Result<Vec<Value>, String> {
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let mut seen = HashSet::new();
    let mut names: Vec<(Value, usize, Vec<u16>)> = Vec::new();
    for c in credits {
        let name = get_name(&c)?;
        if js_trim(&name).is_empty() {
            continue;
        }
        if seen.insert(normalize_str(&name)) {
            let units = utf16::units(&name);
            names.push((c, units.len(), utf16_to_lower(&units)));
        }
    }
    names.sort_by_key(|(_, len, _)| Reverse(*len));
    if names.is_empty() {
        return Ok(vec![json!({ "text": text, "credit": null })]);
    }

    let text_units = utf16::units(&text);
    let mut out = Vec::new();
    let mut plain = Vec::new();
    let mut i = 0;
    while i < text_units.len() {
        let hit = names.iter().find(|(_, len, lower)| {
            utf16_to_lower(utf16::slice_units(&text_units, i, i + len)) == *lower
        });
        let Some((credit, len, _)) = hit else {
            plain.push(text_units[i]);
            i += 1;
            continue;
        };
        if !plain.is_empty() {
            out.push(json!({ "text": js::utf16_string(&plain), "credit": null }));
            plain.clear();
        }
        let matched = js::utf16_string(utf16::slice_units(&text_units, i, i + len));
        out.push(json!({ "text": matched, "credit": credit }));
        i += len;
    }
    if !plain.is_empty() {
        out.push(json!({ "text": js::utf16_string(&plain), "credit": null }));
    }
    Ok(out)
}
