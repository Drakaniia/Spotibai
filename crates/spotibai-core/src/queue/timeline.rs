//! The Rust port of `src/playback/queue/timeline.ts`.

#![forbid(unsafe_code)]

mod pinned;

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::{Map, Value, json};

use crate::util::js;

pub const BACK_RESTARTS_AFTER_SEC: f64 = 10.0;

static COUNTER: AtomicU64 = AtomicU64::new(0);
const BASE36: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";

fn u64_to_base36(mut n: u64) -> String {
    if n == 0 {
        return "0".to_string();
    }
    let mut buf = Vec::with_capacity(13);
    while n > 0 {
        buf.push(BASE36[(n % 36) as usize]);
        n /= 36;
    }
    buf.reverse();
    String::from_utf8(buf).expect("ASCII base36")
}

/// Exact V8 `Number.prototype.toString(36).slice(2, 6)` for `x` in `[0, 1)`.
fn random_base36_slice_2_6(x: f64) -> String {
    if x == 0.0 || !x.is_finite() {
        return String::new();
    }
    let (mut frac, mut delta) = (x, (0.5 * (x.next_up() - x)).max(f64::from_bits(1)));
    let mut digits: Vec<u8> = Vec::with_capacity(16);
    loop {
        frac *= 36.0;
        delta *= 36.0;
        let d = frac as u8;
        frac -= f64::from(d);
        if (frac > 0.5 || (frac == 0.5 && (d & 1) != 0)) && frac + delta > 1.0 {
            if d + 1 == 36 {
                let Some(pos) = digits.iter().rposition(|&c| c < 35) else {
                    return String::new();
                };
                digits[pos] += 1;
                digits[pos + 1..].fill(0);
            } else {
                digits.push(d + 1);
            }
            break;
        }
        digits.push(d);
        if frac < delta {
            break;
        }
    }
    digits
        .into_iter()
        .take(4)
        .map(|d| BASE36[usize::from(d)] as char)
        .collect()
}

fn new_entry_id() -> String {
    let now = u64_to_base36(pinned::now_ms() as u64);
    let c = u64_to_base36(COUNTER.fetch_add(1, Ordering::Relaxed));
    format!("{now}-{c}-{}", random_base36_slice_2_6(pinned::random()))
}

fn make_entry(entry_id: String, track: Value, tier: String, source: Value) -> Value {
    json!({ "entryId": entry_id, "track": track, "tier": tier, "source": source })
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

fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 {
        if a.is_sign_negative() || b.is_sign_negative() {
            -0.0
        } else {
            0.0
        }
    } else if a < b {
        a
    } else {
        b
    }
}

fn js_slice_resolve(idx: f64, len: usize) -> usize {
    let r = if idx.is_nan() || idx == 0.0 {
        0.0
    } else if idx.is_infinite() {
        idx
    } else {
        idx.trunc()
    };
    if r == f64::NEG_INFINITY {
        0
    } else if r < 0.0 {
        ((len as f64) + r).max(0.0) as usize
    } else {
        r.min(len as f64) as usize
    }
}

fn js_slice<T>(items: &[T], start: f64, end: Option<f64>) -> &[T] {
    let k = js_slice_resolve(start, items.len());
    let fin = end.map_or(items.len(), |e| js_slice_resolve(e, items.len()));
    if k >= fin { &[] } else { &items[k..fin] }
}

fn js_index<T>(items: &[T], idx: f64) -> Option<&T> {
    if idx.is_finite() && idx.fract() == 0.0 && idx >= 0.0 {
        items.get(idx as usize)
    } else {
        None
    }
}

fn js_range(from: f64, to: f64) -> Vec<f64> {
    let diff = js_max(0.0, to - from);
    if !diff.is_finite() || diff < 1.0 {
        return Vec::new();
    }
    (0..diff.trunc() as usize)
        .map(|i| from + (i as f64))
        .collect()
}

fn js_truthy(v: &Value) -> bool {
    if v.is_null() || js::is_undefined(v) {
        return false;
    }
    if let Some(b) = v.as_bool() {
        return b;
    }
    if let Some(n) = js::as_number(v) {
        return n != 0.0 && !n.is_nan();
    }
    if let Some(u) = js::string_units(v) {
        return !u.is_empty();
    }
    true
}

fn js_to_number(v: &Value) -> f64 {
    if js::is_undefined(v) {
        f64::NAN
    } else if v.is_null() {
        0.0
    } else if let Some(b) = v.as_bool() {
        if b { 1.0 } else { 0.0 }
    } else if let Some(n) = js::as_number(v) {
        n
    } else if let Some(s) = v.as_str() {
        let t = s.trim();
        if t.is_empty() {
            0.0
        } else {
            t.parse::<f64>().unwrap_or(f64::NAN)
        }
    } else {
        f64::NAN
    }
}

