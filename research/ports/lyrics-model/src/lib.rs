//! JS bindings for `src/lyrics/model.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `line`.
#[napi(js_name = "line")]
pub fn line(time_ms: f64, text: String, extra: String) -> napi::Result<String> {
    run(move || {
        let extra = crate::js::from_json(&extra)?;
        let out = port::line(time_ms, text, extra)?;
        crate::js::to_json(&out)
    })
}

/// `isGap`.
#[napi(js_name = "isGap")]
pub fn is_gap(l: String) -> napi::Result<String> {
    run(move || {
        let l = crate::js::from_json(&l)?;
        let out = port::is_gap(l)?;
        crate::js::to_json(&out)
    })
}

/// `isWordSynced`.
#[napi(js_name = "isWordSynced")]
pub fn is_word_synced(l: String) -> napi::Result<String> {
    run(move || {
        let l = crate::js::from_json(&l)?;
        let out = port::is_word_synced(l)?;
        crate::js::to_json(&out)
    })
}

/// `hasKnownEnd`.
#[napi(js_name = "hasKnownEnd")]
pub fn has_known_end(l: String) -> napi::Result<String> {
    run(move || {
        let l = crate::js::from_json(&l)?;
        let out = port::has_known_end(l)?;
        crate::js::to_json(&out)
    })
}

/// `endMs`.
#[napi(js_name = "endMs")]
pub fn end_ms(l: String) -> napi::Result<f64> {
    run(move || {
        let l = crate::js::from_json(&l)?;
        let out = port::end_ms(l)?;
        Ok(out)
    })
}

/// `normalizedSyllables`.
#[napi(js_name = "normalizedSyllables")]
pub fn normalized_syllables(parts: String, length: f64) -> napi::Result<String> {
    run(move || {
        let parts = crate::js::from_json(&parts)?;
        let out = port::normalized_syllables(parts, length)?;
        crate::js::to_json(&out)
    })
}

/// `wordsFromRuns`.
#[napi(js_name = "wordsFromRuns")]
pub fn words_from_runs(runs: String, spacing_is_explicit: Option<bool>) -> napi::Result<String> {
    run(move || {
        let runs = crate::js::from_json(&runs)?;
        let out = port::words_from_runs(runs, spacing_is_explicit)?;
        crate::js::to_json(&out)
    })
}

/// `withInstrumentalGaps`.
#[napi(js_name = "withInstrumentalGaps")]
pub fn with_instrumental_gaps(lines: String) -> napi::Result<String> {
    run(move || {
        let lines = crate::js::from_json(&lines)?;
        let out = port::with_instrumental_gaps(lines)?;
        crate::js::to_json(&out)
    })
}

/// `withBackgroundVocals`.
#[napi(js_name = "withBackgroundVocals")]
pub fn with_background_vocals(lines: String) -> napi::Result<String> {
    run(move || {
        let lines = crate::js::from_json(&lines)?;
        let out = port::with_background_vocals(lines)?;
        crate::js::to_json(&out)
    })
}

/// `lineAlignments`.
#[napi(js_name = "lineAlignments")]
pub fn line_alignments(singers: String, types: String) -> napi::Result<Vec<String>> {
    run(move || {
        let singers = crate::js::from_json(&singers)?;
        let types = crate::js::from_json(&types)?;
        let out = port::line_alignments(singers, types)?;
        Ok(out)
    })
}

/// `isSectionHeader`.
#[napi(js_name = "isSectionHeader")]
pub fn is_section_header(text: String) -> napi::Result<bool> {
    run(move || {
        let out = port::is_section_header(text)?;
        Ok(out)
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

static S_LINE_OUT: wire::Schema = wire::Schema::Obj(&[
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
            ("alignment", wire::Schema::Str16),
        ])),
    ),
    ("alignment", wire::Schema::Str16),
]);

/// `line` over the binary wire.
#[napi(js_name = "lineWire")]
pub fn line_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let time_ms: f64 = r.f64()?;
        let text: String = r.string16()?;
        let extra: Option<Value> = wire::read_dyn_opt(r)?;
        let out = &port::line(time_ms, text, extra)?;
        wire::write_value(w, out, &S_LINE_OUT)?;
        Ok(())
    })
}

static S_IS_GAP_0: wire::Schema = wire::Schema::Dyn;
static S_IS_GAP_OUT: wire::Schema = wire::Schema::Dyn;

/// `isGap` over the binary wire.
#[napi(js_name = "isGapWire")]
pub fn is_gap_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let l: Value = wire::read_value(r, &S_IS_GAP_0)?;
        let out = &port::is_gap(l)?;
        wire::write_value(w, out, &S_IS_GAP_OUT)?;
        Ok(())
    })
}

static S_IS_WORD_SYNCED_0: wire::Schema = wire::Schema::Dyn;
static S_IS_WORD_SYNCED_OUT: wire::Schema = wire::Schema::Dyn;

