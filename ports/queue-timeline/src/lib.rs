//! JS bindings for `src/playback/queue/timeline.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `asEntry`.
#[napi(js_name = "asEntry")]
pub fn as_entry(
    track: String,
    tier: String,
    source: String,
    entry_id: Option<String>,
) -> napi::Result<String> {
    run(move || {
        let track = crate::js::from_json(&track)?;
        let source = crate::js::from_json(&source)?;
        let out = port::as_entry(track, tier, source, entry_id)?;
        crate::js::to_json(&out)
    })
}

/// `buildContextQueue`.
#[napi(js_name = "buildContextQueue")]
pub fn build_context_queue(
    current: String,
    current_index: f64,
    tracks: String,
    selected_index: f64,
    source: String,
) -> napi::Result<String> {
    run(move || {
        let current = crate::js::from_json(&current)?;
        let tracks = crate::js::from_json(&tracks)?;
        let source = crate::js::from_json(&source)?;
        let out =
            port::build_context_queue(current, current_index, tracks, selected_index, source)?;
        crate::js::to_json(&out)
    })
}

/// `buildOneOffQueue`.
#[napi(js_name = "buildOneOffQueue")]
pub fn build_one_off_queue(
    current: String,
    current_index: f64,
    track: String,
    source: String,
) -> napi::Result<String> {
    run(move || {
        let current = crate::js::from_json(&current)?;
        let track = crate::js::from_json(&track)?;
        let source = crate::js::from_json(&source)?;
        let out = port::build_one_off_queue(current, current_index, track, source)?;
        crate::js::to_json(&out)
    })
}

/// `userQueueInsertionIndex`.
#[napi(js_name = "userQueueInsertionIndex")]
pub fn user_queue_insertion_index(
    timeline: String,
    current_index: f64,
    is_next: bool,
) -> napi::Result<f64> {
    run(move || {
        let timeline = crate::js::from_json(&timeline)?;
        let out = port::user_queue_insertion_index(timeline, current_index, is_next)?;
        Ok(out)
    })
}

/// `computeJumpOrder`.
#[napi(js_name = "computeJumpOrder")]
pub fn compute_jump_order(
    tiers: Vec<String>,
    current_index: f64,
    target_index: f64,
) -> napi::Result<String> {
    run(move || {
        let out = port::compute_jump_order(tiers, current_index, target_index)?;
        crate::js::to_json(&out)
    })
}

/// `applyJump`.
#[napi(js_name = "applyJump")]
pub fn apply_jump(timeline: String, current_index: f64, target_index: f64) -> napi::Result<String> {
    run(move || {
        let timeline = crate::js::from_json(&timeline)?;
        let out = port::apply_jump(timeline, current_index, target_index)?;
        crate::js::to_json(&out)
    })
}

/// `upcomingUserQueueIndices`.
#[napi(js_name = "upcomingUserQueueIndices")]
pub fn upcoming_user_queue_indices(
    tiers: Vec<String>,
    current_index: f64,
) -> napi::Result<Vec<f64>> {
    run(move || {
        let out = port::upcoming_user_queue_indices(tiers, current_index)?;
        Ok(out)
    })
}

/// `playedUserQueueIndices`.
#[napi(js_name = "playedUserQueueIndices")]
pub fn played_user_queue_indices(tiers: Vec<String>, current_index: f64) -> napi::Result<Vec<f64>> {
    run(move || {
        let out = port::played_user_queue_indices(tiers, current_index)?;
        Ok(out)
    })
}

/// `avoidIdentityShuffle`.
#[napi(js_name = "avoidIdentityShuffle")]
pub fn avoid_identity_shuffle(
    original: Vec<f64>,
    shuffled_order: Vec<f64>,
) -> napi::Result<String> {
    run(move || {
        let out = port::avoid_identity_shuffle(original, shuffled_order)?;
        crate::js::to_json(&out)
    })
}

