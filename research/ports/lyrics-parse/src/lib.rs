//! JS bindings for `src/lyrics/parse.ts`: generated from the signatures in `port.rs` by rust-anything.
//! Regenerate with `rust-anything refresh` after changing them.

use napi_derive::napi;

pub mod js;
pub mod port;
pub mod wire;

#[allow(unused_imports)]
use serde_json::Value;
pub mod utf16;

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".into())
}

#[allow(dead_code)]
fn run<T>(f: impl FnOnce() -> Result<T, String>) -> napi::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result.map_err(napi::Error::from_reason),
        Err(payload) => Err(napi::Error::from_reason(format!(
            "Rust panic: {}",
            panic_message(&*payload)
        ))),
    }
}

/// `decodeEntities`.
#[napi(js_name = "decodeEntities")]
pub fn decode_entities(text: String) -> napi::Result<String> {
    run(move || {
        let out = port::decode_entities(text)?;
        Ok(out)
    })
}

/// `ttmlTime`.
#[napi(js_name = "ttmlTime")]
pub fn ttml_time(value: Option<String>) -> napi::Result<Option<f64>> {
    run(move || {
        let out = port::ttml_time(value)?;
        Ok(out)
    })
}

/// `parseTtml`.
#[napi(js_name = "parseTtml")]
pub fn parse_ttml(ttml: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_ttml(ttml)?;
        crate::js::to_json(&out)
    })
}

/// `parseEnhancedLrc`.
#[napi(js_name = "parseEnhancedLrc")]
pub fn parse_enhanced_lrc(lrc: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_enhanced_lrc(lrc)?;
        crate::js::to_json(&out)
    })
}

/// `parseLrc`.
#[napi(js_name = "parseLrc")]
pub fn parse_lrc(lrc: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_lrc(lrc)?;
        crate::js::to_json(&out)
    })
}

/// `looksLikeKaraoke`.
#[napi(js_name = "looksLikeKaraoke")]
pub fn looks_like_karaoke(raw: String) -> napi::Result<bool> {
    run(move || {
        let out = port::looks_like_karaoke(raw)?;
        Ok(out)
    })
}

/// `parseKaraoke`.
#[napi(js_name = "parseKaraoke")]
pub fn parse_karaoke(raw: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_karaoke(raw)?;
        crate::js::to_json(&out)
    })
}

/// `unwrap`.
#[napi(js_name = "unwrap")]
pub fn unwrap(raw: String) -> napi::Result<Option<String>> {
    run(move || {
        let out = port::unwrap(raw)?;
        Ok(out)
    })
}

/// `parseProvider`.
#[napi(js_name = "parseProvider")]
pub fn parse_provider(raw: String) -> napi::Result<String> {
    run(move || {
        let out = port::parse_provider(raw)?;
        crate::js::to_json(&out)
    })
}

/// `plainLines`.
#[napi(js_name = "plainLines")]
pub fn plain_lines(content: String) -> napi::Result<String> {
    run(move || {
        let out = port::plain_lines(content)?;
        crate::js::to_json(&out)
    })
}

// ---- the binary wire ------------------------------------------------------------------------

type WireBuffers = (
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint8Array,
    napi::bindgen_prelude::Uint32Array,
);

thread_local! {
    static WIRE: std::cell::RefCell<Option<WireBuffers>> = const { std::cell::RefCell::new(None) };
    static PENDING: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
    static SCRATCH: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Registers the argument, result and argument-length buffers `index.cjs` uses.
#[napi(js_name = "rustAnythingWireInit")]
pub fn rust_anything_wire_init(
    input: napi::bindgen_prelude::Uint8Array,
    output: napi::bindgen_prelude::Uint8Array,
    len: napi::bindgen_prelude::Uint32Array,
) {
    WIRE.with(|w| *w.borrow_mut() = Some((input, output, len)));
}

/// Copies a result that did not fit into the (now larger) result buffer.
#[napi(js_name = "rustAnythingWireFlush")]
pub fn rust_anything_wire_flush() -> f64 {
    let bytes = PENDING.with(|p| std::mem::take(&mut *p.borrow_mut()));
    WIRE.with(|w| {
        let mut w = w.borrow_mut();
        let Some((_, output, _)) = w.as_mut() else {
            return -1.0;
        };
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = bytes.len().min(out.len());
        out[..n].copy_from_slice(&bytes[..n]);
        n as f64
    })
}

/// Reads the argument bytes (`wLen[0]` of them), runs `f`, and writes its result; a negative
/// return is the size of a result that did not fit, kept for `rustAnythingWireFlush`.
fn wire_io(
    f: impl FnOnce(&mut wire::Reader, &mut wire::Writer) -> Result<(), String>,
) -> napi::Result<f64> {
    WIRE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some((input, output, len)) = guard.as_mut() else {
            return Err(napi::Error::from_reason(
                "rust-anything: the wire buffers are not registered",
            ));
        };
        let len = (len.first().copied().unwrap_or(0) as usize).min(input.len());
        let mut w = wire::Writer(SCRATCH.with(|s| std::mem::take(&mut *s.borrow_mut())));
        w.0.clear();
        let result = run(|| f(&mut wire::Reader::new(&input[..len]), &mut w));
        let keep = |w: wire::Writer| SCRATCH.with(|s| *s.borrow_mut() = w.0);
        match result {
            // A result of another shape than the TS type: JS runs the call through JSON.
            Err(e) if e.reason.starts_with(wire::MISMATCH) => {
                keep(w);
                return Ok(f64::NAN);
            }
            Err(e) => {
                keep(w);
                let mut m = wire::Writer::default();
                m.string16(&e.reason);
                // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
                let out = unsafe { output.as_mut() };
                if m.0.len() > out.len() {
                    return Err(e);
                }
                out[..m.0.len()].copy_from_slice(&m.0);
                return Ok(f64::INFINITY);
            }
            Ok(()) => {}
        }
        // SAFETY: the call is synchronous; JS does not touch `output` until it returns.
        let out = unsafe { output.as_mut() };
        let n = w.0.len();
        if n > out.len() {
            PENDING.with(|p| *p.borrow_mut() = w.0);
            return Ok(-(n as f64));
        }
        out[..n].copy_from_slice(&w.0);
        keep(w);
        Ok(n as f64)
    })
}

