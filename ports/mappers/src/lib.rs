//! JS bindings for `src/data/music/mappers.ts`: generated from the signatures in `port.rs` by rust-anything.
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

/// `clean`.
#[napi(js_name = "clean")]
pub fn clean(value: String) -> napi::Result<String> {
    run(move || {
        let out = port::clean(value)?;
        Ok(out)
    })
}

/// `mapResponsiveItem`.
#[napi(js_name = "mapResponsiveItem")]
pub fn map_responsive_item(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::map_responsive_item(node)?;
        crate::js::to_json(&out)
    })
}

/// `mapTwoRowItem`.
#[napi(js_name = "mapTwoRowItem")]
pub fn map_two_row_item(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::map_two_row_item(node)?;
        crate::js::to_json(&out)
    })
}

/// `mapItem`.
#[napi(js_name = "mapItem")]
pub fn map_item(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::map_item(node)?;
        crate::js::to_json(&out)
    })
}

/// `mapTrack`.
#[napi(js_name = "mapTrack")]
pub fn map_track(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::map_track(node)?;
        crate::js::to_json(&out)
    })
}

/// `mapShelf`.
#[napi(js_name = "mapShelf")]
pub fn map_shelf(node: String) -> napi::Result<String> {
    run(move || {
        let node = crate::js::from_json(&node)?;
        let out = port::map_shelf(node)?;
        crate::js::to_json(&out)
    })
}

/// `mapShelves`.
#[napi(js_name = "mapShelves")]
pub fn map_shelves(sections: String) -> napi::Result<String> {
    run(move || {
        let sections = crate::js::from_json(&sections)?;
        let out = port::map_shelves(sections)?;
        crate::js::to_json(&out)
    })
}

/// `mapHome`.
#[napi(js_name = "mapHome")]
pub fn map_home(feed: String) -> napi::Result<String> {
    run(move || {
        let feed = crate::js::from_json(&feed)?;
        let out = port::map_home(feed)?;
        crate::js::to_json(&out)
    })
}

/// `mapAlbum`.
#[napi(js_name = "mapAlbum")]
pub fn map_album(id: String, album: String) -> napi::Result<String> {
    run(move || {
        let album = crate::js::from_json(&album)?;
        let out = port::map_album(id, album)?;
        crate::js::to_json(&out)
    })
}

/// `mapPlaylist`.
#[napi(js_name = "mapPlaylist")]
pub fn map_playlist(id: String, playlist: String) -> napi::Result<String> {
    run(move || {
        let playlist = crate::js::from_json(&playlist)?;
        let out = port::map_playlist(id, playlist)?;
        crate::js::to_json(&out)
    })
}

/// `mapPlaylistTracks`.
#[napi(js_name = "mapPlaylistTracks")]
pub fn map_playlist_tracks(items: String) -> napi::Result<String> {
    run(move || {
        let items = crate::js::from_json(&items)?;
        let out = port::map_playlist_tracks(items)?;
        crate::js::to_json(&out)
    })
}

/// `mapArtist`.
#[napi(js_name = "mapArtist")]
pub fn map_artist(id: String, artist: String) -> napi::Result<String> {
    run(move || {
        let artist = crate::js::from_json(&artist)?;
        let out = port::map_artist(id, artist)?;
        crate::js::to_json(&out)
    })
}

/// `mapSearch`.
#[napi(js_name = "mapSearch")]
pub fn map_search(search: String) -> napi::Result<String> {
    run(move || {
        let search = crate::js::from_json(&search)?;
        let out = port::map_search(search)?;
        crate::js::to_json(&out)
    })
}

/// `mapSuggestions`.
#[napi(js_name = "mapSuggestions")]
pub fn map_suggestions(sections: String) -> napi::Result<String> {
    run(move || {
        let sections = crate::js::from_json(&sections)?;
        let out = port::map_suggestions(sections)?;
        crate::js::to_json(&out)
    })
}

/// `argbToCss`.
#[napi(js_name = "argbToCss")]
pub fn argb_to_css(argb: f64) -> napi::Result<String> {
    run(move || {
        let out = port::argb_to_css(argb)?;
        Ok(out)
    })
}

/// `mapCategories`.
#[napi(js_name = "mapCategories")]
pub fn map_categories(raw: String) -> napi::Result<String> {
    run(move || {
        let raw = crate::js::from_json(&raw)?;
        let out = port::map_categories(raw)?;
        crate::js::to_json(&out)
    })
}

