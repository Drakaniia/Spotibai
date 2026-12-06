//! The Rust port of `src/lyrics/ttml.ts`.

#![forbid(unsafe_code)]

use crate::util::{js, utf16};
use serde_json::{Map, Value};

fn escape_xml(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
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

fn clock(ms: f64) -> String {
    let x = js_max(0.0, ms) / 1000.0;
    if !x.is_finite() || x.abs() >= 1e21 {
        return js::number_to_string(x);
    }
    // Exact binary-float midpoints for `.toFixed(3)` are odd multiples of 1/16; JS rounds half away from zero.
    if x.abs() < 562_949_953_421_312.0 && (x * 16.0).fract() == 0.0 && (x * 16.0) as i64 % 2 != 0 {
        let p = (x * 16.0) as i64;
        let t = (p * 125 + p.signum()) / 2;
        return format!(
            "{}{}.{:03}",
            if t < 0 { "-" } else { "" },
            t.unsigned_abs() / 1000,
            t.unsigned_abs() % 1000
        );
    }
    format!("{x:.3}")
}

fn as_obj<'a>(v: &'a Value, ctx: &str) -> Result<&'a Map<String, Value>, String> {
    v.as_object()
        .filter(|_| !js::is_undefined(v))
        .ok_or_else(|| format!("TypeError: {ctx}"))
}

fn prop_arr<'a>(obj: &'a Map<String, Value>, k: &str) -> Result<&'a [Value], String> {
    obj.get(k)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .ok_or_else(|| format!("TypeError: Cannot read properties of null (reading '{k}')"))
}