fn js_prop(v: &Value, key: &str) -> Result<Value, String> {
    if v.is_null() || js::is_undefined(v) {
        return Err(format!(
            "TypeError: Cannot read properties of null (reading '{key}')"
        ));
    }
    if key == "length" {
        if let Value::Array(arr) = v {
            return Ok(js::number(arr.len() as f64));
        }
        if let Some(units) = js::string_units(v) {
            return Ok(js::number(units.len() as f64));
        }
    }
    if js::as_number(v).is_some() || js::string_units(v).is_some() {
        return Ok(js::undefined());
    }
    Ok(v.as_object()
        .and_then(|m| m.get(key))
        .cloned()
        .unwrap_or_else(js::undefined))
}

fn upcoming_user_queue(timeline: &Value, current_index: f64) -> Result<Vec<Value>, String> {
    if current_index < 0.0 {
        return Ok(Vec::new());
    }
    if current_index >= js_to_number(&js_prop(timeline, "length")?) {
        return Ok(Vec::new());
    }
    match timeline {
        Value::Array(arr) => {
            let mut out = Vec::new();
            for e in js_slice(arr, current_index + 1.0, None) {
                if js_prop(e, "tier")?.as_str() == Some("user") {
                    out.push(e.clone());
                }
            }
            Ok(out)
        }
        v if js::string_units(v).is_some() => {
            Err("TypeError: timeline.slice(...).filter is not a function".into())
        }
        _ => Err("TypeError: timeline.slice is not a function".into()),
    }
}

/// Port of `asEntry` (`src/playback/queue/timeline.ts:42`).
pub fn as_entry(
    track: Value,
    tier: String,
    source: Option<Value>,
    entry_id: Option<String>,
) -> Result<Value, String> {
    Ok(make_entry(
        entry_id.unwrap_or_else(new_entry_id),
        track,
        tier,
        source.unwrap_or(Value::Null),
    ))
}

/// Port of `buildContextQueue` (`src/playback/queue/timeline.ts:57`).
pub fn build_context_queue(
    current: Value,
    current_index: f64,
    tracks: Value,
    selected_index: f64,
    source: Value,
) -> Result<Value, String> {
    if !js_truthy(&js_prop(&tracks, "length")?) {
        return Ok(json!({ "timeline": [], "startIndex": 0 }));
    }
    let kept = upcoming_user_queue(&current, current_index)?;
    let Value::Array(track_items) = tracks else {
        return Err("TypeError: tracks.map is not a function".into());
    };
    let entries: Vec<Value> = track_items
        .into_iter()
        .map(|t| make_entry(new_entry_id(), t, "context".to_string(), source.clone()))
        .collect();
    let at = js_min(js_max(selected_index, 0.0), (entries.len() - 1) as f64);
    let mut timeline = Vec::with_capacity(entries.len() + kept.len());
    timeline.extend_from_slice(js_slice(&entries, 0.0, Some(at)));
    timeline.push(
        js_index(&entries, at)
            .cloned()
            .unwrap_or_else(js::undefined),
    );
    timeline.extend(kept);
    timeline.extend_from_slice(js_slice(&entries, at + 1.0, None));
    Ok(json!({ "timeline": timeline, "startIndex": js::number(at) }))
}

/// Port of `buildOneOffQueue` (`src/playback/queue/timeline.ts:75`).
pub fn build_one_off_queue(
    current: Value,
    current_index: f64,
    track: Value,
    source: Value,
) -> Result<Vec<Value>, String> {
    // Evaluate `asEntry` before `upcomingUserQueue`, matching JS array-literal order.
    let first = make_entry(new_entry_id(), track, "context".to_string(), source);
    let mut out = vec![first];
    out.extend(upcoming_user_queue(&current, current_index)?);
    Ok(out)
}

/// Port of `userQueueInsertionIndex` (`src/playback/queue/timeline.ts:89`).
pub fn user_queue_insertion_index(
    timeline: Value,
    current_index: f64,
    is_next: bool,
) -> Result<f64, String> {
    let len_val = js_prop(&timeline, "length")?;
    if !js_truthy(&len_val) {
        return Ok(0.0);
    }
    let len = js_to_number(&len_val);
    let start = js_min(js_max(current_index + 1.0, 0.0), len);
    if is_next {
        return Ok(start);
    }
    let mut i = start;
    while i < len {
        let elem = match &timeline {
            Value::Array(arr) => js_index(arr, i).cloned().unwrap_or_else(js::undefined),
            v => js::string_units(v)
                .and_then(|u| js_index(&u, i).copied())
                .map_or_else(js::undefined, |u| js::utf16_string(&[u])),
        };
        if js_prop(&elem, "tier")?.as_str() != Some("user") {
            return Ok(i);
        }
        i += 1.0;
    }
    Ok(len)
}

