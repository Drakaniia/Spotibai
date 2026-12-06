//! The Rust port of `src/data/music/mappers.ts`.

#![forbid(unsafe_code)]

use std::collections::HashSet;

use serde_json::{Map, Value, json};
use url::Url;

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

fn is_primitive_marker(map: &Map<String, Value>) -> bool {
    map.len() == 1
        && (map.contains_key("$undefined")
            || map.contains_key("$num")
            || map.contains_key("$utf16")
            || map.contains_key("$bigint"))
}

fn is_nullish(v: &Value) -> bool {
    v.is_null() || js::is_undefined(v)
}

fn as_js_object(v: &Value) -> Option<&Map<String, Value>> {
    match v {
        Value::Object(map) if !is_primitive_marker(map) => Some(map),
        _ => None,
    }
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

fn prop<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Value>, String> {
    if is_nullish(v) {
        return Err(format!(
            "TypeError: Cannot read properties of null/undefined (reading '{key}')"
        ));
    }
    Ok(as_js_object(v)
        .and_then(|m| m.get(key))
        .filter(|val| !js::is_undefined(val)))
}

fn opt_prop<'a>(v: Option<&'a Value>, key: &str) -> Option<&'a Value> {
    as_js_object(v?)
        .and_then(|m| m.get(key))
        .filter(|val| !js::is_undefined(val))
}

fn non_nullish(v: Option<&Value>) -> Option<&Value> {
    v.filter(|val| !is_nullish(val))
}

fn js_to_number(v: Option<&Value>) -> f64 {
    let Some(v) = v else { return f64::NAN };
    match v {
        Value::Null => 0.0,
        Value::Bool(b) => {
            if *b {
                1.0
            } else {
                0.0
            }
        }
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => match js_trim(s) {
            "" => 0.0,
            t => t.parse::<f64>().unwrap_or(f64::NAN),
        },
        Value::Array(arr) => match arr.as_slice() {
            [] => 0.0,
            [el] if is_nullish(el) => 0.0,
            [el] => js_to_number(Some(el)),
            _ => f64::NAN,
        },
        Value::Object(_) => js::as_number(v).unwrap_or(f64::NAN),
    }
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

fn clean_str(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut ws_start: Option<usize> = None;
    for c in value.chars() {
        if c == '\u{FFFC}' {
            if let Some(start) = ws_start.take() {
                out.truncate(start);
            }
        } else if is_js_ws(c) {
            ws_start.get_or_insert(out.len());
            out.push(c);
        } else {
            ws_start = None;
            out.push(c);
        }
    }
    js_trim(&out).to_string()
}

fn clean_val(v: &Value) -> Result<String, String> {
    if let Some(s) = v.as_str() {
        Ok(clean_str(s))
    } else if let Some(units) = js::string_units(v) {
        Ok(clean_str(&String::from_utf16_lossy(&units)))
    } else {
        Err("TypeError: value.replace is not a function".into())
    }
}

fn text_of(value: Option<&Value>) -> Result<String, String> {
    let Some(v) = non_nullish(value) else {
        return Ok(String::new());
    };
    if let Some(s) = v.as_str() {
        return Ok(clean_str(s));
    }
    if let Some(units) = js::string_units(v) {
        return Ok(clean_str(&String::from_utf16_lossy(&units)));
    }
    match non_nullish(opt_prop(Some(v), "text")) {
        Some(t) => clean_val(t),
        None => Ok(String::new()),
    }
}

fn largest(thumbs: Option<&Value>) -> Result<Value, String> {
    let Some(t) = non_nullish(thumbs) else {
        return Ok(Value::Null);
    };
    let arr = match t {
        Value::Array(a) => a,
        Value::String(_) => return Ok(Value::Null),
        Value::Object(m) if !is_primitive_marker(m) => {
            if m.get("length").is_none_or(|l| !is_truthy(l)) {
                return Ok(Value::Null);
            }
            return Err("TypeError: thumbs is not iterable".into());
        }
        _ => return Ok(Value::Null),
    };
    if arr.is_empty() {
        return Ok(Value::Null);
    }
    let mut sorted: Vec<&Value> = arr.iter().collect();
    let mut err: Option<String> = None;
    let width = |v: &Value, err: &mut Option<String>| match prop(v, "width") {
        Ok(w) => non_nullish(w).map_or(0.0, |w| js_to_number(Some(w))),
        Err(e) => {
            err.get_or_insert(e);
            0.0
        }
    };
    js::sort(&mut sorted, |a, b| {
        if err.is_some() {
            return 0.0;
        }
        let bw = width(b, &mut err);
        let aw = width(a, &mut err);
        bw - aw
    });
    if let Some(e) = err {
        return Err(e);
    }
    Ok(non_nullish(opt_prop(sorted.first().copied(), "url"))
        .cloned()
        .unwrap_or(Value::Null))
}

fn thumbnail_of(node: &Value) -> Result<Value, String> {
    let Some(t) = prop(node, "thumbnail")?.filter(|v| is_truthy(v)) else {
        return Ok(Value::Null);
    };
    largest(if t.is_array() {
        Some(t)
    } else {
        opt_prop(Some(t), "contents")
    })
}

fn is_wide(node: &Value) -> Result<bool, String> {
    let t = prop(node, "thumbnail")?;
    let list = match t {
        Some(v) if v.is_array() => Some(v),
        other => opt_prop(other, "contents"),
    };
    let first = match list {
        Some(Value::Array(arr)) => arr.first(),
        Some(Value::Object(m)) if !is_primitive_marker(m) => m.get("0"),
        _ => None,
    };
    let Some(first) = first.filter(|v| is_truthy(v)) else {
        return Ok(false);
    };
    Ok(js_to_number(prop(first, "width")?) > js_to_number(prop(first, "height")?) * 1.2)
}

fn explicit_of(badges: Option<&Value>) -> bool {
    badges.and_then(Value::as_array).is_some_and(|arr| {
        arr.iter().any(|b| {
            non_nullish(opt_prop(Some(b), "label"))
                .map(js_to_string)
                .is_some_and(|s| s.to_ascii_lowercase().contains("explicit"))
                || non_nullish(opt_prop(Some(b), "icon_type"))
                    .map(js_to_string)
                    .is_some_and(|s| s.contains("EXPLICIT"))
        })
    })
}

fn link_of(endpoint: Option<&Value>) -> Option<Value> {
    let payload = opt_prop(endpoint, "payload")?;
    let browse_id = opt_prop(Some(payload), "browseId").filter(|v| is_truthy(v))?;
    let params = non_nullish(opt_prop(Some(payload), "params"))
        .cloned()
        .unwrap_or(Value::Null);
    Some(json!({ "browseId": browse_id, "params": params }))
}

fn artists_of(list: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(list) = non_nullish(list) else {
        return Ok(Vec::new());
    };
    let arr = list
        .as_array()
        .ok_or_else(|| "TypeError: (list ?? []).filter is not a function".to_string())?;
    let mut out = Vec::new();
    for a in arr {
        if let Some(name) = prop(a, "name")?.filter(|v| is_truthy(v)) {
            let id = non_nullish(prop(a, "channel_id")?)
                .cloned()
                .unwrap_or(Value::Null);
            out.push(json!({ "name": name, "id": id }));
        }
    }
    Ok(out)
}

fn starts_with_val(v: Option<&Value>, prefix: &str) -> Result<bool, String> {
    let Some(v) = non_nullish(v) else {
        return Ok(false);
    };
    if let Some(s) = v.as_str() {
        Ok(s.starts_with(prefix))
    } else if let Some(units) = js::string_units(v) {
        Ok(units.starts_with(&utf16::units(prefix)))
    } else {
        Err("TypeError: id.startsWith is not a function".into())
    }
}

fn kind_of(item_type: Option<&Value>, id: Option<&Value>) -> Result<&'static str, String> {
    if let Some(s) = item_type.and_then(Value::as_str) {
        match s {
            "song" => return Ok("song"),
            "video" => return Ok("video"),
            "album" => return Ok("album"),
            "playlist" => return Ok("playlist"),
            "artist" | "library_artist" => return Ok("artist"),
            "non_music_track" => return Ok("episode"),
            "podcast_show" => return Ok("podcast"),
            _ => {}
        }
    }
    if starts_with_val(id, "MPREb_")? {
        return Ok("album");
    }
    if starts_with_val(id, "VL")? || starts_with_val(id, "PL")? {
        return Ok("playlist");
    }
    if starts_with_val(id, "UC")? {
        return Ok("artist");
    }
    Ok("unknown")
}

