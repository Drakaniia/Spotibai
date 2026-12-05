// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/podcasts/PodcastParser.kt (JSON walking helpers). Modified for Spotibai, 2026-12-05.
//
// Small, allocation-light helpers for reading InnerTube JSON by key path,
// shared by the discovery parsers (podcasts, releases, explore feed).

use serde_json::Value;

/// Every object stored under `name` anywhere below `root`, in document order.
pub fn collect<'a>(root: &'a Value, name: &str) -> Vec<&'a Value> {
    let mut out = Vec::new();
    walk(root, name, &mut out);
    out
}

fn walk<'a>(node: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match node {
        Value::Object(map) => {
            if let Some(found @ Value::Object(_)) = map.get(name) {
                out.push(found);
            }
            for v in map.values() {
                walk(v, name, out);
            }
        }
        Value::Array(items) => {
            for v in items {
                walk(v, name, out);
            }
        }
        _ => {}
    }
}

/// The first object stored under `name` anywhere below `root`.
pub fn find<'a>(root: &'a Value, name: &str) -> Option<&'a Value> {
    match root {
        Value::Object(map) => {
            if let Some(found @ Value::Object(_)) = map.get(name) {
                return Some(found);
            }
            map.values().find_map(|v| find(v, name))
        }
        Value::Array(items) => items.iter().find_map(|v| find(v, name)),
        _ => None,
    }
}

/// The child object at `key`.
pub fn o<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    v.and_then(|v| v.get(key)).filter(|v| v.is_object())
}

/// The child array at `key`.
pub fn a<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a Vec<Value>> {
    v.and_then(|v| v.get(key)).and_then(Value::as_array)
}

/// The string at `key`.
pub fn s<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a str> {
    v.and_then(|v| v.get(key)).and_then(Value::as_str)
}

/// The text of a `{ runs: [...] }` object, joined.
pub fn runs(v: Option<&Value>) -> String {
    a(v, "runs")
        .map(|runs| {
            runs.iter()
                .filter_map(|r| r.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

/// The largest thumbnail url of a `thumbnails` array (YouTube lists them smallest first).
pub fn best(thumbs: Option<&Vec<Value>>) -> Option<String> {
    thumbs
        .and_then(|t| t.last())
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// `thumbnail.musicThumbnailRenderer.thumbnail.thumbnails` best url, under `key`.
pub fn music_thumb(v: Option<&Value>, key: &str) -> Option<String> {
    best(a(o(o(o(v, key), "musicThumbnailRenderer"), "thumbnail"), "thumbnails"))
}

/// A browse continuation token anywhere below `root`.
pub fn continuation(root: &Value) -> Option<String> {
    s(find(root, "nextContinuationData"), "continuation")
        .or_else(|| {
            s(
                o(o(find(root, "continuationItemRenderer"), "continuationEndpoint"), "continuationCommand"),
                "token",
            )
        })
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn collects_and_reads_runs() {
        let v = json!({ "a": [{ "x": { "title": { "runs": [{ "text": "He" }, { "text": "llo" }] } } }, { "x": { "n": 1 } }] });
        let found = collect(&v, "x");
        assert_eq!(found.len(), 2);
        assert_eq!(runs(o(Some(found[0]), "title")), "Hello");
        assert_eq!(continuation(&json!({ "c": { "nextContinuationData": { "continuation": "T" } } })).as_deref(), Some("T"));
    }
}
