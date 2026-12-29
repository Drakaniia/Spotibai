//! The Rust port of `src/lyrics/parse.ts`.

#![forbid(unsafe_code)]

use crate::util::js;
use regex::{Captures, Regex};
use roxmltree::{Document, Node};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::sync::LazyLock;

const MIN_GAP_MS: f64 = 4000.0;
const TAIL_MS: f64 = 800.0;
const MOSTLY_RIGHT: f64 = 0.85;
const TTM_NS: &str = "http://www.w3.org/ns/ttml#metadata";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const WS: &str = "[\u{0009}-\u{000D} \u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}]";
const CONTENT_KEYS: &[&str] = &[
    "ttml",
    "ttmlContent",
    "lyrics",
    "lrc",
    "content",
    "text",
    "plainLyrics",
    "syncedLyrics",
    "line",
    "lines",
    "lyric",
    "data",
    "result",
    "response",
];

static HEX_ENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#x([0-9a-fA-F]+);").expect("re"));
static DEC_ENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&#([0-9]+);").expect("re"));
static A2_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[([0-9]{1,3}):([0-9]{2})[.:]([0-9]{2,3})\]([^\n\r\u{2028}\u{2029}]*)$")
        .expect("re")
});
static A2_WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<([0-9]{1,3}):([0-9]{2})[.:]([0-9]{2,3})>([^<]*)").expect("re"));
static LRC_STAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[([0-9]{1,3}):([0-9]{2})(?:[.:]([0-9]{2,3}))?\]").expect("re"));
static LRC_OFFSET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^\[offset:([^\]]*)\]$").expect("re")
});
static WORD_STAMP: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"<([0-9]{1,3}):([0-9]{2})[.:]([0-9]{2,3})>").expect("re"));
static KARAOKE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[([0-9]{1,8}),([0-9]{1,8})\]([^\n\r\u{2028}\u{2029}]*)$").expect("re")
});
static PREFIX_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(([0-9]{1,8}),([0-9]{1,8})(?:,[0-9]{1,8})?\)([^()]*)").expect("re")
});
static SUFFIX_WORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([^()]*)\(([0-9]{1,8}),([0-9]{1,8})(?:,[0-9]{1,8})?\)").expect("re")
});
static KARAOKE_TIME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\([0-9]{1,8},[0-9]{1,8}(?:,[0-9]{1,8})?\)").expect("re"));
static LYRIC_CONTENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r#"(?i-u:LyricContent){WS}*={WS}*"([^"]*)""#)).expect("re")
});
static UNESCAPE_TT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i-u:&lt;tt)").expect("re"));
static PLAIN_ERR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i-u:\b(?:lyrics? (?:not found|unavailable)|error)\b)").expect("re")
});
static META_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[[A-Za-z]+:[^\n\r\u{2028}\u{2029}]*\]$").expect("re"));
static TT_OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i-u:<tt)(?:{WS}|>)")).expect("re"));
static TTML_NS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i-u:http://www\.w3\.org/ns/ttml)").expect("re"));

fn is_js_ws(c: char) -> bool {
    matches!(c, '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' | '\u{205F}' | '\u{3000}' | '\u{FEFF}')
}

fn is_unspaced(c: char) -> bool {
    matches!(c, '\u{3400}'..='\u{9FFF}' | '\u{3040}'..='\u{30FF}' | '\u{3000}'..='\u{303F}' | '\u{FF00}'..='\u{FFEF}' | '\u{0E00}'..='\u{0E7F}')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_ws)
}

fn split_lines(s: &str) -> impl Iterator<Item = &str> {
    s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l))
}

fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