fn subtitle_for(
    kind: &str,
    artists: &[Value],
    album: Option<&Value>,
    given: String,
    extra: Option<&Value>,
) -> String {
    if !given.is_empty() {
        return given;
    }
    let names = artists
        .iter()
        .map(|a| {
            non_nullish(opt_prop(Some(a), "name"))
                .map(js_to_string)
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(", ");
    let second = match kind {
        "song" => opt_prop(album, "name"),
        "video" => extra,
        _ => return names,
    };
    let mut parts = Vec::new();
    if !names.is_empty() {
        parts.push(names);
    }
    if let Some(v) = second.filter(|v| is_truthy(v)) {
        parts.push(js_to_string(v));
    }
    parts.join(" • ")
}

fn map_album_ref(album_val: Option<&Value>) -> Result<Value, String> {
    let Some(a) = album_val.filter(|v| is_truthy(v)) else {
        return Ok(Value::Null);
    };
    let name = prop(a, "name")?.cloned().unwrap_or_else(js::undefined);
    let id = non_nullish(prop(a, "id")?).cloned().unwrap_or(Value::Null);
    Ok(json!({ "name": name, "id": id }))
}

fn js_parse_int_10(s: &str) -> f64 {
    let s = js_trim(s);
    let (sign, rest) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, &s[1..]),
        Some(b'+') => (1.0, &s[1..]),
        Some(_) => (1.0, s),
        None => return f64::NAN,
    };
    let len = rest.bytes().take_while(|b| b.is_ascii_digit()).count();
    if len == 0 {
        return f64::NAN;
    }
    sign * rest[..len].parse::<f64>().unwrap_or(f64::INFINITY)
}

fn is_plays_or_views(t: &str) -> bool {
    let len = t.len();
    len >= 5
        && (t[len - 5..].eq_ignore_ascii_case("plays")
            || t[len - 5..].eq_ignore_ascii_case("views"))
        && (len == 5
            || !(t.as_bytes()[len - 6].is_ascii_alphanumeric() || t.as_bytes()[len - 6] == b'_'))
}