/// `isWordSynced` over the binary wire.
#[napi(js_name = "isWordSyncedWire")]
pub fn is_word_synced_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let l: Value = wire::read_value(r, &S_IS_WORD_SYNCED_0)?;
        let out = &port::is_word_synced(l)?;
        wire::write_value(w, out, &S_IS_WORD_SYNCED_OUT)?;
        Ok(())
    })
}

static S_HAS_KNOWN_END_0: wire::Schema = wire::Schema::Dyn;
static S_HAS_KNOWN_END_OUT: wire::Schema = wire::Schema::Dyn;

/// `hasKnownEnd` over the binary wire.
#[napi(js_name = "hasKnownEndWire")]
pub fn has_known_end_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let l: Value = wire::read_value(r, &S_HAS_KNOWN_END_0)?;
        let out = &port::has_known_end(l)?;
        wire::write_value(w, out, &S_HAS_KNOWN_END_OUT)?;
        Ok(())
    })
}

static S_END_MS_0: wire::Schema = wire::Schema::Dyn;

/// `endMs` over the binary wire.
#[napi(js_name = "endMsWire")]
pub fn end_ms_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let l: Value = wire::read_value(r, &S_END_MS_0)?;
        let out = &port::end_ms(l)?;
        w.f64(*out);
        Ok(())
    })
}

static S_NORMALIZED_SYLLABLES_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("startMs", wire::Schema::Num),
    ("endMs", wire::Schema::Num),
    ("startChar", wire::Schema::Num),
    ("endChar", wire::Schema::Num),
]));
static S_NORMALIZED_SYLLABLES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("startMs", wire::Schema::Num),
    ("endMs", wire::Schema::Num),
    ("startChar", wire::Schema::Num),
    ("endChar", wire::Schema::Num),
]));

/// `normalizedSyllables` over the binary wire.
#[napi(js_name = "normalizedSyllablesWire")]
pub fn normalized_syllables_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let parts: Vec<Value> =
            r.list(|r| wire::read_value(r, S_NORMALIZED_SYLLABLES_0.inner()))?;
        let length: f64 = r.f64()?;
        let out = &port::normalized_syllables(parts, length)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_NORMALIZED_SYLLABLES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_WORDS_FROM_RUNS_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("startMs", wire::Schema::Num),
    ("endMs", wire::Schema::Num),
    ("raw", wire::Schema::Str16),
]));
static S_WORDS_FROM_RUNS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("startMs", wire::Schema::Num),
    ("endMs", wire::Schema::Num),
    ("text", wire::Schema::Str16),
    (
        "syllables",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("startMs", wire::Schema::Num),
            ("endMs", wire::Schema::Num),
            ("startChar", wire::Schema::Num),
            ("endChar", wire::Schema::Num),
        ])),
    ),
]));

/// `wordsFromRuns` over the binary wire.
#[napi(js_name = "wordsFromRunsWire")]
pub fn words_from_runs_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let runs: Vec<Value> = r.list(|r| wire::read_value(r, S_WORDS_FROM_RUNS_0.inner()))?;
        let spacing_is_explicit: Option<bool> = r.opt_js(|r| r.bool())?;
        let out = &port::words_from_runs(runs, spacing_is_explicit)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_WORDS_FROM_RUNS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_WITH_INSTRUMENTAL_GAPS_0: wire::Schema = wire::Schema::Dyn;
static S_WITH_INSTRUMENTAL_GAPS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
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

/// `withInstrumentalGaps` over the binary wire.
#[napi(js_name = "withInstrumentalGapsWire")]
pub fn with_instrumental_gaps_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let lines: Value = wire::read_value(r, &S_WITH_INSTRUMENTAL_GAPS_0)?;
        let out = &port::with_instrumental_gaps(lines)?;
        wire::write_value(w, out, &S_WITH_INSTRUMENTAL_GAPS_OUT)?;
        Ok(())
    })
}

static S_WITH_BACKGROUND_VOCALS_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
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
static S_WITH_BACKGROUND_VOCALS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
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

/// `withBackgroundVocals` over the binary wire.
#[napi(js_name = "withBackgroundVocalsWire")]
pub fn with_background_vocals_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let lines: Vec<Value> =
            r.list(|r| wire::read_value(r, S_WITH_BACKGROUND_VOCALS_0.inner()))?;
        let out = &port::with_background_vocals(lines)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_WITH_BACKGROUND_VOCALS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_LINE_ALIGNMENTS_1: wire::Schema = wire::Schema::Dyn;

/// `lineAlignments` over the binary wire.
#[napi(js_name = "lineAlignmentsWire")]
pub fn line_alignments_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let singers: Vec<Option<String>> = r.list(|r| r.opt_js(|r| r.string16()))?;
        let types: Value = wire::read_value(r, &S_LINE_ALIGNMENTS_1)?;
        let out = &port::line_alignments(singers, types)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.string16(x0);
        }
        Ok(())
    })
}

/// `isSectionHeader` over the binary wire.
#[napi(js_name = "isSectionHeaderWire")]
pub fn is_section_header_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let text: String = r.string16()?;
        let out = &port::is_section_header(text)?;
        w.bool(*out);
        Ok(())
    })
}