fn js_to_number(s: &str) -> f64 {
    let t = js_trim(s);
    if t.is_empty() {
        return 0.0;
    }
    if t == "Infinity" || t == "+Infinity" {
        return f64::INFINITY;
    }
    if t == "-Infinity" {
        return f64::NEG_INFINITY;
    }
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u128::from_str_radix(hex, 16).map_or(f64::NAN, |n| n as f64);
    }
    if let Some(bin) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return u128::from_str_radix(bin, 2).map_or(f64::NAN, |n| n as f64);
    }
    if let Some(oct) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return u128::from_str_radix(oct, 8).map_or(f64::NAN, |n| n as f64);
    }
    if !t
        .bytes()
        .all(|b| b.is_ascii_digit() || matches!(b, b'+' | b'-' | b'.' | b'e' | b'E'))
    {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

#[derive(Clone)]
struct Syl {
    start_ms: f64,
    end_ms: f64,
    start_char: usize,
    end_char: usize,
}

#[derive(Clone)]
struct Word {
    start_ms: f64,
    end_ms: f64,
    text: String,
    syllables: Vec<Syl>,
}

#[derive(Clone)]
struct Line {
    time_ms: f64,
    text: String,
    words: Vec<Word>,
    sung_until_ms: Option<f64>,
    background: Option<Box<Line>>,
    alignment: &'static str,
}

impl Line {
    fn new(time_ms: f64, text: String) -> Self {
        Self {
            time_ms,
            text,
            words: Vec::new(),
            sung_until_ms: None,
            background: None,
            alignment: "start",
        }
    }
    fn has_known_end(&self) -> bool {
        !self.words.is_empty() || self.sung_until_ms.is_some()
    }
    fn end_ms(&self) -> f64 {
        let lead = self
            .words
            .last()
            .map(|w| w.end_ms)
            .or(self.sung_until_ms)
            .unwrap_or(self.time_ms);
        match &self.background {
            Some(bg) => js_max(lead, bg.end_ms()),
            None => lead,
        }
    }
    fn to_value(&self) -> Value {
        let words: Vec<Value> = self
            .words
            .iter()
            .map(|w| {
                let syls: Vec<Value> = w
                    .syllables
                    .iter()
                    .map(|s| json!({ "startMs": js::number(s.start_ms), "endMs": js::number(s.end_ms), "startChar": s.start_char, "endChar": s.end_char }))
                    .collect();
                json!({ "startMs": js::number(w.start_ms), "endMs": js::number(w.end_ms), "text": w.text, "syllables": syls })
            })
            .collect();
        let mut m = Map::new();
        m.insert("timeMs".into(), js::number(self.time_ms));
        m.insert("text".into(), Value::String(self.text.clone()));
        m.insert("words".into(), Value::Array(words));
        m.insert(
            "sungUntilMs".into(),
            self.sung_until_ms.map_or(Value::Null, js::number),
        );
        m.insert(
            "background".into(),
            self.background
                .as_ref()
                .map_or(Value::Null, |b| b.to_value()),
        );
        m.insert("alignment".into(), Value::String(self.alignment.into()));
        Value::Object(m)
    }
}

fn norm_syllables(parts: Vec<Syl>, length: usize) -> Vec<Syl> {
    let mut usable: Vec<Syl> = parts
        .into_iter()
        .filter(|p| p.end_char > p.start_char && p.start_char < length)
        .collect();
    js::sort(&mut usable, |a, b| {
        (a.start_char as f64) - (b.start_char as f64)
    });
    if usable.len() < 2 {
        return Vec::new();
    }
    usable
        .iter()
        .enumerate()
        .map(|(i, p)| Syl {
            start_ms: p.start_ms,
            end_ms: js_max(p.start_ms, p.end_ms),
            start_char: if i == 0 { 0 } else { p.start_char },
            end_char: usable.get(i + 1).map_or(length, |n| n.start_char),
        })
        .collect()
}

struct TimedRun {
    start_ms: f64,
    end_ms: f64,
    raw: String,
}

fn words_from_runs(runs: &[TimedRun]) -> Vec<Word> {
    let glue = runs.iter().any(|r| r.raw.chars().any(is_js_ws));
    let (mut words, mut cur, mut parts) = (Vec::new(), String::new(), Vec::new());
    let (mut cur_u16, mut start, mut end) = (0usize, 0.0_f64, 0.0_f64);
    let mut flush = |cur: &mut String, len: &mut usize, pts: &mut Vec<Syl>, s: f64, e: f64| {
        if !cur.is_empty() {
            words.push(Word {
                start_ms: s,
                end_ms: js_max(s, e),
                text: std::mem::take(cur),
                syllables: norm_syllables(std::mem::take(pts), *len),
            });
        } else {
            pts.clear();
        }
        *len = 0;
    };
    for run in runs {
        let content = js_trim(&run.raw);
        if content.is_empty() {
            flush(&mut cur, &mut cur_u16, &mut parts, start, end);
            continue;
        }
        let joins = glue
            && !cur.is_empty()
            && !run.raw.chars().next().is_some_and(is_js_ws)
            && !cur.chars().next_back().is_some_and(is_unspaced)
            && !content.chars().next().is_some_and(is_unspaced);
        if !joins {
            flush(&mut cur, &mut cur_u16, &mut parts, start, end);
        }
        if cur.is_empty() {
            start = run.start_ms;
            end = run.start_ms;
        }
        let from = cur_u16;
        cur.push_str(content);
        cur_u16 += content.encode_utf16().count();
        let run_end = js_max(run.start_ms, run.end_ms);
        parts.push(Syl {
            start_ms: run.start_ms,
            end_ms: run_end,
            start_char: from,
            end_char: cur_u16,
        });
        end = js_max(end, run_end);
        if !glue || run.raw.chars().next_back().is_some_and(is_js_ws) {
            flush(&mut cur, &mut cur_u16, &mut parts, start, end);
        }
    }
    flush(&mut cur, &mut cur_u16, &mut parts, start, end);
    words
}

fn with_gaps(lines: Vec<Line>) -> Vec<Line> {
    if lines.is_empty() {
        return lines;
    }
    let mut out = Vec::with_capacity(lines.len() + 1);
    if lines[0].time_ms >= MIN_GAP_MS {
        out.push(Line::new(0.0, String::new()));
    }
    for (i, l) in lines.iter().enumerate() {
        out.push(l.clone());
        let Some(next) = lines.get(i + 1) else {
            continue;
        };
        if !l.has_known_end() {
            continue;
        }
        let end = l.end_ms();
        if next.time_ms - end >= MIN_GAP_MS && end > l.time_ms {
            out.push(Line::new(end, String::new()));
        }
    }
    out
}

fn alignments(singers: &[Option<String>], types: &HashMap<String, String>) -> Vec<&'static str> {
    let (mut left, mut last_voice, mut rightward, mut placed) =
        (true, None::<&str>, 0usize, 0usize);
    let mut sides = Vec::with_capacity(singers.len());
    for s_opt in singers {
        let Some(singer) = s_opt.as_deref().filter(|s| !s.is_empty()) else {
            sides.push("start");
            continue;
        };
        let kind = types
            .get(singer)
            .map(String::as_str)
            .unwrap_or(match singer {
                "v1000" => "group",
                "v2000" => "other",
                _ => "person",
            });
        placed += 1;
        if kind == "group" {
            sides.push("start");
            continue;
        }
        match last_voice {
            None => left = kind != "other",
            Some(prev) if prev != singer => left = !left,
            _ => {}
        }
        last_voice = Some(singer);
        if !left {
            rightward += 1;
        }
        sides.push(if left { "start" } else { "end" });
    }
    if placed > 0 && (rightward as f64) / (placed as f64) >= MOSTLY_RIGHT {
        sides
            .into_iter()
            .map(|s| if s == "start" { "end" } else { "start" })
            .collect()
    } else {
        sides
    }
}