/// `mapBrowse`.
#[napi(js_name = "mapBrowse")]
pub fn map_browse(page: String, fallback_title: String) -> napi::Result<String> {
    run(move || {
        let page = crate::js::from_json(&page)?;
        let out = port::map_browse(page, fallback_title)?;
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

/// `clean` over the binary wire.
#[napi(js_name = "cleanWire")]
pub fn clean_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let value: String = r.string16()?;
        let out = &port::clean(value)?;
        w.string16(out);
        Ok(())
    })
}

static S_MAP_RESPONSIVE_ITEM_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_RESPONSIVE_ITEM_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("id", wire::Schema::Str16),
    ("title", wire::Schema::Str16),
    ("subtitle", wire::Schema::Str16),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "album",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("wide", wire::Schema::Bool),
    ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
    ("explicit", wire::Schema::Bool),
]));

/// `mapResponsiveItem` over the binary wire.
#[napi(js_name = "mapResponsiveItemWire")]
pub fn map_responsive_item_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Value = wire::read_value(r, &S_MAP_RESPONSIVE_ITEM_0)?;
        let out = &port::map_responsive_item(node)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_RESPONSIVE_ITEM_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_MAP_TWO_ROW_ITEM_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_TWO_ROW_ITEM_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("id", wire::Schema::Str16),
    ("title", wire::Schema::Str16),
    ("subtitle", wire::Schema::Str16),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "album",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("wide", wire::Schema::Bool),
    ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
    ("explicit", wire::Schema::Bool),
]));

/// `mapTwoRowItem` over the binary wire.
#[napi(js_name = "mapTwoRowItemWire")]
pub fn map_two_row_item_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Value = wire::read_value(r, &S_MAP_TWO_ROW_ITEM_0)?;
        let out = &port::map_two_row_item(node)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_TWO_ROW_ITEM_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_MAP_ITEM_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_ITEM_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("kind", wire::Schema::Str16),
    ("id", wire::Schema::Str16),
    ("title", wire::Schema::Str16),
    ("subtitle", wire::Schema::Str16),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "album",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("wide", wire::Schema::Bool),
    ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
    ("explicit", wire::Schema::Bool),
]));

/// `mapItem` over the binary wire.
#[napi(js_name = "mapItemWire")]
pub fn map_item_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Value = wire::read_value(r, &S_MAP_ITEM_0)?;
        let out = &port::map_item(node)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_ITEM_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_MAP_TRACK_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_TRACK_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("videoId", wire::Schema::Str16),
    ("title", wire::Schema::Str16),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "album",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
    ("explicit", wire::Schema::Bool),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("index", wire::Schema::OptJs(&wire::Schema::Num)),
    ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `mapTrack` over the binary wire.
#[napi(js_name = "mapTrackWire")]
pub fn map_track_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Value = wire::read_value(r, &S_MAP_TRACK_0)?;
        let out = &port::map_track(node)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_TRACK_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_MAP_SHELF_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_SHELF_OUT: wire::Schema = wire::Schema::OptJs(&wire::Schema::Obj(&[
    ("title", wire::Schema::Str16),
    ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("layout", wire::Schema::Str16),
    (
        "items",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Dyn),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "seeAll",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("browseId", wire::Schema::Str16),
            ("params", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]));

/// `mapShelf` over the binary wire.
#[napi(js_name = "mapShelfWire")]
pub fn map_shelf_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let node: Value = wire::read_value(r, &S_MAP_SHELF_0)?;
        let out = &port::map_shelf(node)?;
        match out {
            Some(x0) => {
                w.tag(1);
                wire::write_value(w, x0, S_MAP_SHELF_OUT.inner())?;
            }
            None => w.tag(2),
        }
        Ok(())
    })
}

static S_MAP_SHELVES_0: wire::Schema = wire::Schema::OptJs(&wire::Schema::List(&wire::Schema::Dyn));
static S_MAP_SHELVES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("title", wire::Schema::Str16),
    ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("layout", wire::Schema::Str16),
    (
        "items",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Dyn),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "seeAll",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("browseId", wire::Schema::Str16),
            ("params", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]));