fn layout_for(items: &[Value], from_list: bool) -> &'static str {
    if items.is_empty() {
        return "square";
    }
    fn kind(v: &Value) -> Option<&str> {
        v.as_object()
            .and_then(|o| o.get("kind"))
            .and_then(Value::as_str)
    }
    if from_list && matches!(kind(&items[0]), Some("song" | "video")) {
        return "tracks";
    }
    if items.iter().all(|i| kind(i) == Some("artist")) {
        return "circle";
    }
    let wide = items
        .iter()
        .filter(|i| {
            i.as_object()
                .and_then(|o| o.get("wide"))
                .is_some_and(is_truthy)
        })
        .count();
    if wide * 2 > items.len() {
        "video"
    } else {
        "square"
    }
}

fn library_toggle(header: Option<&Value>) -> Result<Value, String> {
    let Some(v) = non_nullish(opt_prop(header, "buttons")) else {
        return Ok(Value::Null);
    };
    let buttons = v
        .as_array()
        .ok_or_else(|| "TypeError: header.buttons is not iterable".to_string())?;
    fn target(ep: Option<&Value>) -> Option<&Value> {
        opt_prop(opt_prop(opt_prop(ep, "payload"), "target"), "playlistId")
    }
    for button in buttons {
        if prop(button, "type")?.and_then(Value::as_str) != Some("ToggleButton") {
            continue;
        }
        let pid = non_nullish(target(prop(button, "endpoint")?))
            .or_else(|| non_nullish(target(prop(button, "toggled_endpoint").ok().flatten())));
        if let Some(pid) = pid.filter(|v| is_truthy(v)) {
            let saved = prop(button, "is_toggled")?.and_then(Value::as_bool) == Some(true);
            return Ok(json!({ "playlistId": pid, "saved": saved }));
        }
    }
    Ok(Value::Null)
}

fn header_info_fields(header: Option<&Value>, out: &mut Map<String, Value>) -> Result<(), String> {
    let runs = match non_nullish(opt_prop(opt_prop(header, "strapline_text_one"), "runs")) {
        Some(v) => v
            .as_array()
            .ok_or_else(|| "TypeError: strapline.runs.filter is not a function".to_string())?,
        None => &Vec::new(),
    };
    let mut artists = Vec::new();
    for run in runs {
        let Some(Value::String(s)) = prop(run, "text")? else {
            return Err("TypeError: run.text.trim is not a function".into());
        };
        let trimmed = js_trim(s);
        if trimmed.is_empty() || matches!(trimmed, "•" | "," | "&") {
            continue;
        }
        let link_id = link_of(prop(run, "endpoint")?)
            .and_then(|l| l.as_object()?.get("browseId").cloned())
            .unwrap_or(Value::Null);
        artists.push(json!({ "name": trimmed, "id": link_id }));
    }
    let empty = Value::Object(Map::new());
    let desc = text_of(opt_prop(opt_prop(header, "description"), "description"))?;
    out.insert(
        "title".into(),
        Value::String(text_of(opt_prop(header, "title"))?),
    );
    out.insert(
        "subtitle".into(),
        Value::String(text_of(opt_prop(header, "subtitle"))?),
    );
    out.insert(
        "meta".into(),
        Value::String(text_of(opt_prop(header, "second_subtitle"))?),
    );
    out.insert(
        "description".into(),
        if desc.is_empty() {
            Value::Null
        } else {
            Value::String(desc)
        },
    );
    out.insert(
        "thumbnail".into(),
        thumbnail_of(non_nullish(header).unwrap_or(&empty))?,
    );
    out.insert("artists".into(), Value::Array(artists));
    out.insert(
        "explicit".into(),
        Value::Bool(explicit_of(opt_prop(header, "subtitle_badge"))),
    );
    out.insert("library".into(), library_toggle(header)?);
    Ok(())
}

fn to_uint32(x: f64) -> u32 {
    if !x.is_finite() || x == 0.0 {
        return 0;
    }
    let mut r = x.trunc() % 4_294_967_296.0;
    if r < 0.0 {
        r += 4_294_967_296.0;
    }
    r as u32
}