struct JumpPlan {
    is_pure_seek: bool,
    order: Vec<f64>,
    new_index: f64,
    promote_target: bool,
}

fn compute_jump_order_inner(
    tiers: &[Option<&str>],
    current_index: f64,
    target_index: f64,
) -> Option<JumpPlan> {
    let n = tiers.len() as f64;
    if current_index < 0.0 || current_index >= n || target_index < 0.0 || target_index >= n {
        return None;
    }
    let identity = js_range(0.0, n);
    if target_index <= current_index {
        return Some(JumpPlan {
            is_pure_seek: true,
            order: identity,
            new_index: target_index,
            promote_target: false,
        });
    }
    let filter_range = |from: f64, to: f64, tier: &str| -> Vec<f64> {
        js_range(from, to)
            .into_iter()
            .filter(|&i| js_index(tiers, i).copied().flatten() == Some(tier))
            .collect()
    };
    let history = js_range(0.0, current_index + 1.0);
    match js_index(tiers, target_index).copied().flatten() {
        Some("context") => {
            let crossed_user = filter_range(current_index + 1.0, target_index, "user");
            if crossed_user.is_empty() {
                return Some(JumpPlan {
                    is_pure_seek: true,
                    order: identity,
                    new_index: target_index,
                    promote_target: false,
                });
            }
            let bypassed = filter_range(current_index + 1.0, target_index, "context");
            let new_index = (history.len() + bypassed.len()) as f64;
            let after = target_index + 1.0;
            let mut order = history;
            order.extend(bypassed);
            order.push(target_index);
            order.extend(crossed_user);
            for tier in ["user", "context", "autoplay"] {
                order.extend(filter_range(after, n, tier));
            }
            Some(JumpPlan {
                is_pure_seek: false,
                order,
                new_index,
                promote_target: false,
            })
        }
        Some("user") => {
            let new_index = history.len() as f64;
            let mut order = history;
            order.push(target_index);
            order.extend(filter_range(target_index + 1.0, n, "user"));
            order.extend(filter_range(current_index + 1.0, n, "context"));
            order.extend(filter_range(current_index + 1.0, n, "autoplay"));
            Some(JumpPlan {
                is_pure_seek: false,
                order,
                new_index,
                promote_target: false,
            })
        }
        Some("autoplay") => {
            let new_index = history.len() as f64;
            let mut order = history;
            order.push(target_index);
            order.extend(filter_range(current_index + 1.0, n, "user"));
            order.extend(filter_range(target_index + 1.0, n, "autoplay"));
            Some(JumpPlan {
                is_pure_seek: false,
                order,
                new_index,
                promote_target: true,
            })
        }
        _ => None,
    }
}

/// Port of `computeJumpOrder` (`src/playback/queue/timeline.ts:117`).
pub fn compute_jump_order(
    tiers: Vec<String>,
    current_index: f64,
    target_index: f64,
) -> Result<Option<Value>, String> {
    let refs: Vec<Option<&str>> = tiers.iter().map(|s| Some(s.as_str())).collect();
    Ok(
        compute_jump_order_inner(&refs, current_index, target_index).map(|p| {
            let order: Vec<Value> = p.order.into_iter().map(js::number).collect();
            json!({
                "isPureSeek": p.is_pure_seek,
                "order": order,
                "newIndex": js::number(p.new_index),
                "promoteTarget": p.promote_target,
            })
        }),
    )
}