fn num(v: Option<&Value>) -> f64 {
    match v {
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) => {
            let t = s.trim();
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

fn text_str(v: Option<&Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(v) if js::is_undefined(v) => "undefined".into(),
        Some(Value::Null) => "null".into(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(v) => js::as_number(v)
            .map(js::number_to_string)
            .or_else(|| js::string_units(v).map(|u| String::from_utf16_lossy(&u)))
            .unwrap_or_else(|| "[object Object]".into()),
    }
}

fn slice_utf16(text: &str, start: Option<&Value>, end: Option<&Value>) -> String {
    let units = utf16::units(text);
    let len = units.len();
    let idx = |v: Option<&Value>, default: usize| match v {
        None => default,
        Some(v) if js::is_undefined(v) => default,
        Some(v) => {
            let n = num(Some(v));
            if n.is_nan() {
                0
            } else if n < 0.0 {
                (len as f64 + n.trunc()).clamp(0.0, len as f64) as usize
            } else {
                n.trunc().min(len as f64) as usize
            }
        }
    };
    let (s, e) = (idx(start, 0), idx(end, len));
    if s >= e {
        String::new()
    } else {
        utf16::slice(&units, s, e)
    }
}

fn spans_of(words: &[Value]) -> Result<String, String> {
    words
        .iter()
        .map(|w| {
            let w = as_obj(w, "reading 'syllables'")?;
            let syls = prop_arr(w, "syllables")?;
            let text = text_str(w.get("text"));
            if syls.is_empty() {
                return Ok(format!(
                    "<span begin=\"{}\" end=\"{}\">{}</span>",
                    clock(num(w.get("startMs"))),
                    clock(num(w.get("endMs"))),
                    escape_xml(&text)
                ));
            }
            syls.iter()
                .map(|s| {
                    let s = as_obj(s, "reading 'startMs'")?;
                    let part = slice_utf16(&text, s.get("startChar"), s.get("endChar"));
                    Ok(format!(
                        "<span begin=\"{}\" end=\"{}\">{}</span>",
                        clock(num(s.get("startMs"))),
                        clock(num(s.get("endMs"))),
                        escape_xml(&part)
                    ))
                })
                .collect::<Result<String, String>>()
        })
        .collect::<Result<Vec<_>, String>>()
        .map(|v| v.join(" "))
}

/// Port of `writeTtml` (`src/lyrics/ttml.ts:41`).
pub fn write_ttml(lines: Vec<Value>, language: Option<String>) -> Result<String, String> {
    let mut sung = Vec::new();
    for l in &lines {
        let obj = as_obj(l, "reading 'text'")?;
        let empty = match obj.get("text") {
            Some(Value::String(s)) => s.is_empty(),
            Some(v) if !v.is_null() && !js::is_undefined(v) => {
                js::string_units(v).is_some_and(|u| u.is_empty())
            }
            _ => return Err("TypeError: Cannot read properties of null (reading 'length')".into()),
        };
        if !empty {
            sung.push(obj);
        }
    }

    let mut timed = false;
    for l in &sung {
        if num(l.get("timeMs")) > 0.0 || !prop_arr(l, "words")?.is_empty() {
            timed = true;
            break;
        }
    }
    let mut word_timed = false;
    for l in &sung {
        if !prop_arr(l, "words")?.is_empty() {
            word_timed = true;
            break;
        }
    }
    let duet = sung
        .iter()
        .any(|l| l.get("alignment").and_then(Value::as_str) == Some("end"));

    let mut paragraphs = Vec::with_capacity(sung.len());
    for (i, l) in sung.iter().enumerate() {
        let agent = match (
            duet,
            l.get("alignment").and_then(Value::as_str) == Some("end"),
        ) {
            (true, true) => " ttm:agent=\"v2\"",
            (true, false) => " ttm:agent=\"v1\"",
            (false, _) => "",
        };
        let text = text_str(l.get("text"));
        if !timed {
            paragraphs.push(format!("<p{agent}>{}</p>", escape_xml(&text)));
            continue;
        }
        let words = prop_arr(l, "words")?;
        let time_ms = num(l.get("timeMs"));
        let bg = l
            .get("background")
            .filter(|v| !v.is_null() && !js::is_undefined(v));
        if let Some(last_w) = words.last() {
            let last_w_end = num(as_obj(last_w, "reading 'endMs'")?.get("endMs"));
            let (bg_end, bg_html) = if let Some(b) = bg {
                let bw = prop_arr(as_obj(b, "reading 'words'")?, "words")?;
                let be = match bw.last().filter(|v| !v.is_null() && !js::is_undefined(v)) {
                    Some(lw) => as_obj(lw, "reading 'endMs'")?
                        .get("endMs")
                        .filter(|v| !v.is_null() && !js::is_undefined(v))
                        .map_or(0.0, |v| num(Some(v))),
                    None => 0.0,
                };
                let html = if bw.is_empty() {
                    String::new()
                } else {
                    format!(" <span ttm:role=\"x-bg\">{}</span>", spans_of(bw)?)
                };
                (be, html)
            } else {
                (0.0, String::new())
            };
            paragraphs.push(format!(
                "<p begin=\"{}\" end=\"{}\"{agent}>{}{bg_html}</p>",
                clock(time_ms),
                clock(js_max(last_w_end, bg_end)),
                spans_of(words)?
            ));
        } else {
            let line_text = match bg {
                Some(b) => format!(
                    "{text} {}",
                    text_str(as_obj(b, "reading 'text'")?.get("text"))
                ),
                None => text,
            };
            let next = sung
                .get(i + 1)
                .and_then(|n| n.get("timeMs"))
                .filter(|v| !v.is_null() && !js::is_undefined(v))
                .map(|v| num(Some(v)));
            let end = l
                .get("sungUntilMs")
                .filter(|v| !v.is_null() && !js::is_undefined(v))
                .map(|v| num(Some(v)))
                .or(next)
                .unwrap_or(time_ms + 5000.0);
            paragraphs.push(format!(
                "<p begin=\"{}\" end=\"{}\"{agent}>{}</p>",
                clock(time_ms),
                clock(js_max(end, time_ms)),
                escape_xml(&line_text)
            ));
        }
    }

    let agents = if duet {
        "<ttm:agent type=\"person\" xml:id=\"v1\"/><ttm:agent type=\"other\" xml:id=\"v2\"/>"
    } else {
        ""
    };
    let timing = if word_timed {
        "Word"
    } else if timed {
        "Line"
    } else {
        "None"
    };
    Ok(format!(
        "<tt xmlns=\"http://www.w3.org/ns/ttml\" xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" xmlns:itunes=\"http://music.apple.com/lyric-ttml-internal\" xml:lang=\"{}\" itunes:timing=\"{timing}\"><head><metadata>{agents}</metadata></head><body><div>{}</div></body></tt>",
        escape_xml(&language.unwrap_or_else(|| "en".into())),
        paragraphs.join("")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn basics() {
        assert_eq!(clock(62.5), "0.063");
        assert_eq!(clock(f64::NAN), "NaN");
        let out = write_ttml(vec![json!({"timeMs":0,"text":"a & b","words":[],"sungUntilMs":null,"background":null,"alignment":"start"})], None).unwrap();
        assert!(out.contains("itunes:timing=\"None\""));
        assert!(out.contains("<p>a &amp; b</p>"));
    }
}