fn map_responsive_item_ref(node: &Value) -> Result<Option<Value>, String> {
    let linked_obj = link_of(prop(node, "endpoint")?);
    let linked = linked_obj
        .as_ref()
        .and_then(|l| l.as_object()?.get("browseId"));
    let id = match non_nullish(prop(node, "id")?) {
        Some(v) => v.clone(),
        None => match non_nullish(linked) {
            Some(v) if starts_with_val(Some(v), "MPLAUC")? => v
                .as_str()
                .map(|s| Value::String(s[4..].to_string()))
                .unwrap_or_else(|| {
                    let u = js::string_units(v).unwrap_or_default();
                    js::utf16_string(utf16::slice_units(&u, 4, u.len()))
                }),
            Some(v) => v.clone(),
            None => Value::Null,
        },
    };
    if !is_truthy(&id) {
        return Ok(None);
    }
    let kind = kind_of(prop(node, "item_type")?, Some(&id))?;
    let single = prop(node, "author")?
        .filter(|v| is_truthy(v))
        .map(|a| Value::Array(vec![a.clone()]));
    let artists = artists_of(
        non_nullish(prop(node, "artists")?)
            .or_else(|| non_nullish(prop(node, "authors").ok().flatten()))
            .or(single.as_ref()),
    )?;
    let album = map_album_ref(prop(node, "album")?)?;
    let title_src = (if kind == "artist" {
        non_nullish(prop(node, "name")?)
    } else {
        None
    })
    .or_else(|| non_nullish(prop(node, "title").ok().flatten()))
    .or_else(|| non_nullish(prop(node, "name").ok().flatten()));
    let title = match title_src {
        Some(v) => clean_val(v)?,
        None => String::new(),
    };
    let subtitle = subtitle_for(
        kind,
        &artists,
        if album.is_null() { None } else { Some(&album) },
        text_of(prop(node, "subtitle")?)?,
        prop(node, "views")?,
    );
    let duration = non_nullish(opt_prop(prop(node, "duration")?, "seconds"))
        .cloned()
        .unwrap_or(Value::Null);
    Ok(Some(json!({
        "kind": kind,
        "id": id,
        "title": title,
        "subtitle": subtitle,
        "artists": artists,
        "album": album,
        "thumbnail": thumbnail_of(node)?,
        "wide": kind == "video" || is_wide(node)?,
        "durationSec": duration,
        "explicit": explicit_of(prop(node, "badges")?),
    })))
}

fn map_two_row_item_ref(node: &Value) -> Result<Option<Value>, String> {
    let ep = prop(node, "endpoint")?;
    let linked_obj = link_of(ep);
    let linked_id = linked_obj
        .as_ref()
        .and_then(|l| l.as_object()?.get("browseId"));
    let video_id = opt_prop(opt_prop(ep, "payload"), "videoId");
    let Some(id) = non_nullish(prop(node, "id")?)
        .or_else(|| non_nullish(linked_id))
        .or_else(|| non_nullish(video_id))
        .filter(|v| is_truthy(v))
    else {
        return Ok(None);
    };
    let kind = kind_of(prop(node, "item_type")?, Some(id))?;
    let single = prop(node, "author")?
        .filter(|v| is_truthy(v))
        .map(|a| Value::Array(vec![a.clone()]));
    let artists = artists_of(non_nullish(prop(node, "artists")?).or(single.as_ref()))?;
    Ok(Some(json!({
        "kind": kind,
        "id": id,
        "title": text_of(prop(node, "title")?)?,
        "subtitle": text_of(prop(node, "subtitle")?)?,
        "artists": artists,
        "album": null,
        "thumbnail": thumbnail_of(node)?,
        "wide": is_wide(node)?,
        "durationSec": null,
        "explicit": explicit_of(prop(node, "badges")?),
    })))
}

fn map_item_ref(node: &Value) -> Result<Option<Value>, String> {
    match opt_prop(Some(node), "type").and_then(Value::as_str) {
        Some("MusicResponsiveListItem") => map_responsive_item_ref(node),
        Some("MusicTwoRowItem") => map_two_row_item_ref(node),
        _ => Ok(None),
    }
}

fn map_track_ref(node: &Value) -> Result<Option<Value>, String> {
    if opt_prop(Some(node), "type").and_then(Value::as_str) != Some("MusicResponsiveListItem") {
        return Ok(None);
    }
    let Some(id) = prop(node, "id")?.filter(|v| is_truthy(v)) else {
        return Ok(None);
    };
    if let Some(it) = prop(node, "item_type")?.filter(|v| is_truthy(v))
        && !matches!(it.as_str(), Some("song" | "video"))
    {
        return Ok(None);
    }
    let idx_f = js_parse_int_10(&text_of(prop(node, "index")?)?);
    let plays = match non_nullish(prop(node, "flex_columns")?) {
        Some(fc) => {
            let arr = fc
                .as_array()
                .ok_or_else(|| "TypeError: n.flex_columns.map is not a function".to_string())?;
            let mut texts = Vec::with_capacity(arr.len());
            for c in arr {
                texts.push(text_of(prop(c, "title")?)?);
            }
            texts.into_iter().find(|t| is_plays_or_views(t))
        }
        None => None,
    };
    let title = match non_nullish(prop(node, "title")?) {
        Some(v) => clean_val(v)?,
        None => String::new(),
    };
    let artists = artists_of(
        non_nullish(prop(node, "artists")?)
            .or_else(|| non_nullish(prop(node, "authors").ok().flatten())),
    )?;
    let duration = non_nullish(opt_prop(prop(node, "duration")?, "seconds"))
        .cloned()
        .unwrap_or(Value::Null);
    let plays_val = match plays {
        Some(p) => Value::String(p),
        None => non_nullish(prop(node, "views")?)
            .cloned()
            .unwrap_or(Value::Null),
    };
    Ok(Some(json!({
        "videoId": id,
        "title": title,
        "artists": artists,
        "album": map_album_ref(prop(node, "album")?)?,
        "durationSec": duration,
        "explicit": explicit_of(prop(node, "badges")?),
        "thumbnail": thumbnail_of(node)?,
        "index": if idx_f.is_finite() { js::number(idx_f) } else { Value::Null },
        "plays": plays_val,
    })))
}