/// `sectionedOrder`.
#[napi(js_name = "sectionedOrder")]
pub fn sectioned_order(restored: Vec<f64>, upcoming: Vec<String>) -> napi::Result<Vec<f64>> {
    run(move || {
        let out = port::sectioned_order(restored, upcoming)?;
        Ok(out)
    })
}

/// `autoplaySectionStart`.
#[napi(js_name = "autoplaySectionStart")]
pub fn autoplay_section_start(tiers: Vec<String>, current_index: f64) -> napi::Result<f64> {
    run(move || {
        let out = port::autoplay_section_start(tiers, current_index)?;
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

static S_AS_ENTRY_0: wire::Schema = wire::Schema::Dyn;
static S_AS_ENTRY_OUT: wire::Schema = wire::Schema::Dyn;

/// `asEntry` over the binary wire.
#[napi(js_name = "asEntryWire")]
pub fn as_entry_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let track: Value = wire::read_value(r, &S_AS_ENTRY_0)?;
        let tier: String = r.string16()?;
        let source: Option<Value> = wire::read_dyn_opt(r)?;
        let entry_id: Option<String> = r.opt_js(|r| r.string16())?;
        let out = &port::as_entry(track, tier, source, entry_id)?;
        wire::write_value(w, out, &S_AS_ENTRY_OUT)?;
        Ok(())
    })
}

static S_BUILD_CONTEXT_QUEUE_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_CONTEXT_QUEUE_2: wire::Schema = wire::Schema::Dyn;
static S_BUILD_CONTEXT_QUEUE_4: wire::Schema = wire::Schema::Dyn;
static S_BUILD_CONTEXT_QUEUE_OUT: wire::Schema = wire::Schema::Dyn;

/// `buildContextQueue` over the binary wire.
#[napi(js_name = "buildContextQueueWire")]
pub fn build_context_queue_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let current: Value = wire::read_value(r, &S_BUILD_CONTEXT_QUEUE_0)?;
        let current_index: f64 = r.f64()?;
        let tracks: Value = wire::read_value(r, &S_BUILD_CONTEXT_QUEUE_2)?;
        let selected_index: f64 = r.f64()?;
        let source: Value = wire::read_value(r, &S_BUILD_CONTEXT_QUEUE_4)?;
        let out =
            &port::build_context_queue(current, current_index, tracks, selected_index, source)?;
        wire::write_value(w, out, &S_BUILD_CONTEXT_QUEUE_OUT)?;
        Ok(())
    })
}

static S_BUILD_ONE_OFF_QUEUE_0: wire::Schema = wire::Schema::Dyn;
static S_BUILD_ONE_OFF_QUEUE_2: wire::Schema = wire::Schema::Dyn;
static S_BUILD_ONE_OFF_QUEUE_3: wire::Schema = wire::Schema::Dyn;
static S_BUILD_ONE_OFF_QUEUE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);

/// `buildOneOffQueue` over the binary wire.
#[napi(js_name = "buildOneOffQueueWire")]
pub fn build_one_off_queue_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let current: Value = wire::read_value(r, &S_BUILD_ONE_OFF_QUEUE_0)?;
        let current_index: f64 = r.f64()?;
        let track: Value = wire::read_value(r, &S_BUILD_ONE_OFF_QUEUE_2)?;
        let source: Value = wire::read_value(r, &S_BUILD_ONE_OFF_QUEUE_3)?;
        let out = &port::build_one_off_queue(current, current_index, track, source)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_BUILD_ONE_OFF_QUEUE_OUT.inner())?;
        }
        Ok(())
    })
}

static S_USER_QUEUE_INSERTION_INDEX_0: wire::Schema = wire::Schema::Dyn;

/// `userQueueInsertionIndex` over the binary wire.
#[napi(js_name = "userQueueInsertionIndexWire")]
pub fn user_queue_insertion_index_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let timeline: Value = wire::read_value(r, &S_USER_QUEUE_INSERTION_INDEX_0)?;
        let current_index: f64 = r.f64()?;
        let is_next: bool = r.bool()?;
        let out = &port::user_queue_insertion_index(timeline, current_index, is_next)?;
        w.f64(*out);
        Ok(())
    })
}

