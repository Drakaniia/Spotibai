//! The Rust port of `src/data/music/homeShelves.ts`.

#![forbid(unsafe_code)]

use serde_json::{Map, Value};

use crate::util::js;

const KNOWN: [&str; 2] = [
    "musicCarouselShelfRenderer",
    "musicTastebuilderShelfRenderer",
];
const ITEM_KINDS: [&str; 2] = ["musicTwoRowItemRenderer", "musicResponsiveListItemRenderer"];

fn is_js_ws(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

fn is_primitive_marker(map: &Map<String, Value>) -> bool {
    map.len() == 1
        && (map.contains_key("$undefined")
            || map.contains_key("$num")
            || map.contains_key("$utf16")
            || map.contains_key("$bigint"))
}

fn as_js_object(v: &Value) -> Option<&Map<String, Value>> {
    match v {
        Value::Object(map) if !is_primitive_marker(map) => Some(map),
        _ => None,
    }
}

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

fn js_to_string(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => if *b { "true" } else { "false" }.into(),
        Value::Number(n) => js::number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(arr) => arr
            .iter()
            .map(|el| {
                if is_nullish(el) {
                    String::new()
                } else {
                    js_to_string(el)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => {
            if js::is_undefined(v) {
                "undefined".into()
            } else if let Some(x) = js::as_number(v) {
                js::number_to_string(x)
            } else if let Some(u) = js::string_units(v) {
                String::from_utf16_lossy(&u)
            } else {
                "[object Object]".into()
            }
        }
    }
}

fn find_items(node: &Value, depth: usize) -> Option<&[Value]> {
    if depth > 8 {
        return None;
    }
    if let Some(arr) = node.as_array() {
        if !arr.is_empty()
            && arr.iter().all(|entry| {
                as_js_object(entry)
                    .is_some_and(|obj| ITEM_KINDS.iter().any(|k| obj.contains_key(*k)))
            })
        {
            return Some(arr);
        }
        for entry in arr {
            if let Some(found) = find_items(entry, depth + 1) {
                return Some(found);
            }
        }
        return None;
    }
    let obj = as_js_object(node)?;
    for value in obj.values() {
        if let Some(found) = find_items(value, depth + 1) {
            return Some(found);
        }
    }
    None
}

fn key_is_title_or_header(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("title") || lower.contains("header")
}

fn find_title(node: &Value, depth: usize, under_title: bool) -> Option<String> {
    if depth > 6 {
        return None;
    }
    let json = as_js_object(node)?;
    if under_title {
        if let Some(runs) = json.get("runs").and_then(Value::as_array)
            && runs
                .first()
                .and_then(as_js_object)
                .and_then(|first| first.get("text"))
                .is_some_and(|t| t.is_string() || js::string_units(t).is_some())
        {
            let mut joined = String::new();
            for r in runs {
                if let Some(obj) = as_js_object(r)
                    && let Some(t) = obj.get("text")
                    && !is_nullish(t)
                {
                    joined.push_str(&js_to_string(t));
                }
            }
            return Some(joined);
        }
        if let Some(content) = json.get("content").and_then(Value::as_str) {
            return Some(content.to_string());
        }
        if let Some(text) = json.get("text").and_then(Value::as_str) {
            return Some(text.to_string());
        }
    }
    for (key, value) in json {
        if let Some(found) =
            find_title(value, depth + 1, under_title || key_is_title_or_header(key))
        {
            let trimmed = js_trim(&found);
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Port of `readableSection` (`src/data/music/homeShelves.ts:52`).
pub fn readable_section(section: Value) -> Result<Option<Value>, String> {
    let Some(obj) = as_js_object(&section) else {
        return Ok(None);
    };
    if let Some(kind) = obj.keys().next()
        && KNOWN.contains(&kind.as_str())
    {
        return Ok(Some(section));
    }
    let Some(items) = find_items(&section, 0) else {
        return Ok(None);
    };
    let items = items.to_vec();
    let title = find_title(&section, 0, false);

    let mut inner = Map::new();
    if let Some(t) = title
        && !t.is_empty()
    {
        let mut run = Map::new();
        run.insert("text".into(), Value::String(t));
        let mut title_obj = Map::new();
        title_obj.insert("runs".into(), Value::Array(vec![Value::Object(run)]));
        let mut basic_header = Map::new();
        basic_header.insert("title".into(), Value::Object(title_obj));
        let mut header = Map::new();
        header.insert(
            "musicCarouselShelfBasicHeaderRenderer".into(),
            Value::Object(basic_header),
        );
        inner.insert("header".into(), Value::Object(header));
    }
    inner.insert("contents".into(), Value::Array(items));

    let mut outer = Map::new();
    outer.insert("musicCarouselShelfRenderer".into(), Value::Object(inner));
    Ok(Some(Value::Object(outer)))
}