fn map_shelf_ref(node: &Value) -> Result<Option<Value>, String> {
    let ty = opt_prop(Some(node), "type").and_then(Value::as_str);
    if !matches!(ty, Some("MusicCarouselShelf" | "MusicShelf")) {
        return Ok(None);
    }
    let contents = prop(node, "contents")?
        .and_then(Value::as_array)
        .ok_or_else(|| "TypeError: shelf.contents.map is not a function".to_string())?;
    let mut items = Vec::new();
    for c in contents {
        if let Some(item) = map_item_ref(c)? {
            items.push(item);
        }
    }
    if items.is_empty() {
        return Ok(None);
    }
    if ty == Some("MusicCarouselShelf") {
        let from_list = contents
            .first()
            .and_then(|c| opt_prop(Some(c), "type"))
            .and_then(Value::as_str)
            == Some("MusicResponsiveListItem");
        let header = prop(node, "header")?;
        let strap = text_of(opt_prop(header, "strapline"))?;
        Ok(Some(json!({
            "title": text_of(opt_prop(header, "title"))?,
            "strapline": if strap.is_empty() { Value::Null } else { Value::String(strap) },
            "layout": layout_for(&items, from_list),
            "items": items,
            "seeAll": link_of(opt_prop(opt_prop(header, "more_content"), "endpoint")).unwrap_or(Value::Null),
        })))
    } else {
        let see_all = link_of(prop(node, "endpoint")?)
            .or_else(|| {
                link_of(opt_prop(
                    prop(node, "bottom_button").ok().flatten(),
                    "endpoint",
                ))
            })
            .unwrap_or(Value::Null);
        Ok(Some(json!({
            "title": text_of(prop(node, "title")?)?,
            "strapline": null,
            "layout": layout_for(&items, true),
            "items": items,
            "seeAll": see_all,
        })))
    }
}

fn map_shelves_slice(sections: &[Value]) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    for s in sections {
        if let Some(shelf) = map_shelf_ref(s)?
            && shelf
                .as_object()
                .and_then(|o| o.get("title"))
                .is_some_and(is_truthy)
        {
            out.push(shelf);
        }
    }
    Ok(out)
}

fn map_shelves_val(sections: Option<&Value>) -> Result<Vec<Value>, String> {
    let Some(v) = non_nullish(sections) else {
        return Ok(Vec::new());
    };
    let arr = v
        .as_array()
        .ok_or_else(|| "TypeError: (sections ?? []).map is not a function".to_string())?;
    map_shelves_slice(arr)
}