/// Port of `applyJump` (`src/playback/queue/timeline.ts:163`).
pub fn apply_jump(
    timeline: Vec<Value>,
    current_index: f64,
    target_index: f64,
) -> Result<Option<Value>, String> {
    let tier_vals: Vec<Value> = timeline
        .iter()
        .map(|e| js_prop(e, "tier"))
        .collect::<Result<_, _>>()?;
    let refs: Vec<Option<&str>> = tier_vals.iter().map(Value::as_str).collect();
    let Some(plan) = compute_jump_order_inner(&refs, current_index, target_index) else {
        return Ok(None);
    };
    if plan.is_pure_seek {
        return Ok(Some(
            json!({ "timeline": timeline, "index": js::number(plan.new_index) }),
        ));
    }
    let target = js_index(&timeline, target_index)
        .cloned()
        .unwrap_or_else(js::undefined);
    let mut new_timeline = Vec::with_capacity(plan.order.len());
    for i in plan.order {
        let entry = js_index(&timeline, i)
            .cloned()
            .unwrap_or_else(js::undefined);
        if i != target_index || !plan.promote_target {
            new_timeline.push(entry);
            continue;
        }
        let target_source = js_prop(&target, "source")?;
        let src_field = |k: &str| {
            if target_source.is_null() || js::is_undefined(&target_source) {
                Ok(js::undefined())
            } else {
                js_prop(&target_source, k)
            }
        };
        let src_title = src_field("title")?;
        let title = if js_truthy(&src_title) {
            src_title
        } else {
            js_prop(&js_prop(&target, "track")?, "title")?
        };
        let src_type = src_field("type")?;
        let source_type = if src_type.is_null() || js::is_undefined(&src_type) {
            Value::String("queue".to_string())
        } else {
            src_type
        };
        let src_id = src_field("id")?;
        let source_id = if src_id.is_null() || js::is_undefined(&src_id) {
            Value::Null
        } else {
            src_id
        };

        let mut promoted = match entry {
            Value::Object(map) => map,
            _ => Map::new(),
        };
        promoted.insert("tier".to_string(), Value::String("context".to_string()));
        promoted.insert(
            "source".to_string(),
            json!({ "title": title, "type": source_type, "id": source_id }),
        );
        new_timeline.push(Value::Object(promoted));
    }
    Ok(Some(
        json!({ "timeline": new_timeline, "index": js::number(plan.new_index) }),
    ))
}

/// Port of `upcomingUserQueueIndices` (`src/playback/queue/timeline.ts:187`).
pub fn upcoming_user_queue_indices(
    tiers: Vec<String>,
    current_index: f64,
) -> Result<Vec<f64>, String> {
    Ok(
        js_range(js_max(current_index + 1.0, 0.0), tiers.len() as f64)
            .into_iter()
            .filter(|&i| js_index(&tiers, i).is_some_and(|t| t == "user"))
            .collect(),
    )
}

/// Port of `playedUserQueueIndices` (`src/playback/queue/timeline.ts:196`).
pub fn played_user_queue_indices(
    tiers: Vec<String>,
    current_index: f64,
) -> Result<Vec<f64>, String> {
    if current_index <= 0.0
        || current_index >= (tiers.len() as f64)
        || js_index(&tiers, current_index).is_none_or(|t| t != "context")
    {
        return Ok(Vec::new());
    }
    Ok(js_range(0.0, current_index)
        .into_iter()
        .filter(|&i| js_index(&tiers, i).is_some_and(|t| t == "user"))
        .collect())
}

/// Port of `avoidIdentityShuffle` (`src/playback/queue/timeline.ts:211`).
pub fn avoid_identity_shuffle(
    original: Vec<f64>,
    shuffled_order: Vec<f64>,
) -> Result<Vec<Value>, String> {
    let differs = shuffled_order
        .iter()
        .enumerate()
        .any(|(i, &v)| original.get(i).is_none_or(|&o| v != o));
    if original.len() <= 1 || differs {
        return Ok(shuffled_order.into_iter().map(js::number).collect());
    }
    Ok(match shuffled_order.split_first() {
        Some((&first, rest)) => rest
            .iter()
            .copied()
            .chain(std::iter::once(first))
            .map(js::number)
            .collect(),
        None => vec![js::undefined()],
    })
}

/// Port of `sectionedOrder` (`src/playback/queue/timeline.ts:245`).
pub fn sectioned_order(restored: Vec<f64>, upcoming: Vec<String>) -> Result<Vec<f64>, String> {
    let upcoming = &upcoming;
    Ok(["user", "context", "autoplay"]
        .into_iter()
        .flat_map(|tier| {
            restored
                .iter()
                .copied()
                .filter(move |&i| js_index(upcoming, i).is_some_and(|t| t == tier))
        })
        .collect())
}

/// Port of `autoplaySectionStart` (`src/playback/queue/timeline.ts:254`).
pub fn autoplay_section_start(tiers: Vec<String>, current_index: f64) -> Result<f64, String> {
    let n = tiers.len() as f64;
    let mut i = js_min(js_max(current_index + 1.0, 0.0), n);
    while i < n {
        if js_index(&tiers, i).is_some_and(|t| t == "autoplay") {
            return Ok(i);
        }
        i += 1.0;
    }
    Ok(n)
}