fn replace_codepoints(s: &str, re: &Regex, radix: u32) -> Result<String, String> {
    let mut out = String::with_capacity(s.len());
    let mut last = 0usize;
    for caps in re.captures_iter(s) {
        let Some(m) = caps.get(0) else { continue };
        let Some(d) = caps.get(1) else { continue };
        out.push_str(&s[last..m.start()]);
        let cp = u32::from_str_radix(d.as_str(), radix)
            .ok()
            .filter(|&n| n <= 0x10_FFFF)
            .ok_or_else(|| format!("RangeError: Invalid code point {}", d.as_str()))?;
        let ch =
            char::from_u32(cp).ok_or_else(|| format!("RangeError: Invalid code point {cp}"))?;
        out.push(ch);
        last = m.end();
    }
    out.push_str(&s[last..]);
    Ok(out)
}

/// Port of `decodeEntities` (`src/lyrics/parse.ts:23`).
pub fn decode_entities(text: String) -> Result<String, String> {
    if !text.contains('&') {
        return Ok(text);
    }
    let s = replace_codepoints(&text, &HEX_ENT, 16)?;
    let s = replace_codepoints(&s, &DEC_ENT, 10)?;
    Ok(s.replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&"))
}

fn ttml_time_opt(value: Option<&str>) -> Option<f64> {
    let raw = js_trim(value?);
    if raw.is_empty() {
        return None;
    }
    if let Some(ms_part) = raw.strip_suffix("ms") {
        let ms = js_to_number(ms_part);
        return ms.is_finite().then(|| ms.trunc());
    }
    let body = raw.strip_suffix('s').unwrap_or(raw);
    let parts: Vec<f64> = body.split(':').map(js_to_number).collect();
    if parts.len() > 3 || parts.iter().any(|p| !p.is_finite()) {
        return None;
    }
    let seconds = parts.into_iter().fold(0.0, |tot, p| tot * 60.0 + p);
    Some((seconds * 1000.0).trunc())
}

/// Port of `ttmlTime` (`src/lyrics/parse.ts:42`).
pub fn ttml_time(value: Option<String>) -> Result<Option<f64>, String> {
    Ok(ttml_time_opt(value.as_deref()))
}

enum Piece {
    Text(String),
    Timed { text: String, start: f64, end: f64 },
}

fn qualified<'a>(el: Node<'a, '_>, ns: &str, local: &str) -> &'a str {
    if let Some(v) = el.attribute((ns, local)).filter(|s| !s.is_empty()) {
        return v;
    }
    el.attributes()
        .find(|a| a.name() == local)
        .map_or("", |a| a.value())
}

fn text_content(node: Node<'_, '_>) -> String {
    let mut out = String::new();
    for d in node.descendants() {
        if d.is_text()
            && let Some(t) = d.text()
        {
            out.push_str(t);
        }
    }
    out
}

fn has_timed_child(el: Node<'_, '_>) -> bool {
    el.children()
        .filter(|c| c.is_element())
        .any(|c| c.attribute("begin").is_some_and(|s| !s.is_empty()) || has_timed_child(c))
}

fn collect_ttml(node: Node<'_, '_>, in_bg: bool, out: &mut Vec<Piece>, backing: &mut Vec<Piece>) {
    for child in node.children() {
        if child.is_element() {
            let role = qualified(child, TTM_NS, "role");
            if role == "x-translation" || role == "x-roman" {
                continue;
            }
            let next_bg = in_bg || role == "x-bg";
            let begin = ttml_time_opt(child.attribute("begin"));
            let end = ttml_time_opt(child.attribute("end"));
            if let (Some(b), Some(e)) = (begin, end)
                && !has_timed_child(child)
            {
                let piece = Piece::Timed {
                    text: text_content(child),
                    start: b,
                    end: e,
                };
                if next_bg {
                    backing.push(piece);
                } else {
                    out.push(piece);
                }
            } else {
                collect_ttml(child, next_bg, out, backing);
            }
        } else if child.is_text()
            && let Some(t) = child.text()
            && !t.is_empty()
        {
            if in_bg {
                backing.push(Piece::Text(t.into()));
            } else {
                out.push(Piece::Text(t.into()));
            }
        }
    }
}

fn merge_into_words(pieces: &[Piece]) -> Vec<Word> {
    let (mut words, mut cur, mut syls) = (Vec::new(), String::new(), Vec::new());
    let (mut cur_u16, mut start, mut end, mut timed) = (0usize, 0.0_f64, 0.0_f64, false);
    let mut flush = |cur: &mut String,
                     len: &mut usize,
                     syls: &mut Vec<Syl>,
                     s: f64,
                     e: f64,
                     timed: &mut bool| {
        let text = js_trim(cur).to_string();
        cur.clear();
        *len = 0;
        if !text.is_empty() && *timed {
            let text_u16 = text.encode_utf16().count();
            words.push(Word {
                start_ms: s,
                end_ms: e,
                text,
                syllables: norm_syllables(std::mem::take(syls), text_u16),
            });
        } else {
            syls.clear();
        }
        *timed = false;
    };
    for piece in pieces {
        match piece {
            Piece::Text(t) => {
                if js_trim(t).is_empty() {
                    flush(&mut cur, &mut cur_u16, &mut syls, start, end, &mut timed);
                } else if timed {
                    cur.push_str(t);
                    cur_u16 += t.encode_utf16().count();
                }
            }
            Piece::Timed {
                text,
                start: ps,
                end: pe,
            } => {
                let trimmed = js_trim(text);
                if trimmed.is_empty() {
                    continue;
                }
                if text.chars().next().is_some_and(is_js_ws) {
                    flush(&mut cur, &mut cur_u16, &mut syls, start, end, &mut timed);
                }
                if cur.is_empty() {
                    start = *ps;
                }
                let from = cur_u16;
                cur.push_str(trimmed);
                cur_u16 += trimmed.encode_utf16().count();
                syls.push(Syl {
                    start_ms: *ps,
                    end_ms: *pe,
                    start_char: from,
                    end_char: cur_u16,
                });
                end = *pe;
                timed = true;
                if text.chars().next_back().is_some_and(is_js_ws) {
                    flush(&mut cur, &mut cur_u16, &mut syls, start, end, &mut timed);
                }
            }
        }
    }
    flush(&mut cur, &mut cur_u16, &mut syls, start, end, &mut timed);
    words
}

fn line_from_p(p: Node<'_, '_>) -> Option<Line> {
    let (mut pieces, mut bg_pieces) = (Vec::new(), Vec::new());
    collect_ttml(p, false, &mut pieces, &mut bg_pieces);
    let words = merge_into_words(&pieces);
    let bg_words = merge_into_words(&bg_pieces);
    let backing = (!bg_words.is_empty()).then(|| {
        let mut bl = Line::new(
            bg_words[0].start_ms,
            bg_words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
        bl.words = bg_words;
        Box::new(bl)
    });
    if words.is_empty() {
        let text = js_trim(&text_content(p)).to_string();
        let begin = ttml_time_opt(p.attribute("begin"))?;
        if text.is_empty() {
            return None;
        }
        let mut l = Line::new(begin, text);
        l.sung_until_ms = ttml_time_opt(p.attribute("end")).filter(|&e| e > begin);
        return Some(l);
    }
    let begin = ttml_time_opt(p.attribute("begin")).unwrap_or(words[0].start_ms);
    let mut l = Line::new(
        begin.min(words[0].start_ms),
        words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    l.words = words;
    l.background = backing;
    Some(l)
}

fn parse_ttml_lines(ttml: &str) -> Vec<Line> {
    let Ok(doc) = Document::parse(ttml) else {
        return Vec::new();
    };
    let mut types = HashMap::new();
    let ttm_agents: Vec<_> = doc
        .descendants()
        .filter(|n| {
            n.is_element()
                && n.tag_name().name() == "agent"
                && n.tag_name().namespace() == Some(TTM_NS)
        })
        .collect();
    let agents = if !ttm_agents.is_empty() {
        ttm_agents
    } else {
        doc.descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "agent")
            .collect()
    };
    for agent in agents {
        let id = qualified(agent, XML_NS, "id");
        if let Some(ty) = agent.attribute("type").filter(|s| !s.is_empty())
            && !id.is_empty()
        {
            types.insert(id.to_string(), ty.to_string());
        }
    }
    let mut sung: Vec<(Line, Option<String>)> = Vec::new();
    for p in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "p")
    {
        if let Some(l) = line_from_p(p) {
            let ag = qualified(p, TTM_NS, "agent");
            sung.push((l, (!ag.is_empty()).then(|| ag.to_string())));
        }
    }
    js::sort(&mut sung, |a, b| a.0.time_ms - b.0.time_ms);
    let singers: Vec<Option<String>> = sung.iter().map(|(_, a)| a.clone()).collect();
    let sides = alignments(&singers, &types);
    let lines = sung
        .into_iter()
        .zip(sides)
        .map(|((mut l, _), side)| {
            l.alignment = side;
            l
        })
        .collect();
    with_gaps(lines)
}

/// Port of `parseTtml` (`src/lyrics/parse.ts:148`).
pub fn parse_ttml(ttml: String) -> Result<Vec<Value>, String> {
    Ok(parse_ttml_lines(&ttml).iter().map(Line::to_value).collect())
}

fn stamp_opt(m: &str, s: &str, f: Option<&str>) -> f64 {
    let f_ms = match f {
        None => 0.0,
        Some(f) if f.len() == 3 => js_to_number(f),
        Some(f) => js_to_number(f) * 10.0,
    };
    js_to_number(m) * 60_000.0 + js_to_number(s) * 1000.0 + f_ms
}

fn cap_stamp(c: &Captures<'_>, i: usize) -> f64 {
    stamp_opt(&c[i], &c[i + 1], c.get(i + 2).map(|m| m.as_str()))
}

fn parse_lrc_offset_ms(raw: &str) -> f64 {
    let trimmed = js_trim(raw);
    if trimmed.is_empty() {
        return 0.0;
    }
    // Whole number is milliseconds per LRC spec; decimal is seconds.
    if let Ok(ms) = trimmed.parse::<i64>() {
        return ms.clamp(i32::MIN.into(), i32::MAX.into()) as f64;
    }
    let val = js_to_number(trimmed);
    if !val.is_finite() {
        return 0.0;
    }
    (val * 1000.0).clamp(i32::MIN as f64, i32::MAX as f64)
}

fn parse_enhanced_lrc_lines(lrc: &str) -> Result<Vec<Line>, String> {
    let mut rows = Vec::new();
    for raw in split_lines(lrc) {
        let Some(m) = A2_LINE.captures(js_trim(raw)) else {
            continue;
        };
        let body = &m[4];
        let words: Vec<(f64, String)> = A2_WORD
            .captures_iter(body)
            .map(|w| (cap_stamp(&w, 1), w[4].to_string()))
            .collect();
        rows.push((cap_stamp(&m, 1), words, js_trim(body).to_string()));
    }
    js::sort(&mut rows, |a, b| a.0 - b.0);
    if !rows.iter().any(|r| !r.1.is_empty()) {
        return Ok(Vec::new());
    }
    let mut lines = Vec::new();
    for (idx, (time_ms, w_list, plain)) in rows.iter().enumerate() {
        if w_list.is_empty() {
            let text = decode_entities(plain.clone())?;
            if !text.is_empty() {
                lines.push(Line::new(*time_ms, text));
            }
            continue;
        }
        let line_end = rows
            .get(idx + 1)
            .map_or(w_list[w_list.len() - 1].0 + TAIL_MS, |r| r.0);
        let mut runs = Vec::with_capacity(w_list.len());
        for (i, (ws, wt)) in w_list.iter().enumerate() {
            runs.push(TimedRun {
                start_ms: *ws,
                end_ms: w_list.get(i + 1).map_or(line_end, |n| n.0),
                raw: decode_entities(wt.clone())?,
            });
        }
        let words = words_from_runs(&runs);
        if words.is_empty() {
            continue;
        }
        let mut l = Line::new(
            time_ms.min(words[0].start_ms),
            words
                .iter()
                .map(|w| w.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
        l.words = words;
        lines.push(l);
    }
    Ok(with_gaps(lines))
}

/// Port of `parseEnhancedLrc` (`src/lyrics/parse.ts:189`).
pub fn parse_enhanced_lrc(lrc: String) -> Result<Vec<Value>, String> {
    Ok(parse_enhanced_lrc_lines(&lrc)?
        .iter()
        .map(Line::to_value)
        .collect())
}

fn parse_lrc_lines(lrc: &str) -> Vec<Line> {
    let mut all = Vec::new();
    let mut offset_ms = 0.0_f64;
    for raw in split_lines(lrc) {
        let trimmed = js_trim(raw);
        if let Some(off) = LRC_OFFSET.captures(trimmed) {
            offset_ms = parse_lrc_offset_ms(&off[1]);
            continue;
        }
        // Collect all leading line timestamps so compressed choruses expand to every occurrence.
        let mut times = Vec::new();
        let mut rest = raw;
        while let Some(m) = LRC_STAMP.captures(rest) {
            let Some(full) = m.get(0) else { break };
            times.push(cap_stamp(&m, 1));
            rest = &rest[full.end()..];
        }
        if times.is_empty() {
            continue;
        }
        let mut body = rest;
        let mut alignment = "start";
        if let Some(after) = body.strip_prefix("<R>") {
            body = after;
            alignment = "end";
        }
        let marks: Vec<(usize, usize, f64)> = WORD_STAMP
            .captures_iter(body)
            .filter_map(|c| c.get(0).map(|gm| (gm.start(), gm.end(), cap_stamp(&c, 1))))
            .collect();
        let text = js_trim(&WORD_STAMP.replace_all(body, "")).to_string();
        if marks.is_empty() {
            for t in times {
                let mut l = Line::new(t, text.clone());
                l.alignment = alignment;
                all.push(l);
            }
        } else {
            let runs: Vec<TimedRun> = marks
                .iter()
                .enumerate()
                .map(|(i, &(_, end, start_ms))| {
                    let (until, end_ms) = marks
                        .get(i + 1)
                        .map_or((body.len(), start_ms), |&(ns, _, nms)| (ns, nms));
                    TimedRun {
                        start_ms,
                        end_ms,
                        raw: body[end..until].to_string(),
                    }
                })
                .collect();
            let mut l = Line::new(times[0], text);
            l.words = words_from_runs(&runs);
            l.alignment = alignment;
            all.push(l);
        }
    }
    if offset_ms != 0.0 {
        for l in &mut all {
            l.time_ms = (l.time_ms - offset_ms).max(0.0);
            for w in &mut l.words {
                w.start_ms = (w.start_ms - offset_ms).max(0.0);
                w.end_ms = (w.end_ms - offset_ms).max(0.0);
            }
        }
    }
    js::sort(&mut all, |a, b| a.time_ms - b.time_ms);
    let mut kept = Vec::with_capacity(all.len() + 1);
    for (i, l) in all.iter().enumerate() {
        if !l.text.is_empty()
            || all
                .get(i + 1)
                .is_none_or(|n| n.time_ms - l.time_ms >= MIN_GAP_MS)
        {
            kept.push(l.clone());
        }
    }
    if kept
        .first()
        .is_some_and(|f| !f.text.is_empty() && f.time_ms >= MIN_GAP_MS)
    {
        kept.insert(0, Line::new(0.0, String::new()));
    }
    kept
}

/// Port of `parseLrc` (`src/lyrics/parse.ts:227`).
pub fn parse_lrc(lrc: String) -> Result<Vec<Value>, String> {
    Ok(parse_lrc_lines(&lrc).iter().map(Line::to_value).collect())
}

fn karaoke_content(raw: &str) -> String {
    match LYRIC_CONTENT
        .captures(raw)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .filter(|s| !s.is_empty())
    {
        Some(inner) => inner
            .replace("&quot;", "\"")
            .replace("&apos;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&"),
        None => raw.to_string(),
    }
}

/// Port of `looksLikeKaraoke` (`src/lyrics/parse.ts:281`).
pub fn looks_like_karaoke(raw: String) -> Result<bool, String> {
    let content = karaoke_content(&raw);
    Ok(split_lines(&content).any(|l| {
        KARAOKE_LINE.captures(js_trim(l)).is_some_and(|m| {
            let body = &m[3];
            !body.is_empty() && (PREFIX_WORD.is_match(body) || SUFFIX_WORD.is_match(body))
        })
    }))
}

fn parse_karaoke_lines(raw: &str) -> Result<Vec<Line>, String> {
    let mut rows = Vec::new();
    let content = karaoke_content(raw);
    for source in split_lines(&content) {
        let Some(m) = KARAOKE_LINE.captures(js_trim(source)) else {
            continue;
        };
        let (line_start, line_dur, body) = (js_to_number(&m[1]), js_to_number(&m[2]), &m[3]);
        let mut pref_runs = Vec::new();
        for c in PREFIX_WORD.captures_iter(body) {
            let s = js_to_number(&c[1]);
            pref_runs.push(TimedRun {
                start_ms: s,
                end_ms: s + js_to_number(&c[2]),
                raw: decode_entities(c[3].to_string())?,
            });
        }
        let mut suff_runs = Vec::new();
        for c in SUFFIX_WORD.captures_iter(body) {
            let s = js_to_number(&c[2]);
            suff_runs.push(TimedRun {
                start_ms: s,
                end_ms: s + js_to_number(&c[3]),
                raw: decode_entities(c[1].to_string())?,
            });
        }
        let (prefixed, suffixed) = (words_from_runs(&pref_runs), words_from_runs(&suff_runs));
        let u16_len = |ws: &[Word]| {
            ws.iter()
                .map(|w| w.text.encode_utf16().count())
                .sum::<usize>()
        };
        let words = if u16_len(&prefixed) >= u16_len(&suffixed) {
            prefixed
        } else {
            suffixed
        };
        if words.is_empty() {
            continue;
        }
        let text = js_trim(&decode_entities(
            KARAOKE_TIME.replace_all(body, "").into_owned(),
        )?)
        .to_string();
        if text.is_empty() {
            continue;
        }
        let mut l = Line::new(line_start.min(words[0].start_ms), text);
        l.words = words;
        l.sung_until_ms = (line_dur > 0.0).then_some(line_start + line_dur);
        rows.push(l);
    }
    js::sort(&mut rows, |a, b| a.time_ms - b.time_ms);
    Ok(with_gaps(rows))
}

/// Port of `parseKaraoke` (`src/lyrics/parse.ts:290`).
pub fn parse_karaoke(raw: String) -> Result<Vec<Value>, String> {
    Ok(parse_karaoke_lines(&raw)?
        .iter()
        .map(Line::to_value)
        .collect())
}

fn is_truthy_json(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn extract(value: &Value) -> Option<String> {
    match value {
        Value::Null | Value::Bool(_) | Value::Number(_) => None,
        Value::String(s) => {
            let text = js_trim(s);
            if let Ok(nested) = serde_json::from_str::<Value>(text)
                && (nested.is_object() || nested.is_array())
            {
                return extract(&nested);
            }
            Some(text.to_string())
        }
        Value::Array(arr) => {
            let parts: Vec<String> = arr
                .iter()
                .filter_map(extract)
                .filter(|s| !s.is_empty())
                .collect();
            (!parts.is_empty()).then(|| parts.join("\n"))
        }
        Value::Object(obj) => {
            if obj.get("isError") == Some(&Value::Bool(true))
                || obj.get("ok") == Some(&Value::Bool(false))
                || obj.get("error").is_some_and(is_truthy_json)
            {
                return None;
            }
            for &key in CONTENT_KEYS {
                if let Some(found) = obj.get(key).and_then(extract).filter(|s| !s.is_empty()) {
                    return Some(found);
                }
            }
            obj.get("metadata")
                .and_then(extract)
                .or_else(|| obj.get("words").and_then(extract))
        }
    }
}

/// Port of `unwrap` (`src/lyrics/parse.ts:353`).
pub fn unwrap(raw: String) -> Result<Option<String>, String> {
    let mut value = js_trim(&raw.replace('\u{FEFF}', "")).to_string();
    if value.starts_with("```") {
        let mut lines: Vec<&str> = value.split('\n').skip(1).collect();
        if lines.last().is_some_and(|l| js_trim(l) == "```") {
            lines.pop();
        }
        value = js_trim(&lines.join("\n")).to_string();
    }
    if value.is_empty() {
        return Ok(None);
    }
    Ok(match serde_json::from_str::<Value>(&value) {
        Ok(parsed) => extract(&parsed)
            .map(|s| js_trim(&s).to_string())
            .filter(|s| !s.is_empty()),
        Err(_) => Some(value),
    })
}

fn plain_lines_internal(content: &str) -> Vec<Line> {
    if PLAIN_ERR.is_match(content) {
        return Vec::new();
    }
    split_lines(content)
        .map(js_trim)
        .filter(|l| !l.is_empty() && !META_TAG.is_match(l))
        .map(|l| Line::new(0.0, l.to_string()))
        .collect()
}

/// Port of `plainLines` (`src/lyrics/parse.ts:374`).
pub fn plain_lines(content: String) -> Result<Vec<Value>, String> {
    Ok(plain_lines_internal(&content)
        .iter()
        .map(Line::to_value)
        .collect())
}

fn unescape_ttml(value: &str) -> String {
    if UNESCAPE_TT.is_match(value) {
        value
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&#39;", "'")
            .replace("&apos;", "'")
            .replace("&amp;", "&")
    } else {
        value.to_string()
    }
}

/// Port of `parseProvider` (`src/lyrics/parse.ts:390`).
pub fn parse_provider(raw: String) -> Result<Option<Value>, String> {
    let Some(unwrapped) = unwrap(raw)? else {
        return Ok(None);
    };
    let content = unescape_ttml(&unwrapped);
    let (lines, ttml) = if TT_OPEN.is_match(&content) || TTML_NS_RE.is_match(&content) {
        (parse_ttml_lines(&content), Some(content))
    } else if looks_like_karaoke(content.clone())? {
        (parse_karaoke_lines(&content)?, None)
    } else if content.trim_start_matches(is_js_ws).starts_with('<') {
        (Vec::new(), None)
    } else {
        let mut ls = parse_enhanced_lrc_lines(&content)?;
        if ls.is_empty() {
            ls = parse_lrc_lines(&content);
        }
        if ls.is_empty() {
            ls = plain_lines_internal(&content);
        }
        (ls, None)
    };
    if !lines.iter().any(|l| !js_trim(&l.text).is_empty()) {
        return Ok(None);
    }
    Ok(Some(json!({
        "lines": lines.iter().map(Line::to_value).collect::<Vec<_>>(),
        "ttml": ttml,
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn basics() {
        assert_eq!(
            decode_entities("don&#x27;t &amp; won&#39;t".into()).unwrap(),
            "don't & won't"
        );
        assert_eq!(ttml_time(Some("1:05.20".into())).unwrap(), Some(65200.0));
        assert_eq!(ttml_time(Some(":".into())).unwrap(), Some(0.0));
        let ttml = r#"<tt xmlns="http://www.w3.org/ns/ttml" xmlns:ttm="http://www.w3.org/ns/ttml#metadata"><body><div><p begin="27.395" end="29.0" ttm:agent="v1"><span begin="27.395" end="27.549">I</span> <span begin="27.8" end="28.0">e</span><span begin="28.0" end="28.6">nough</span><span ttm:role="x-bg"><span begin="28.6" end="29.0">(ooh)</span></span></p></div></body></tt>"#;
        let parsed = parse_ttml(ttml.into()).unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1]["text"], "I enough");
        assert_eq!(parsed[1]["background"]["text"], "(ooh)");
    }

    #[test]
    fn lrc_offset_whole_number_is_milliseconds() {
        for (off, expected) in [("+500", 4500.0), ("-500", 5500.0), ("250", 4750.0), ("0.5", 4500.0)] {
            let l = parse_lrc(format!("[offset:{off}]\n[00:05.00]Hello\n[00:07.00]World")).unwrap();
            let first = l
                .iter()
                .find(|v| v["text"].as_str().is_some_and(|s| !s.is_empty()))
                .unwrap();
            assert_eq!(first["timeMs"].as_f64(), Some(expected), "offset={off}");
        }
    }

    #[test]
    fn lrc_expands_repeated_chorus_stamps_and_keeps_inline_times() {
        let l = parse_lrc("[00:05.00]Hello\n[00:07.00][00:12.00]World".into()).unwrap();
        let got: Vec<(f64, &str)> = l
            .iter()
            .filter(|v| v["text"].as_str().is_some_and(|s| !s.is_empty()))
            .map(|v| (v["timeMs"].as_f64().unwrap(), v["text"].as_str().unwrap()))
            .collect();
        assert_eq!(got, vec![(5000.0, "Hello"), (7000.0, "World"), (12000.0, "World")]);

        let inline = parse_lrc("[00:05.00]Meet me at [12:30] sharp".into()).unwrap();
        assert_eq!(inline[1]["timeMs"].as_f64(), Some(5000.0));
        assert_eq!(inline[1]["text"], "Meet me at [12:30] sharp");
    }
}