fn ascii_starts_with_ci(s: &str, prefix: &str) -> bool {
    s.len() >= prefix.len()
        && s.is_char_boundary(prefix.len())
        && s[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn runs_to_text(runs: Option<&Value>) -> Result<Option<String>, String> {
    let Some(v) = non_nullish(runs) else {
        return Ok(None);
    };
    let arr = v
        .as_array()
        .ok_or_else(|| "TypeError: runs.map is not a function".to_string())?;
    let mut out = String::new();
    for r in arr {
        if let Some(t) = non_nullish(prop(r, "text")?) {
            out.push_str(&js_to_string(t));
        }
    }
    Ok(Some(out))
}

fn walk_categories(node: &Value, groups: &mut Vec<Value>) -> Result<(), String> {
    if let Some(arr) = node.as_array() {
        for el in arr {
            walk_categories(el, groups)?;
        }
        return Ok(());
    }
    let Some(obj) = as_js_object(node) else {
        return Ok(());
    };
    let grid = obj.get("gridRenderer").filter(|v| !js::is_undefined(v));
    if let Some(items_val) = opt_prop(grid, "items").filter(|v| is_truthy(v)) {
        let items = items_val
            .as_array()
            .ok_or_else(|| "TypeError: grid.items is not iterable".to_string())?;
        let mut categories = Vec::new();
        for entry in items {
            let button = prop(entry, "musicNavigationButtonRenderer")?;
            let browse = opt_prop(opt_prop(button, "clickCommand"), "browseEndpoint");
            let (Some(btn), Some(browse_id)) = (
                button.filter(|v| is_truthy(v)),
                opt_prop(browse, "browseId").filter(|v| is_truthy(v)),
            ) else {
                continue;
            };
            let title = runs_to_text(opt_prop(opt_prop(Some(btn), "buttonText"), "runs"))?
                .unwrap_or_default();
            let stripe = non_nullish(opt_prop(opt_prop(Some(btn), "solid"), "leftStripeColor"))
                .map_or(0xff44_4444_u32 as f64, |v| js_to_number(Some(v)));
            let params = non_nullish(opt_prop(browse, "params"))
                .cloned()
                .unwrap_or(Value::Null);
            categories.push(json!({
                "title": title,
                "color": argb_to_css(stripe)?,
                "link": { "browseId": browse_id, "params": params },
            }));
        }
        if !categories.is_empty() {
            let title = runs_to_text(opt_prop(
                opt_prop(
                    opt_prop(opt_prop(grid, "header"), "gridHeaderRenderer"),
                    "title",
                ),
                "runs",
            ))?
            .unwrap_or_default();
            groups.push(json!({ "title": title, "categories": categories }));
        }
        return Ok(());
    }
    for v in obj.values() {
        walk_categories(v, groups)?;
    }
    Ok(())
}

// ---- Exported functions ----------------------------------------------------------------

/// Port of `clean` (`src/data/music/mappers.ts:34`).
pub fn clean(value: String) -> Result<String, String> {
    Ok(clean_str(&value))
}

/// Port of `mapResponsiveItem` (`src/data/music/mappers.ts:105`).
pub fn map_responsive_item(node: Value) -> Result<Option<Value>, String> {
    map_responsive_item_ref(&node)
}

/// Port of `mapTwoRowItem` (`src/data/music/mappers.ts:129`).
pub fn map_two_row_item(node: Value) -> Result<Option<Value>, String> {
    map_two_row_item_ref(&node)
}

/// Port of `mapItem` (`src/data/music/mappers.ts:148`).
pub fn map_item(node: Value) -> Result<Option<Value>, String> {
    map_item_ref(&node)
}

/// Port of `mapTrack` (`src/data/music/mappers.ts:155`).
pub fn map_track(node: Value) -> Result<Option<Value>, String> {
    map_track_ref(&node)
}

/// Port of `mapShelf` (`src/data/music/mappers.ts:186`).
pub fn map_shelf(node: Value) -> Result<Option<Value>, String> {
    map_shelf_ref(&node)
}

/// Port of `mapShelves` (`src/data/music/mappers.ts:216`).
pub fn map_shelves(sections: Option<Vec<Value>>) -> Result<Vec<Value>, String> {
    match sections {
        Some(list) => map_shelves_slice(&list),
        None => Ok(Vec::new()),
    }
}

/// Port of `mapHome` (`src/data/music/mappers.ts:222`).
pub fn map_home(feed: Value) -> Result<Vec<Value>, String> {
    map_shelves_val(prop(&feed, "sections")?)
}

/// Port of `mapAlbum` (`src/data/music/mappers.ts:256`).
pub fn map_album(id: String, album: Value) -> Result<Value, String> {
    let list_id = match prop(&album, "url")?.filter(|v| is_truthy(v)) {
        Some(url_val) => {
            let url_str = js_to_string(url_val);
            let parsed =
                Url::parse(&url_str).map_err(|_| format!("TypeError: Invalid URL: {url_str}"))?;
            parsed
                .query_pairs()
                .find(|(k, _)| k == "list")
                .map_or(Value::Null, |(_, v)| Value::String(v.into_owned()))
        }
        None => Value::Null,
    };
    let mut out = Map::new();
    out.insert("id".into(), Value::String(id));
    header_info_fields(prop(&album, "header")?, &mut out)?;
    let contents = prop(&album, "contents")?
        .and_then(Value::as_array)
        .ok_or_else(|| "TypeError: album.contents.map is not a function".to_string())?;
    let mut tracks = Vec::new();
    for item in contents {
        if let Some(t) = map_track_ref(item)? {
            tracks.push(t);
        }
    }
    out.insert("tracks".into(), Value::Array(tracks));
    out.insert("playlistId".into(), list_id);
    out.insert(
        "more".into(),
        Value::Array(map_shelves_val(prop(&album, "sections")?)?),
    );
    Ok(Value::Object(out))
}

/// Port of `mapPlaylist` (`src/data/music/mappers.ts:267`).
pub fn map_playlist(id: String, playlist: Value) -> Result<Value, String> {
    let header = prop(&playlist, "header")?;
    let valid = (opt_prop(header, "type").and_then(Value::as_str) == Some("MusicResponsiveHeader"))
        .then_some(header)
        .flatten();
    let mut out = Map::new();
    out.insert("id".into(), Value::String(id));
    header_info_fields(valid, &mut out)?;
    let items = prop(&playlist, "items")?
        .and_then(Value::as_array)
        .ok_or_else(|| "TypeError: playlist.items.map is not a function".to_string())?;
    let mut tracks = Vec::new();
    for item in items {
        if let Some(t) = map_track_ref(item)? {
            tracks.push(t);
        }
    }
    out.insert("tracks".into(), Value::Array(tracks));
    Ok(Value::Object(out))
}

/// Port of `mapPlaylistTracks` (`src/data/music/mappers.ts:276`).
pub fn map_playlist_tracks(items: Vec<Value>) -> Result<Vec<Value>, String> {
    let mut tracks = Vec::new();
    for item in &items {
        if let Some(t) = map_track_ref(item)? {
            tracks.push(t);
        }
    }
    Ok(tracks)
}

/// Port of `mapArtist` (`src/data/music/mappers.ts:280`).
pub fn map_artist(id: String, artist: Value) -> Result<Value, String> {
    let header = prop(&artist, "header")?;
    let sections = prop(&artist, "sections")?
        .and_then(Value::as_array)
        .ok_or_else(|| "TypeError: sections.find is not a function".to_string())?;
    let mut top_shelf = None;
    for s in sections {
        if prop(s, "type")?.and_then(Value::as_str) == Some("MusicShelf") {
            top_shelf = Some(s);
            break;
        }
    }
    let subscribe = opt_prop(header, "subscription_button");
    let description = match header.filter(|v| is_truthy(v)) {
        Some(h) => {
            let map =
                as_js_object(h).ok_or_else(|| "TypeError: Cannot use 'in' operator".to_string())?;
            if map.contains_key("description") {
                let d = text_of(map.get("description").filter(|v| !js::is_undefined(v)))?;
                if d.is_empty() {
                    Value::Null
                } else {
                    Value::String(d)
                }
            } else {
                Value::Null
            }
        }
        None => Value::Null,
    };
    let empty = Value::Object(Map::new());
    let aud = text_of(opt_prop(subscribe, "subscriber_count"))?;
    let subscription = match opt_prop(subscribe, "channel_id").filter(|v| is_truthy(v)) {
        Some(cid) => {
            json!({ "channelId": cid, "subscribed": opt_prop(subscribe, "subscribed").is_some_and(is_truthy) })
        }
        None => Value::Null,
    };
    let top_contents = match non_nullish(opt_prop(top_shelf, "contents")) {
        Some(v) => v.as_array().ok_or_else(|| {
            "TypeError: (topShelf?.contents ?? []).map is not a function".to_string()
        })?,
        None => &Vec::new(),
    };
    let mut top_songs = Vec::new();
    for item in top_contents {
        if let Some(t) = map_track_ref(item)? {
            top_songs.push(t);
        }
    }
    let mut other_sections = Vec::new();
    for s in sections {
        if prop(s, "type")?.and_then(Value::as_str) != Some("MusicShelf") {
            other_sections.push(s.clone());
        }
    }
    Ok(json!({
        "id": id,
        "name": text_of(opt_prop(header, "title"))?,
        "description": description,
        "heroImage": thumbnail_of(non_nullish(header).unwrap_or(&empty))?,
        "audience": if aud.is_empty() { Value::Null } else { Value::String(aud) },
        "subscription": subscription,
        "topSongs": top_songs,
        "topSongsSeeAll": link_of(opt_prop(top_shelf, "endpoint"))
            .or_else(|| link_of(opt_prop(opt_prop(top_shelf, "bottom_button"), "endpoint")))
            .unwrap_or(Value::Null),
        "shelves": map_shelves_slice(&other_sections)?,
    }))
}

/// Port of `mapSearch` (`src/data/music/mappers.ts:306`).
pub fn map_search(search: Value) -> Result<Value, String> {
    let contents = match non_nullish(prop(&search, "contents")?) {
        Some(v) => v
            .as_array()
            .ok_or_else(|| "TypeError: search.contents is not iterable".to_string())?,
        None => &Vec::new(),
    };
    let (mut top, mut songs, mut artists, mut albums, mut playlists, mut videos) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let mut seen = HashSet::new();
    let mut add = |item: Option<Value>| {
        let Some(item) = item else { return };
        let Some(id_val) = item.as_object().and_then(|o| o.get("id")) else {
            return;
        };
        if !seen.insert(serde_json::to_string(id_val).unwrap_or_default()) {
            return;
        }
        match item
            .as_object()
            .and_then(|o| o.get("kind"))
            .and_then(Value::as_str)
        {
            Some("song") => songs.push(item),
            Some("artist") => artists.push(item),
            Some("album") => albums.push(item),
            Some("playlist") => playlists.push(item),
            Some("video") => videos.push(item),
            _ => {}
        }
    };
    for section in contents {
        if prop(section, "type")?.and_then(Value::as_str) == Some("MusicCardShelf") {
            let on_tap = prop(section, "on_tap")?;
            let link = link_of(on_tap);
            let link_id = link.as_ref().and_then(|l| l.as_object()?.get("browseId"));
            let video_id = opt_prop(opt_prop(on_tap, "payload"), "videoId");
            if let Some(id) = non_nullish(link_id)
                .or_else(|| non_nullish(video_id))
                .filter(|v| is_truthy(v))
            {
                let subtitle = text_of(prop(section, "subtitle")?)?;
                let hint = if ascii_starts_with_ci(&subtitle, "Artist") {
                    Some("artist")
                } else if ascii_starts_with_ci(&subtitle, "Album")
                    || ascii_starts_with_ci(&subtitle, "Single")
                    || ascii_starts_with_ci(&subtitle, "EP")
                {
                    Some("album")
                } else if ascii_starts_with_ci(&subtitle, "Playlist") {
                    Some("playlist")
                } else if video_id.is_some_and(is_truthy) {
                    Some(if ascii_starts_with_ci(&subtitle, "Video") {
                        "video"
                    } else {
                        "song"
                    })
                } else {
                    None
                };
                let item = json!({
                    "kind": kind_of(hint.map(|s| Value::String(s.into())).as_ref(), Some(id))?,
                    "id": id,
                    "title": text_of(prop(section, "title")?)?,
                    "subtitle": subtitle,
                    "artists": [],
                    "album": null,
                    "thumbnail": thumbnail_of(section)?,
                    "wide": false,
                    "durationSec": null,
                    "explicit": explicit_of(prop(section, "subtitle_badges")?),
                });
                top.push(item.clone());
                add(Some(item));
            }
        }
        if let Some(nodes_val) = non_nullish(prop(section, "contents")?) {
            let nodes = nodes_val
                .as_array()
                .ok_or_else(|| "TypeError: section.contents is not iterable".to_string())?;
            for node in nodes {
                add(map_item_ref(node)?);
            }
        }
    }
    for group in [&songs, &albums, &artists, &playlists] {
        if let Some(first) = group.iter().find(|i| {
            let id = i.as_object().and_then(|o| o.get("id"));
            !top.iter()
                .any(|t| t.as_object().and_then(|o| o.get("id")) == id)
        }) && top.len() < 6
        {
            top.push(first.clone());
        }
    }
    Ok(
        json!({ "top": top, "songs": songs, "artists": artists, "albums": albums, "playlists": playlists, "videos": videos }),
    )
}

/// Port of `mapSuggestions` (`src/data/music/mappers.ts:360`).
pub fn map_suggestions(sections: Value) -> Result<Value, String> {
    let (mut queries, mut items) = (Vec::new(), Vec::new());
    let empty = Vec::new();
    let list: &[Value] = match &sections {
        Value::Array(arr) => arr,
        Value::String(_) => &empty, // Strings are iterable in JS; each char has `.contents === undefined`.
        _ => return Err("TypeError: sections is not iterable".into()),
    };
    for section in list {
        let Some(v) = non_nullish(prop(section, "contents")?) else {
            continue;
        };
        let contents = v
            .as_array()
            .ok_or_else(|| "TypeError: section.contents is not iterable".to_string())?;
        for node in contents {
            if prop(node, "type")?.and_then(Value::as_str) == Some("SearchSuggestion") {
                let sug = prop(node, "suggestion")?
                    .ok_or_else(|| "TypeError: suggestion is undefined".to_string())?;
                let fallback;
                let runs: &[Value] = match non_nullish(prop(sug, "runs")?) {
                    Some(v) => v
                        .as_array()
                        .ok_or_else(|| "TypeError: runs.filter is not a function".to_string())?,
                    None => {
                        let t = non_nullish(prop(sug, "text")?)
                            .cloned()
                            .unwrap_or_else(|| Value::String(String::new()));
                        fallback = vec![json!({ "text": t, "bold": false })];
                        &fallback
                    }
                };
                let (mut typed, mut rest) = (String::new(), String::new());
                for r in runs {
                    let t = non_nullish(prop(r, "text")?)
                        .map(js_to_string)
                        .unwrap_or_default();
                    if prop(r, "bold")?.is_some_and(is_truthy) {
                        typed.push_str(&t);
                    } else {
                        rest.push_str(&t);
                    }
                }
                let full = non_nullish(prop(sug, "text")?)
                    .cloned()
                    .unwrap_or_else(|| Value::String(format!("{typed}{rest}")));
                queries.push(json!({ "text": full, "typed": typed, "rest": rest }));
            } else if let Some(item) = map_item_ref(node)? {
                items.push(item);
            }
        }
    }
    Ok(json!({ "queries": queries, "items": items }))
}

/// Port of `argbToCss` (`src/data/music/mappers.ts:384`).
pub fn argb_to_css(argb: f64) -> Result<String, String> {
    let u = to_uint32(argb);
    Ok(format!(
        "rgb({}, {}, {})",
        (u >> 16) & 0xff,
        (u >> 8) & 0xff,
        u & 0xff
    ))
}

/// Port of `mapCategories` (`src/data/music/mappers.ts:395`).
pub fn map_categories(raw: Value) -> Result<Vec<Value>, String> {
    let mut groups = Vec::new();
    walk_categories(&raw, &mut groups)?;
    Ok(groups)
}

/// Port of `mapBrowse` (`src/data/music/mappers.ts:433`).
pub fn map_browse(page: Value, fallback_title: String) -> Result<Value, String> {
    let sections = match non_nullish(prop(&page, "sections")?) {
        Some(v) => v
            .as_array()
            .ok_or_else(|| "TypeError: sections is not iterable".to_string())?,
        None => &Vec::new(),
    };
    let (mut grid, mut tracks) = (Vec::new(), Vec::new());
    for section in sections {
        match prop(section, "type")?.and_then(Value::as_str) {
            Some("Grid" | "GridRenderer") => {
                let list = non_nullish(prop(section, "items")?)
                    .or_else(|| non_nullish(prop(section, "contents").ok().flatten()));
                if let Some(v) = list {
                    let arr = v
                        .as_array()
                        .ok_or_else(|| "TypeError: grid items is not iterable".to_string())?;
                    for item in arr {
                        if let Some(mapped) = map_item_ref(item)? {
                            grid.push(mapped);
                        }
                    }
                }
            }
            Some("MusicPlaylistShelf" | "MusicShelf") => {
                if let Some(v) = non_nullish(prop(section, "contents")?) {
                    let arr = v
                        .as_array()
                        .ok_or_else(|| "TypeError: section.contents is not iterable".to_string())?;
                    for item in arr {
                        if let Some(t) = map_track_ref(item)? {
                            tracks.push(t);
                            continue;
                        }
                        if let Some(other) = map_item_ref(item)?
                            && !matches!(
                                other
                                    .as_object()
                                    .and_then(|o| o.get("kind"))
                                    .and_then(Value::as_str),
                                Some("song" | "video")
                            )
                        {
                            grid.push(other);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let title = text_of(opt_prop(prop(&page, "header")?, "title"))?;
    Ok(json!({
        "title": if title.is_empty() { fallback_title } else { title },
        "shelves": map_shelves_slice(sections)?,
        "grid": grid,
        "tracks": tracks,
    }))
}