/// `mapShelves` over the binary wire.
#[napi(js_name = "mapShelvesWire")]
pub fn map_shelves_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sections: Option<Vec<Value>> =
            r.opt_js(|r| r.list(|r| wire::read_value(r, S_MAP_SHELVES_0.inner().inner())))?;
        let out = &port::map_shelves(sections)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_MAP_SHELVES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MAP_HOME_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_HOME_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("title", wire::Schema::Str16),
    ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("layout", wire::Schema::Str16),
    (
        "items",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Dyn),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "seeAll",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("browseId", wire::Schema::Str16),
            ("params", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]));

/// `mapHome` over the binary wire.
#[napi(js_name = "mapHomeWire")]
pub fn map_home_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let feed: Value = wire::read_value(r, &S_MAP_HOME_0)?;
        let out = &port::map_home(feed)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_MAP_HOME_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MAP_ALBUM_1: wire::Schema = wire::Schema::Dyn;
static S_MAP_ALBUM_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    (
        "tracks",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("videoId", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("index", wire::Schema::OptJs(&wire::Schema::Num)),
            ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("playlistId", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "more",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("title", wire::Schema::Str16),
            ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("layout", wire::Schema::Str16),
            ("items", wire::Schema::List(&wire::Schema::Dyn)),
            ("seeAll", wire::Schema::Dyn),
        ])),
    ),
]);

/// `mapAlbum` over the binary wire.
#[napi(js_name = "mapAlbumWire")]
pub fn map_album_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let id: String = r.string16()?;
        let album: Value = wire::read_value(r, &S_MAP_ALBUM_1)?;
        let out = &port::map_album(id, album)?;
        wire::write_value(w, out, &S_MAP_ALBUM_OUT)?;
        Ok(())
    })
}

static S_MAP_PLAYLIST_1: wire::Schema = wire::Schema::Dyn;
static S_MAP_PLAYLIST_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    (
        "tracks",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("videoId", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("index", wire::Schema::OptJs(&wire::Schema::Num)),
            ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]);

/// `mapPlaylist` over the binary wire.
#[napi(js_name = "mapPlaylistWire")]
pub fn map_playlist_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let id: String = r.string16()?;
        let playlist: Value = wire::read_value(r, &S_MAP_PLAYLIST_1)?;
        let out = &port::map_playlist(id, playlist)?;
        wire::write_value(w, out, &S_MAP_PLAYLIST_OUT)?;
        Ok(())
    })
}

static S_MAP_PLAYLIST_TRACKS_0: wire::Schema = wire::Schema::List(&wire::Schema::Dyn);
static S_MAP_PLAYLIST_TRACKS_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("videoId", wire::Schema::Str16),
    ("title", wire::Schema::Str16),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "album",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("name", wire::Schema::Str16),
            ("id", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
    ("explicit", wire::Schema::Bool),
    ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("index", wire::Schema::OptJs(&wire::Schema::Num)),
    ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
]));

/// `mapPlaylistTracks` over the binary wire.
#[napi(js_name = "mapPlaylistTracksWire")]
pub fn map_playlist_tracks_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let items: Vec<Value> = r.list(|r| wire::read_value(r, S_MAP_PLAYLIST_TRACKS_0.inner()))?;
        let out = &port::map_playlist_tracks(items)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_MAP_PLAYLIST_TRACKS_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MAP_ARTIST_1: wire::Schema = wire::Schema::Dyn;
static S_MAP_ARTIST_OUT: wire::Schema = wire::Schema::Obj(&[
    ("id", wire::Schema::Str16),
    ("name", wire::Schema::Str16),
    ("description", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("heroImage", wire::Schema::OptJs(&wire::Schema::Str16)),
    ("audience", wire::Schema::OptJs(&wire::Schema::Str16)),
    (
        "subscription",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("channelId", wire::Schema::Str16),
            ("subscribed", wire::Schema::Bool),
        ])),
    ),
    (
        "topSongs",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("videoId", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("index", wire::Schema::OptJs(&wire::Schema::Num)),
            ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "topSongsSeeAll",
        wire::Schema::OptJs(&wire::Schema::Obj(&[
            ("browseId", wire::Schema::Str16),
            ("params", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
    (
        "shelves",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("title", wire::Schema::Str16),
            ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("layout", wire::Schema::Str16),
            ("items", wire::Schema::List(&wire::Schema::Dyn)),
            ("seeAll", wire::Schema::Dyn),
        ])),
    ),
]);

/// `mapArtist` over the binary wire.
#[napi(js_name = "mapArtistWire")]
pub fn map_artist_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let id: String = r.string16()?;
        let artist: Value = wire::read_value(r, &S_MAP_ARTIST_1)?;
        let out = &port::map_artist(id, artist)?;
        wire::write_value(w, out, &S_MAP_ARTIST_OUT)?;
        Ok(())
    })
}