/// `decodeEntities` over the binary wire.
#[napi(js_name = "decodeEntitiesWire")]
pub fn decode_entities_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::decode_entities(text)?;
        w.string16(out);
        Ok(())
    })
}

/// `ttmlTime` over the binary wire.
#[napi(js_name = "ttmlTimeWire")]
pub fn ttml_time_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::ttml_time(value)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.f64(*x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_TTML_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("timeMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "words",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("syllables", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "background",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]));

/// `parseTtml` over the binary wire.
#[napi(js_name = "parseTtmlWire")]
pub fn parse_ttml_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let ttml: String = r.string16()?;
        let out = &port::parse_ttml(ttml)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_TTML_OUT.inner())?;
        }
        Ok(())
    })
}

static S_PARSE_ENHANCED_LRC_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("timeMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "words",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("syllables", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "background",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]));

/// `parseEnhancedLrc` over the binary wire.
#[napi(js_name = "parseEnhancedLrcWire")]
pub fn parse_enhanced_lrc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let lrc: String = r.string16()?;
        let out = &port::parse_enhanced_lrc(lrc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_ENHANCED_LRC_OUT.inner())?;
        }
        Ok(())
    })
}

static S_PARSE_LRC_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("timeMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "words",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("syllables", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "background",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]));

/// `parseLrc` over the binary wire.
#[napi(js_name = "parseLrcWire")]
pub fn parse_lrc_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let lrc: String = r.string16()?;
        let out = &port::parse_lrc(lrc)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_LRC_OUT.inner())?;
        }
        Ok(())
    })
}

/// `looksLikeKaraoke` over the binary wire.
#[napi(js_name = "looksLikeKaraokeWire")]
pub fn looks_like_karaoke_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::looks_like_karaoke(raw)?;
        w.bool(*out);
        Ok(())
    })
}

static S_PARSE_KARAOKE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("timeMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "words",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("syllables", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "background",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]));

/// `parseKaraoke` over the binary wire.
#[napi(js_name = "parseKaraokeWire")]
pub fn parse_karaoke_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::parse_karaoke(raw)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PARSE_KARAOKE_OUT.inner())?;
        }
        Ok(())
    })
}

/// `unwrap` over the binary wire.
#[napi(js_name = "unwrapWire")]
pub fn unwrap_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::unwrap(raw)?;
        match out {
            Some(x0) => {
                w.tag(1);
                w.string16(x0);
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PARSE_PROVIDER_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "lines",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("ttml", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `parseProvider` over the binary wire.
#[napi(js_name = "parseProviderWire")]
pub fn parse_provider_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::parse_provider(raw)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_PARSE_PROVIDER_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_PLAIN_LINES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("timeMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "words",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("syllables", wire::Schema::List(&wire::Schema::Dyn)),
        ])),
    ),
    ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
    (
        "background",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("timeMs", wire::Schema::Num),
            ("text", wire::Schema::Str16),
            ("words", wire::Schema::List(&wire::Schema::Dyn)),
            ("sungUntilMs", wire::Schema::OptJs(&wire::Schema::Num)),
            ("background", wire::Schema::Dyn),
            ("alignment", wire::Schema::Dyn),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]));

/// `plainLines` over the binary wire.
#[napi(js_name = "plainLinesWire")]
pub fn plain_lines_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let content: String = r.string16()?;
        let out = &port::plain_lines(content)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_PLAIN_LINES_OUT.inner())?;
        }
        Ok(())
    })
}