static S_COMPUTE_JUMP_ORDER_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("isPureSeek", wire::Schema::Bool),
    ("order", wire::Schema::List(&wire::Schema::Num)),
    ("newIndex", wire::Schema::Num),
    ("promoteTarget", wire::Schema::Bool),
]));

/// `computeJumpOrder` over the binary wire.
#[napi(js_name = "computeJumpOrderWire")]
pub fn compute_jump_order_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tiers: Vec<String> = r.list(|r| r.string16())?;
        let current_index: f64 = r.f64()?;
        let target_index: f64 = r.f64()?;
        let out = &port::compute_jump_order(tiers, current_index, target_index)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_COMPUTE_JUMP_ORDER_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_APPLY_JUMP_0: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("entryId", wire::Schema::Str16),
    ("track", wire::Schema::Dyn),
    ("tier", wire::Schema::Str16),
    (
        "source",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("title", wire::Schema::Str16),
            ("type", wire::Schema::Dyn),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]));
static S_APPLY_JUMP_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    (
        "timeline",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("entryId", wire::Schema::Str16),
            ("track", wire::Schema::Dyn),
            ("tier", wire::Schema::Str16),
            ("source", wire::Schema::Dyn),
        ])),
    ),
    ("index", wire::Schema::Num),
]));

/// `applyJump` over the binary wire.
#[napi(js_name = "applyJumpWire")]
pub fn apply_jump_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let timeline: Vec<Value> = r.list(|r| wire::read_value(r, S_APPLY_JUMP_0.inner()))?;
        let current_index: f64 = r.f64()?;
        let target_index: f64 = r.f64()?;
        let out = &port::apply_jump(timeline, current_index, target_index)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_APPLY_JUMP_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

/// `upcomingUserQueueIndices` over the binary wire.
#[napi(js_name = "upcomingUserQueueIndicesWire")]
pub fn upcoming_user_queue_indices_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tiers: Vec<String> = r.list(|r| r.string16())?;
        let current_index: f64 = r.f64()?;
        let out = &port::upcoming_user_queue_indices(tiers, current_index)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.f64(*x0);
        }
        Ok(())
    })
}

/// `playedUserQueueIndices` over the binary wire.
#[napi(js_name = "playedUserQueueIndicesWire")]
pub fn played_user_queue_indices_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tiers: Vec<String> = r.list(|r| r.string16())?;
        let current_index: f64 = r.f64()?;
        let out = &port::played_user_queue_indices(tiers, current_index)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.f64(*x0);
        }
        Ok(())
    })
}

static S_AVOID_IDENTITY_SHUFFLE_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Num);

/// `avoidIdentityShuffle` over the binary wire.
#[napi(js_name = "avoidIdentityShuffleWire")]
pub fn avoid_identity_shuffle_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let original: Vec<f64> = r.list(|r| r.f64())?;
        let shuffled_order: Vec<f64> = r.list(|r| r.f64())?;
        let out = &port::avoid_identity_shuffle(original, shuffled_order)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_AVOID_IDENTITY_SHUFFLE_OUT.inner())?;
        }
        Ok(())
    })
}

/// `sectionedOrder` over the binary wire.
#[napi(js_name = "sectionedOrderWire")]
pub fn sectioned_order_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let restored: Vec<f64> = r.list(|r| r.f64())?;
        let upcoming: Vec<String> = r.list(|r| r.string16())?;
        let out = &port::sectioned_order(restored, upcoming)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            w.f64(*x0);
        }
        Ok(())
    })
}

/// `autoplaySectionStart` over the binary wire.
#[napi(js_name = "autoplaySectionStartWire")]
pub fn autoplay_section_start_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let tiers: Vec<String> = r.list(|r| r.string16())?;
        let current_index: f64 = r.f64()?;
        let out = &port::autoplay_section_start(tiers, current_index)?;
        w.f64(*out);
        Ok(())
    })
}