static S_MAP_SEARCH_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_SEARCH_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "top",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "songs",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "artists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "albums",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "playlists",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "videos",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
]);

/// `mapSearch` over the binary wire.
#[napi(js_name = "mapSearchWire")]
pub fn map_search_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let search: Value = wire::read_value(r, &S_MAP_SEARCH_0)?;
        let out = &port::map_search(search)?;
        wire::write_value(w, out, &S_MAP_SEARCH_OUT)?;
        Ok(())
    })
}

static S_MAP_SUGGESTIONS_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_SUGGESTIONS_OUT: wire::Schema = wire::Schema::Obj(&[
    (
        "queries",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("text", wire::Schema::Str16),
            ("typed", wire::Schema::Str16),
            ("rest", wire::Schema::Str16),
        ])),
    ),
    (
        "items",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
]);

/// `mapSuggestions` over the binary wire.
#[napi(js_name = "mapSuggestionsWire")]
pub fn map_suggestions_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let sections: Value = wire::read_value(r, &S_MAP_SUGGESTIONS_0)?;
        let out = &port::map_suggestions(sections)?;
        wire::write_value(w, out, &S_MAP_SUGGESTIONS_OUT)?;
        Ok(())
    })
}

/// `argbToCss` over the binary wire.
#[napi(js_name = "argbToCssWire")]
pub fn argb_to_css_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let argb: f64 = r.f64()?;
        let out = &port::argb_to_css(argb)?;
        w.string16(out);
        Ok(())
    })
}

static S_MAP_CATEGORIES_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_CATEGORIES_OUT: wire::Schema = wire::Schema::List(&wire::Schema::Obj(&[
    ("title", wire::Schema::Str16),
    (
        "categories",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("title", wire::Schema::Str16),
            ("color", wire::Schema::Str16),
            ("link", wire::Schema::Dyn),
        ])),
    ),
]));

/// `mapCategories` over the binary wire.
#[napi(js_name = "mapCategoriesWire")]
pub fn map_categories_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let raw: Value = wire::read_value(r, &S_MAP_CATEGORIES_0)?;
        let out = &port::map_categories(raw)?;
        w.tag(1);
        w.count(out.len());
        for x0 in out.iter() {
            wire::write_value(w, x0, S_MAP_CATEGORIES_OUT.inner())?;
        }
        Ok(())
    })
}

static S_MAP_BROWSE_0: wire::Schema = wire::Schema::Dyn;
static S_MAP_BROWSE_OUT: wire::Schema = wire::Schema::Obj(&[
    ("title", wire::Schema::Str16),
    (
        "shelves",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("title", wire::Schema::Str16),
            ("strapline", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("layout", wire::Schema::Str16),
            ("items", wire::Schema::List(&wire::Schema::Dyn)),
            ("seeAll", wire::Schema::Dyn),
        ])),
    ),
    (
        "grid",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("kind", wire::Schema::Str16),
            ("id", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("subtitle", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("wide", wire::Schema::Bool),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
        ])),
    ),
    (
        "tracks",
        wire::Schema::List(&wire::Schema::Obj(&[
            ("videoId", wire::Schema::Str16),
            ("title", wire::Schema::Str16),
            ("artists", wire::Schema::List(&wire::Schema::Dyn)),
            ("album", wire::Schema::Dyn),
            ("durationSec", wire::Schema::OptJs(&wire::Schema::Num)),
            ("explicit", wire::Schema::Bool),
            ("thumbnail", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("index", wire::Schema::OptJs(&wire::Schema::Num)),
            ("plays", wire::Schema::OptJs(&wire::Schema::Str16)),
            ("unavailable", wire::Schema::OptJs(&wire::Schema::Str16)),
        ])),
    ),
]);

/// `mapBrowse` over the binary wire.
#[napi(js_name = "mapBrowseWire")]
pub fn map_browse_wire() -> napi::Result<f64> {
    wire_io(|r, w| {
        let page: Value = wire::read_value(r, &S_MAP_BROWSE_0)?;
        let fallback_title: String = r.string16()?;
        let out = &port::map_browse(page, fallback_title)?;
        wire::write_value(w, out, &S_MAP_BROWSE_OUT)?;
        Ok(())
    })
}
