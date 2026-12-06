//! JS bindings for `src/playback/queue/builder.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `artistLine`.
#[napi(js_name = "artistLine")]
pub fn artist_line(track: String) -> napi::Result<String> {
    run(move || {
        let track = crate::js::from_json(&track)?;
        let out = port::artist_line(track)?;
        crate::js::to_json(&out)
    })
}

/// `normalisedTitle`.
#[napi(js_name = "normalisedTitle")]
pub fn normalised_title(raw: String) -> napi::Result<String> {
    run(move || {
        let out = port::normalised_title(raw)?;
        Ok(out)
    })
}

/// `artistSet`.
#[napi(js_name = "artistSet")]
pub fn artist_set(raw: String) -> napi::Result<String> {
    run(move || {
        let out = port::artist_set(raw)?;
        crate::js::to_json(&out)
    })
}

/// `isSameRecording`.
#[napi(js_name = "isSameRecording")]
pub fn is_same_recording(a: String, b: String) -> napi::Result<bool> {
    run(move || {
        let a = crate::js::from_json(&a)?;
        let b = crate::js::from_json(&b)?;
        let out = port::is_same_recording(a, b)?;
        Ok(out)
    })
}

/// `extendStation`.
#[napi(js_name = "extendStation")]
pub fn extend_station(existing: String, candidates: String, limit: f64) -> napi::Result<String> {
    run(move || {
        let existing = crate::js::from_json(&existing)?;
        let candidates = crate::js::from_json(&candidates)?;
        let out = port::extend_station(existing, candidates, limit)?;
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

static S_ARTIST_LINE_0: wire::Schema = wire::Schema::Dyn;
static S_ARTIST_LINE_OUT: wire::Schema = wire::Schema::Dyn;

/// `artistLine` over the binary wire.
#[napi(js_name = "artistLineWire")]
pub fn artist_line_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let track: serde_json::Value = wire::read_value(r, &S_ARTIST_LINE_0)?;
        let out = &port::artist_line(track)?;
        wire::write_value(w, out, &S_ARTIST_LINE_OUT)?;
        Ok(())
    })
}

/// `normalisedTitle` over the binary wire.
#[napi(js_name = "normalisedTitleWire")]
pub fn normalised_title_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::normalised_title(raw)?;
        w.string16(out);
        Ok(())
    })
}

static S_ARTIST_SET_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Str16);

/// `artistSet` over the binary wire.
#[napi(js_name = "artistSetWire")]
pub fn artist_set_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: String = r.string16()?;
        let out = &port::artist_set(raw)?;
        wire::write_value(w, out, &S_ARTIST_SET_OUT)?;
        Ok(())
    })
}

static S_IS_SAME_RECORDING_0: wire::Schema = wire::Schema::Dyn;
static S_IS_SAME_RECORDING_1: wire::Schema = wire::Schema::Dyn;

/// `isSameRecording` over the binary wire.
#[napi(js_name = "isSameRecordingWire")]
pub fn is_same_recording_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let a: serde_json::Value = wire::read_value(r, &S_IS_SAME_RECORDING_0)?;
        let b: serde_json::Value = wire::read_value(r, &S_IS_SAME_RECORDING_1)?;
        let out = &port::is_same_recording(a, b)?;
        w.bool(*out);
        Ok(())
    })
}

static S_EXTEND_STATION_0: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);
static S_EXTEND_STATION_1: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("track", wire::Schema::Dyn),
    ("isVideo", wire::Schema::Bool),
]));
static S_EXTEND_STATION_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `extendStation` over the binary wire.
#[napi(js_name = "extendStationWire")]
pub fn extend_station_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let existing: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_EXTEND_STATION_0.inner()))?;
        let candidates: Vec<serde_json::Value> =
            r.list(|r| wire::read_value(r, S_EXTEND_STATION_1.inner()))?;
        let limit: f64 = r.f64()?;
        let out = &port::extend_station(existing, candidates, limit)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_EXTEND_STATION_OUT.inner())?;
        }
        Ok(())
    })
}
