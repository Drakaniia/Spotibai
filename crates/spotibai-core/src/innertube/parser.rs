// Modified 2026-12-05 for Spotibai.

use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::catalog::types::{
    AccountProfile, AlbumPage, AlbumRef, ArtistPage, ArtistRef, BrowseLink, BrowsePage, Category,
    CategoryGroup, HeaderInfo, HomePage, ItemKind, LibraryToggle, MusicItem, PlaylistPage,
    SearchResults, Shelf, ShelfLayout, SubscriptionInfo, SuggestionQuery, Suggestions, Track,
};

static DURATION_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\d+:\d{2}(?::\d{2})?$").unwrap());
static YEAR_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d{4}$").unwrap());
static TALLY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)^[\d.,]+\s*[KMB]?\s+(?:plays|views|likes|songs|tracks|subscribers|hours?|minutes?|seconds?)\b.*",
    )
    .unwrap()
});
static VIDEO_WORD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bvideos?\b").unwrap());
static OBJ_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\u{FFFC}").unwrap());

const TYPE_WORDS: &[&str] = &[
    "song", "video", "album", "single", "ep", "artist", "playlist", "podcast", "episode",
];
const RELEASE_WORDS: &[&str] = &["album", "single", "ep"];
const HEADER_RENDERERS: &[&str] = &[
    "musicResponsiveHeaderRenderer",
    "musicDetailHeaderRenderer",
    "musicEditablePlaylistDetailHeaderRenderer",
];

fn clean(value: &str) -> String {
    OBJ_RE.replace_all(value, "").trim().to_string()
}

fn runs_text(val: Option<&Value>) -> String {
    let Some(v) = val else { return String::new() };
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        let joined: String = runs
            .iter()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .collect();
        return clean(&joined);
    }
    if let Some(simple) = v.get("simpleText").and_then(Value::as_str) {
        return clean(simple);
    }
    if let Some(content) = v.get("content").and_then(Value::as_str) {
        return clean(content);
    }
    String::new()
}

fn collect_renderers<'a>(root: &'a Value, name: &str, out: &mut Vec<&'a Value>) {
    match root {
        Value::Object(map) => {
            if let Some(hit) = map.get(name) {
                if hit.is_object() {
                    out.push(hit);
                }
            }
            for v in map.values() {
                collect_renderers(v, name, out);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                collect_renderers(v, name, out);
            }
        }
        _ => {}
    }
}

fn thumbnails_array(val: Option<&Value>) -> Option<&Vec<Value>> {
    let v = val?;
    v.pointer("/musicThumbnailRenderer/thumbnail/thumbnails")
        .or_else(|| v.pointer("/croppedSquareThumbnailRenderer/thumbnail/thumbnails"))
        .or_else(|| v.pointer("/thumbnail/thumbnails"))
        .or_else(|| v.get("thumbnails"))
        .and_then(Value::as_array)
}

fn best_thumb_from(thumbs: Option<&Vec<Value>>) -> Option<String> {
    let arr = thumbs?;
    arr.iter()
        .filter_map(|t| {
            let url = t.get("url")?.as_str()?;
            let w = t.get("width").and_then(Value::as_u64).unwrap_or(0);
            Some((w, url))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, u)| u.to_string())
        .or_else(|| arr.last()?.get("url")?.as_str().map(ToOwned::to_owned))
}

fn is_wide_thumbs(thumbs: Option<&Vec<Value>>) -> bool {
    let Some(last) = thumbs.and_then(|a| a.last()) else {
        return false;
    };
    let w = last.get("width").and_then(Value::as_f64).unwrap_or(0.0);
    let h = last.get("height").and_then(Value::as_f64).unwrap_or(0.0);
    w > 0.0 && h > 0.0 && w > h * 1.2
}

fn has_explicit_badge(val: Option<&Value>) -> bool {
    let Some(v) = val else { return false };
    match v {
        Value::String(s) => s == "MUSIC_EXPLICIT_BADGE",
        Value::Array(arr) => arr.iter().any(|x| has_explicit_badge(Some(x))),
        Value::Object(map) => map.values().any(|x| has_explicit_badge(Some(x))),
        _ => false,
    }
}

fn parse_duration_sec(text: &str) -> Option<u32> {
    if !DURATION_RE.is_match(text) {
        return None;
    }
    let parts: Vec<u32> = text.split(':').filter_map(|p| p.parse().ok()).collect();
    match parts.as_slice() {
        [m, s] => Some(m * 60 + s),
        [h, m, s] => Some(h * 3600 + m * 60 + s),
        _ => None,
    }
}

fn browse_link(endpoint: Option<&Value>) -> Option<BrowseLink> {
    let ep = endpoint?.get("browseEndpoint").or(endpoint)?;
    let browse_id = ep.get("browseId")?.as_str()?.to_string();
    let params = ep.get("params").and_then(Value::as_str).map(ToOwned::to_owned);
    Some(BrowseLink { browse_id, params })
}

fn page_type_of(endpoint: Option<&Value>) -> &str {
    endpoint
        .and_then(|ep| ep.get("browseEndpoint").or(Some(ep)))
        .and_then(|ep| {
            ep.pointer(
                "/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType",
            )
        })
        .and_then(Value::as_str)
        .unwrap_or("")
}

fn kind_from_page_type(page_type: &str, id: &str) -> ItemKind {
    if page_type.contains("ALBUM") || id.starts_with("MPREb_") {
        ItemKind::Album
    } else if page_type.contains("ARTIST") || id.starts_with("UC") {
        ItemKind::Artist
    } else if page_type.contains("PLAYLIST") || id.starts_with("VL") || id.starts_with("PL") {
        ItemKind::Playlist
    } else if page_type.contains("PODCAST") {
        ItemKind::Podcast
    } else {
        ItemKind::Unknown
    }
}

fn argb_to_css(argb: i64) -> String {
    let u = argb as u32;
    let r = (u >> 16) & 0xff;
    let g = (u >> 8) & 0xff;
    let b = u & 0xff;
    format!("rgb({r}, {g}, {b})")
}

#[derive(Default, Clone)]
struct ExtractedCredits {
    artists: Vec<ArtistRef>,
    album: Option<AlbumRef>,
}

fn extract_credits_from_runs(runs: &[Value]) -> ExtractedCredits {
    let mut out = ExtractedCredits::default();
    let mut seen_artists = HashSet::new();
    for run in runs {
        let Some(name) = run.get("text").and_then(Value::as_str) else {
            continue;
        };
        let name = clean(name);
        if name.is_empty() {
            continue;
        }
        let Some(browse) = run.pointer("/navigationEndpoint/browseEndpoint") else {
            continue;
        };
        let Some(id) = browse.get("browseId").and_then(Value::as_str) else {
            continue;
        };
        let pt = page_type_of(Some(browse));
        if pt.contains("ARTIST") || id.starts_with("UC") {
            if seen_artists.insert(id.to_string()) {
                out.artists.push(ArtistRef {
                    name,
                    id: Some(id.to_string()),
                });
            }
        } else if (pt.contains("ALBUM") || id.starts_with("MPREb_")) && out.album.is_none() {
            out.album = Some(AlbumRef {
                name,
                id: Some(id.to_string()),
            });
        }
    }
    out
}

fn fallback_artist_from_subtitle(subtitle: &str) -> Option<String> {
    subtitle
        .split(" • ")
        .map(str::trim)
        .find(|p| {
            !p.is_empty()
                && !TYPE_WORDS.contains(&p.to_ascii_lowercase().as_str())
                && !DURATION_RE.is_match(p)
                && !TALLY_RE.is_match(p)
                && !YEAR_RE.is_match(p)
        })
        .map(ToOwned::to_owned)
}

fn find_video_id(renderer: &Value) -> Option<String> {
    renderer
        .pointer("/playlistItemData/videoId")
        .or_else(|| {
            renderer.pointer(
                "/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId",
            )
        })
        .or_else(|| {
            renderer.pointer(
                "/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId",
            )
        })
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

fn parse_responsive_track(renderer: &Value, fallback: &ExtractedCredits, default_thumb: Option<&str>) -> Option<Track> {
    let video_id = find_video_id(renderer)?;
    let cols = renderer.get("flexColumns").and_then(Value::as_array)?;
    let title = runs_text(
        cols.first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    );
    if title.is_empty() {
        return None;
    }

    let mut all_runs = Vec::new();
    for col in cols {
        if let Some(runs) = col
            .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
            .and_then(Value::as_array)
        {
            all_runs.extend(runs.iter().cloned());
        }
    }
    let mut credits = extract_credits_from_runs(&all_runs);

    let subtitle = runs_text(
        cols.get(1)
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    );
    let parts: Vec<&str> = subtitle.split(" • ").map(str::trim).filter(|s| !s.is_empty()).collect();

    if credits.artists.is_empty() {
        if let Some(name) = fallback_artist_from_subtitle(&subtitle) {
            credits.artists.push(ArtistRef { name, id: None });
        } else if !fallback.artists.is_empty() {
            credits.artists = fallback.artists.clone();
        }
    }
    if credits.album.is_none() {
        credits.album = fallback.album.clone();
    }

    let mut duration_sec = parts.last().and_then(|p| parse_duration_sec(p));
    if duration_sec.is_none() {
        if let Some(fixed) = renderer.get("fixedColumns").and_then(Value::as_array) {
            for col in fixed {
                let txt = runs_text(col.pointer("/musicResponsiveListItemFixedColumnRenderer/text"));
                if let Some(sec) = parse_duration_sec(&txt) {
                    duration_sec = Some(sec);
                    break;
                }
            }
        }
    }

    let plays = cols
        .iter()
        .skip(1)
        .map(|c| runs_text(c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")))
        .find(|t| {
            let lower = t.to_ascii_lowercase();
            lower.ends_with("plays") || lower.ends_with("views")
        });

    let index = runs_text(renderer.get("index")).parse::<u32>().ok();
    let thumb = best_thumb_from(thumbnails_array(renderer.get("thumbnail")))
        .or_else(|| default_thumb.map(ToOwned::to_owned));

    let set_video_id = renderer
        .pointer("/playlistItemData/playlistSetVideoId")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    Some(Track {
        video_id,
        title,
        artists: credits.artists,
        album: credits.album,
        duration_sec,
        explicit: has_explicit_badge(renderer.get("badges")),
        thumbnail: thumb,
        index,
        plays,
        set_video_id,
        source: None,
    })
}

fn parse_responsive_music_item(renderer: &Value, fallback: &ExtractedCredits) -> Option<MusicItem> {
    let cols = renderer.get("flexColumns").and_then(Value::as_array)?;
    let title = runs_text(
        cols.first()
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    );
    if title.is_empty() {
        return None;
    }
    let subtitle = runs_text(
        cols.get(1)
            .and_then(|c| c.pointer("/musicResponsiveListItemFlexColumnRenderer/text")),
    );
    let thumbs = thumbnails_array(renderer.get("thumbnail"));
    let thumbnail = best_thumb_from(thumbs);
    let wide = is_wide_thumbs(thumbs);
    let explicit = has_explicit_badge(renderer.get("badges"));

    if let Some(browse) = renderer.pointer("/navigationEndpoint/browseEndpoint") {
        if let Some(raw_id) = browse.get("browseId").and_then(Value::as_str) {
            let id = raw_id.strip_prefix("MPLA").unwrap_or(raw_id).to_string();
            let pt = page_type_of(Some(browse));
            let kind = kind_from_page_type(pt, &id);
            let mut all_runs = Vec::new();
            for col in cols.iter().skip(1) {
                if let Some(runs) = col
                    .pointer("/musicResponsiveListItemFlexColumnRenderer/text/runs")
                    .and_then(Value::as_array)
                {
                    all_runs.extend(runs.iter().cloned());
                }
            }
            let credits = extract_credits_from_runs(&all_runs);
            return Some(MusicItem {
                kind,
                id,
                title,
                subtitle,
                artists: credits.artists,
                album: None,
                thumbnail,
                wide,
                duration_sec: None,
                explicit,
            });
        }
    }

    let track = parse_responsive_track(renderer, fallback, None)?;
    let parts: Vec<String> = subtitle
        .split(" • ")
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let is_video = parts.iter().any(|p| p == "video") || wide;
    Some(MusicItem {
        kind: if is_video { ItemKind::Video } else { ItemKind::Song },
        id: track.video_id,
        title: track.title,
        subtitle,
        artists: track.artists,
        album: track.album,
        thumbnail: track.thumbnail,
        wide: is_video,
        duration_sec: track.duration_sec,
        explicit: track.explicit,
    })
}

fn parse_two_row_item(renderer: &Value) -> Option<MusicItem> {
    let title = runs_text(renderer.get("title"));
    if title.is_empty() {
        return None;
    }
    let subtitle = runs_text(renderer.get("subtitle"));
    let nav = renderer.get("navigationEndpoint");
    let browse = nav.and_then(|n| n.get("browseEndpoint"));
    let raw_browse_id = browse.and_then(|b| b.get("browseId")).and_then(Value::as_str);
    let watch_vid = nav
        .and_then(|n| n.pointer("/watchEndpoint/videoId"))
        .and_then(Value::as_str)
        .or_else(|| raw_browse_id.and_then(|b| b.strip_prefix("MPED")));
    let browse_id = raw_browse_id.filter(|b| !b.starts_with("MPED"));

    let thumbs = thumbnails_array(renderer.get("thumbnailRenderer"));
    let thumbnail = best_thumb_from(thumbs);
    let wide = is_wide_thumbs(thumbs);
    let explicit = has_explicit_badge(renderer.get("subtitleBadges"));

    let subtitle_runs = renderer
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut credits = extract_credits_from_runs(&subtitle_runs);

    if let Some(bid) = browse_id {
        let pt = page_type_of(browse);
        let kind = kind_from_page_type(pt, bid);
        if kind == ItemKind::Unknown
            && (VIDEO_WORD_RE.is_match(&title) || VIDEO_WORD_RE.is_match(&subtitle))
        {
            return None;
        }
        return Some(MusicItem {
            kind,
            id: bid.to_string(),
            title,
            subtitle,
            artists: credits.artists,
            album: None,
            thumbnail,
            wide,
            duration_sec: None,
            explicit,
        });
    }

    let video_id = watch_vid?;
    if credits.artists.is_empty() {
        if let Some(name) = fallback_artist_from_subtitle(&subtitle) {
            credits.artists.push(ArtistRef { name, id: None });
        }
    }
    Some(MusicItem {
        kind: if wide { ItemKind::Video } else { ItemKind::Song },
        id: video_id.to_string(),
        title,
        subtitle,
        artists: credits.artists,
        album: credits.album,
        thumbnail,
        wide,
        duration_sec: None,
        explicit,
    })
}

fn layout_for(items: &[MusicItem], from_list: bool) -> ShelfLayout {
    if items.is_empty() {
        return ShelfLayout::Square;
    }
    if from_list && matches!(items[0].kind, ItemKind::Song | ItemKind::Video) {
        return ShelfLayout::Tracks;
    }
    if items.iter().all(|i| i.kind == ItemKind::Artist) {
        return ShelfLayout::Circle;
    }
    let wide_count = items.iter().filter(|i| i.wide).count();
    if wide_count * 2 > items.len() {
        return ShelfLayout::Video;
    }
    ShelfLayout::Square
}

fn parse_carousel_shelf(carousel: &Value) -> Option<Shelf> {
    let header = carousel.pointer("/header/musicCarouselShelfBasicHeaderRenderer");
    let title = runs_text(header.and_then(|h| h.get("title")));
    let strapline_raw = runs_text(header.and_then(|h| h.get("strapline")));
    let strapline = (!strapline_raw.is_empty()).then_some(strapline_raw);
    if VIDEO_WORD_RE.is_match(&title) {
        return None;
    }

    let contents = carousel.get("contents").and_then(Value::as_array)?;
    let mut from_list = false;
    let mut items = Vec::new();
    let empty_credits = ExtractedCredits::default();

    for entry in contents {
        if let Some(two) = entry.get("musicTwoRowItemRenderer") {
            if let Some(item) = parse_two_row_item(two) {
                items.push(item);
            }
        } else if let Some(row) = entry.get("musicResponsiveListItemRenderer") {
            if items.is_empty() {
                from_list = true;
            }
            if let Some(item) = parse_responsive_music_item(row, &empty_credits) {
                items.push(item);
            }
        }
    }
    if items.is_empty() {
        return None;
    }

    let see_all = header
        .and_then(|h| {
            h.pointer("/moreContentButton/buttonRenderer/navigationEndpoint")
                .or_else(|| {
                    h.pointer(
                        "/moreContentButton/musicMoreContentButtonRenderer/navigationEndpoint",
                    )
                })
                .or_else(|| h.pointer("/title/runs/0/navigationEndpoint"))
        })
        .and_then(|ep| browse_link(Some(ep)));

    let layout = layout_for(&items, from_list);
    Some(Shelf {
        title: if title.is_empty() { "For you".into() } else { title },
        strapline,
        layout,
        items,
        see_all,
    })
}

fn parse_plain_shelf(shelf: &Value) -> Option<Shelf> {
    let title = runs_text(shelf.get("title"));
    if VIDEO_WORD_RE.is_match(&title) {
        return None;
    }
    let contents = shelf.get("contents").and_then(Value::as_array)?;
    let empty_credits = ExtractedCredits::default();
    let items: Vec<MusicItem> = contents
        .iter()
        .filter_map(|e| e.get("musicResponsiveListItemRenderer"))
        .filter_map(|r| parse_responsive_music_item(r, &empty_credits))
        .collect();
    if items.is_empty() {
        return None;
    }
    let see_all = shelf
        .pointer("/bottomEndpoint")
        .or_else(|| shelf.pointer("/title/runs/0/navigationEndpoint"))
        .and_then(|ep| browse_link(Some(ep)));
    let layout = layout_for(&items, true);
    Some(Shelf {
        title: if title.is_empty() { "For you".into() } else { title },
        strapline: None,
        layout,
        items,
        see_all,
    })
}

fn section_list_continuation(resp: &Value) -> Option<String> {
    let list = resp
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer")
        .or_else(|| resp.pointer("/continuationContents/sectionListContinuation"))?;
    list.pointer("/continuations/0/nextContinuationData/continuation")
        .or_else(|| {
            list.get("contents")
                .and_then(Value::as_array)
                .and_then(|a| a.last())
                .and_then(|l| l.pointer("/continuationItemRenderer/continuationEndpoint/continuationCommand/token"))
        })
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
}

pub fn parse_home(resp: &Value) -> HomePage {
    let sections = resp
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .or_else(|| resp.pointer("/continuationContents/sectionListContinuation/contents"))
        .and_then(Value::as_array);

    let mut shelves = Vec::new();
    if let Some(sections) = sections {
        for section in sections {
            if let Some(c) = section.get("musicCarouselShelfRenderer") {
                if let Some(s) = parse_carousel_shelf(c) {
                    shelves.push(s);
                }
            } else if let Some(m) = section.get("musicShelfRenderer") {
                if let Some(s) = parse_plain_shelf(m) {
                    shelves.push(s);
                }
            }
        }
    }

    HomePage {
        shelves,
        continuation: section_list_continuation(resp),
    }
}

pub fn parse_mood_and_genres(resp: &Value) -> Vec<CategoryGroup> {
    let mut grids = Vec::new();
    collect_renderers(resp, "gridRenderer", &mut grids);

    let mut groups = Vec::new();
    for grid in grids {
        let title = runs_text(grid.pointer("/header/gridHeaderRenderer/title"));
        let Some(items) = grid.get("items").and_then(Value::as_array) else {
            continue;
        };
        let mut categories = Vec::new();
        for entry in items {
            let Some(btn) = entry.get("musicNavigationButtonRenderer") else {
                continue;
            };
            let ep = btn
                .pointer("/clickCommand/browseEndpoint")
                .or_else(|| btn.pointer("/navigationEndpoint/browseEndpoint"));
            let Some(link) = browse_link(ep) else { continue };
            let label = runs_text(btn.get("buttonText"));
            if label.is_empty() {
                continue;
            }
            let argb = btn
                .pointer("/solid/leftStripeColor")
                .and_then(Value::as_i64)
                .unwrap_or(0xff444444u32 as i64);
            categories.push(Category {
                title: label,
                color: argb_to_css(argb),
                link,
            });
        }
        if !categories.is_empty() {
            groups.push(CategoryGroup { title, categories });
        }
    }
    groups
}

fn find_header(resp: &Value) -> Option<&Value> {
    for name in HEADER_RENDERERS {
        let mut found = Vec::new();
        collect_renderers(resp, name, &mut found);
        if let Some(h) = found.first() {
            if let Some(inner) = h.pointer("/header/musicDetailHeaderRenderer") {
                return Some(inner);
            }
            if let Some(inner) = h.pointer("/header/musicResponsiveHeaderRenderer") {
                return Some(inner);
            }
            return Some(h);
        }
    }
    None
}

fn parse_description(resp: &Value) -> Option<String> {
    let mut shelves = Vec::new();
    collect_renderers(resp, "musicDescriptionShelfRenderer", &mut shelves);
    if let Some(s) = shelves.first() {
        let text = runs_text(s.get("description"));
        if !text.is_empty() {
            return Some(text);
        }
    }
    if let Some(h) = find_header(resp) {
        let text = runs_text(h.get("description"));
        if !text.is_empty() {
            return Some(text);
        }
    }
    let mut immersive = Vec::new();
    collect_renderers(resp, "musicImmersiveHeaderRenderer", &mut immersive);
    if let Some(h) = immersive.first() {
        let text = runs_text(h.get("description"));
        if !text.is_empty() {
            return Some(text);
        }
    }
    None
}

fn parse_header_info(resp: &Value) -> (HeaderInfo, ExtractedCredits) {
    let Some(h) = find_header(resp) else {
        return (
            HeaderInfo {
                title: String::new(),
                subtitle: String::new(),
                meta: String::new(),
                description: parse_description(resp),
                thumbnail: None,
                artists: Vec::new(),
                explicit: false,
                library: None,
            },
            ExtractedCredits::default(),
        );
    };

    let title = runs_text(h.get("title"));
    let strapline = runs_text(h.get("straplineTextOne"));
    let raw_sub = runs_text(h.get("subtitle"));
    let subtitle = if !strapline.is_empty() && !raw_sub.is_empty() && strapline != raw_sub {
        format!("{strapline} • {raw_sub}")
    } else if !raw_sub.is_empty() {
        raw_sub.clone()
    } else {
        strapline.clone()
    };
    let meta = runs_text(h.get("secondSubtitle"));

    let mut runs = Vec::new();
    for key in ["straplineTextOne", "subtitle"] {
        if let Some(arr) = h.pointer(&format!("/{key}/runs")).and_then(Value::as_array) {
            runs.extend(arr.iter().cloned());
        }
    }
    let mut credits = extract_credits_from_runs(&runs);
    if credits.artists.is_empty() {
        if let Some(name) = fallback_artist_from_subtitle(&strapline)
            .or_else(|| fallback_artist_from_subtitle(&raw_sub))
        {
            credits.artists.push(ArtistRef { name, id: None });
        }
    }

    let mut thumb_renderers = Vec::new();
    collect_renderers(h, "musicThumbnailRenderer", &mut thumb_renderers);
    let thumbnail = thumb_renderers
        .first()
        .and_then(|r| best_thumb_from(thumbnails_array(Some(r))))
        .or_else(|| best_thumb_from(thumbnails_array(h.get("thumbnail"))));

    let explicit = has_explicit_badge(h.get("subtitleBadge"));
    let library = h.get("buttons").and_then(Value::as_array).and_then(|btns| {
        btns.iter().find_map(|b| {
            let tb = b.get("toggleButtonRenderer")?;
            let pid = tb
                .pointer("/defaultServiceEndpoint/likeEndpoint/target/playlistId")
                .or_else(|| tb.pointer("/toggledServiceEndpoint/likeEndpoint/target/playlistId"))
                .and_then(Value::as_str)?;
            Some(LibraryToggle {
                playlist_id: pid.to_string(),
                saved: tb.get("isToggled").and_then(Value::as_bool).unwrap_or(false),
            })
        })
    });

    // Only apply release credit to album tracks when the header looks like a release.
    let is_release = subtitle
        .split(" • ")
        .any(|p| RELEASE_WORDS.contains(&p.trim().to_ascii_lowercase().as_str()));
    let fallback_credits = if is_release {
        ExtractedCredits {
            artists: credits.artists.clone(),
            album: (!title.is_empty()).then(|| AlbumRef {
                name: title.clone(),
                id: None,
            }),
        }
    } else {
        ExtractedCredits::default()
    };

    (
        HeaderInfo {
            title,
            subtitle,
            meta,
            description: parse_description(resp),
            thumbnail,
            artists: credits.artists,
            explicit,
            library,
        },
        fallback_credits,
    )
}

pub fn parse_album(id: &str, resp: &Value) -> AlbumPage {
    let (header, mut fallback) = parse_header_info(resp);
    if let Some(ref mut alb) = fallback.album {
        alb.id = Some(id.to_string());
    }

    let mut rows = Vec::new();
    // Collect tracks from the main shelf first (avoid pulling "more" carousels as album tracks).
    let primary_shelf = resp
        .pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents/0/musicShelfRenderer")
        .or_else(|| resp.pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicShelfRenderer"));
    if let Some(shelf) = primary_shelf {
        collect_renderers(shelf, "musicResponsiveListItemRenderer", &mut rows);
    } else {
        collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
    }

    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for (idx, r) in rows.iter().enumerate() {
        if let Some(mut t) = parse_responsive_track(r, &fallback, header.thumbnail.as_deref()) {
            if seen.insert(t.video_id.clone()) {
                if t.index.is_none() {
                    t.index = Some((idx + 1) as u32);
                }
                tracks.push(t);
            }
        }
    }

    let mut carousels = Vec::new();
    collect_renderers(resp, "musicCarouselShelfRenderer", &mut carousels);
    let more = carousels.into_iter().filter_map(parse_carousel_shelf).collect();

    let playlist_id = resp
        .pointer("/microformat/microformatDataRenderer/urlCanonical")
        .and_then(Value::as_str)
        .and_then(|u| url::Url::parse(u).ok())
        .and_then(|u| u.query_pairs().find(|(k, _)| k == "list").map(|(_, v)| v.into_owned()))
        .or_else(|| {
            find_header(resp).and_then(|h| {
                h.pointer("/buttons/0/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId")
                    .or_else(|| h.pointer("/buttons/1/musicPlayButtonRenderer/playNavigationEndpoint/watchPlaylistEndpoint/playlistId"))
                    .and_then(Value::as_str)
                    .map(ToOwned::to_owned)
            })
        });

    AlbumPage {
        id: id.to_string(),
        header,
        tracks,
        playlist_id,
        more,
    }
}

pub fn parse_playlist(id: &str, resp: &Value) -> PlaylistPage {
    let (header, _) = parse_header_info(resp);
    let empty = ExtractedCredits::default();

    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for r in rows {
        if let Some(t) = parse_responsive_track(r, &empty, None) {
            if seen.insert(t.video_id.clone()) {
                tracks.push(t);
            }
        }
    }

    let continuation = resp
        .pointer("/contents/twoColumnBrowseResultsRenderer/secondaryContents/sectionListRenderer/contents/0/musicPlaylistShelfRenderer/continuations/0/nextContinuationData/continuation")
        .or_else(|| resp.pointer("/continuationContents/musicPlaylistShelfContinuation/continuations/0/nextContinuationData/continuation"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    PlaylistPage {
        id: id.to_string(),
        header,
        tracks,
        continuation,
        is_local: false,
    }
}

pub(super) fn parse_editable_playlist_rows(
    resp: &Value,
    first: bool,
) -> Option<(Vec<Track>, Option<String>)> {
    let mut shelves = Vec::new();
    if first {
        collect_renderers(resp, "musicEditablePlaylistDetailHeaderRenderer", &mut shelves);
        if shelves.is_empty() {
            return None;
        }
        shelves.clear();
        collect_renderers(resp, "musicPlaylistShelfRenderer", &mut shelves);
        if shelves.is_empty() {
            return Some((Vec::new(), None));
        }
    } else {
        collect_renderers(resp, "musicPlaylistShelfContinuation", &mut shelves);
        if shelves.is_empty() {
            collect_renderers(resp, "appendContinuationItemsAction", &mut shelves);
        }
    }
    let shelf = *shelves.first()?;
    let mut rows = Vec::new();
    collect_renderers(shelf, "musicResponsiveListItemRenderer", &mut rows);
    let empty = ExtractedCredits::default();
    let tracks = rows.into_iter().map(|row| {
        let track = parse_responsive_track(row, &empty, None)?;
        track.set_video_id.as_ref().filter(|id| !id.is_empty())?;
        Some(track)
    }).collect::<Option<Vec<_>>>()?;
    Some((tracks, continuation_token(shelf)))
}

pub fn parse_artist(id: &str, resp: &Value) -> ArtistPage {
    let header = resp
        .pointer("/header/musicImmersiveHeaderRenderer")
        .or_else(|| resp.pointer("/header/musicVisualHeaderRenderer"))
        .or_else(|| find_header(resp));

    let name = runs_text(header.and_then(|h| h.get("title")));
    let hero_image = best_thumb_from(thumbnails_array(header.and_then(|h| h.get("thumbnail"))));
    let sub_btn = header.and_then(|h| h.pointer("/subscriptionButton/subscribeButtonRenderer"));
    let audience = header
        .and_then(|h| h.get("monthlyListenerCount"))
        .map(|v| runs_text(Some(v)))
        .filter(|s| !s.is_empty())
        .or_else(|| {
            sub_btn
                .and_then(|b| b.get("longSubscriberCountText").or_else(|| b.get("subscriberCountText")))
                .map(|v| runs_text(Some(v)))
                .filter(|s| !s.is_empty())
        });
    let subscription = sub_btn
        .and_then(|b| b.get("channelId").and_then(Value::as_str))
        .map(|cid| SubscriptionInfo {
            channel_id: cid.to_string(),
            subscribed: sub_btn
                .and_then(|b| b.get("subscribed"))
                .and_then(Value::as_bool)
                .unwrap_or(false),
        });

    let fallback = ExtractedCredits {
        artists: if name.is_empty() {
            Vec::new()
        } else {
            vec![ArtistRef {
                name: name.clone(),
                id: Some(id.to_string()),
            }]
        },
        album: None,
    };

    let sections = resp
        .pointer("/contents/singleColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array);

    let mut top_songs = Vec::new();
    let mut top_songs_see_all = None;
    let mut shelves = Vec::new();

    if let Some(sections) = sections {
        for section in sections {
            if let Some(shelf) = section.get("musicShelfRenderer") {
                if let Some(rows) = shelf.get("contents").and_then(Value::as_array) {
                    for r in rows {
                        if let Some(row) = r.get("musicResponsiveListItemRenderer") {
                            if let Some(t) = parse_responsive_track(row, &fallback, None) {
                                top_songs.push(t);
                            }
                        }
                    }
                }
                if top_songs_see_all.is_none() {
                    top_songs_see_all = shelf
                        .pointer("/bottomEndpoint")
                        .or_else(|| shelf.pointer("/title/runs/0/navigationEndpoint"))
                        .and_then(|ep| browse_link(Some(ep)));
                }
            } else if let Some(carousel) = section.get("musicCarouselShelfRenderer") {
                if let Some(s) = parse_carousel_shelf(carousel) {
                    shelves.push(s);
                }
            }
        }
    }

    ArtistPage {
        id: id.to_string(),
        name,
        description: parse_description(resp),
        hero_image,
        audience,
        subscription,
        top_songs,
        top_songs_see_all,
        shelves,
    }
}

fn parse_card_shelf_item(card: &Value) -> Option<MusicItem> {
    let title = runs_text(card.get("title"));
    if title.is_empty() {
        return None;
    }
    let subtitle = runs_text(card.get("subtitle"));
    let thumbs = thumbnails_array(card.get("thumbnail"));
    let thumbnail = best_thumb_from(thumbs);
    let wide = is_wide_thumbs(thumbs);
    let explicit = has_explicit_badge(card.get("subtitleBadges"));

    if let Some(browse) = card.pointer("/onTap/browseEndpoint") {
        if let Some(id) = browse.get("browseId").and_then(Value::as_str) {
            let pt = page_type_of(Some(browse));
            let kind = kind_from_page_type(pt, id);
            return Some(MusicItem {
                kind,
                id: id.to_string(),
                title,
                subtitle,
                artists: Vec::new(),
                album: None,
                thumbnail,
                wide,
                duration_sec: None,
                explicit,
            });
        }
    }

    let video_id = card.pointer("/onTap/watchEndpoint/videoId").and_then(Value::as_str)?;
    let runs = card
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut credits = extract_credits_from_runs(&runs);
    if credits.artists.is_empty() {
        if let Some(name) = fallback_artist_from_subtitle(&subtitle) {
            credits.artists.push(ArtistRef { name, id: None });
        }
    }
    let parts: Vec<&str> = subtitle.split(" • ").map(str::trim).collect();
    let duration_sec = parts.last().and_then(|p| parse_duration_sec(p));
    let is_video = parts.iter().any(|p| p.eq_ignore_ascii_case("video")) || wide;

    Some(MusicItem {
        kind: if is_video { ItemKind::Video } else { ItemKind::Song },
        id: video_id.to_string(),
        title,
        subtitle,
        artists: credits.artists,
        album: credits.album,
        thumbnail,
        wide: is_video,
        duration_sec,
        explicit,
    })
}

pub fn parse_search(resp: &Value) -> SearchResults {
    parse_search_for_query(resp, "")
}

fn is_profile_item(page_type: &str, subtitle: &str) -> bool {
    if page_type.contains("USER_CHANNEL") {
        return true;
    }
    subtitle
        .split(" • ")
        .next()
        .is_some_and(|first| first.trim().eq_ignore_ascii_case("profile"))
}

fn normalize_search_text(text: &str) -> String {
    text.to_ascii_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn search_relevance_score(item: &MusicItem, query_norm: &str, query_tokens: &[&str], is_profile: bool, is_card_shelf: bool) -> i32 {
    let kind_weight = match item.kind {
        ItemKind::Song => 40,
        ItemKind::Album => 30,
        ItemKind::Artist if is_profile => -40,
        ItemKind::Artist => 20,
        ItemKind::Video => 12,
        ItemKind::Playlist => 8,
        _ => 0,
    };

    let title_score = if query_norm.is_empty() {
        0
    } else {
        let title_norm = normalize_search_text(&item.title);
        if title_norm == query_norm {
            100
        } else if title_norm.starts_with(query_norm) {
            50
        } else if title_norm.contains(query_norm) {
            35
        } else if !query_tokens.is_empty() {
            let matched = query_tokens.iter().filter(|t| title_norm.contains(*t)).count();
            ((matched * 20) / query_tokens.len()) as i32
        } else {
            0
        }
    };

    // Only boost card shelf for non-profile items so a YTM profile card does not displace songs.
    let card_boost = if is_card_shelf && !is_profile { 10 } else { 0 };
    kind_weight + title_score + card_boost
}

pub fn parse_search_for_query(resp: &Value, query: &str) -> SearchResults {
    let mut results = SearchResults {
        top: Vec::new(),
        songs: Vec::new(),
        artists: Vec::new(),
        albums: Vec::new(),
        playlists: Vec::new(),
        videos: Vec::new(),
    };
    let mut seen = HashSet::new();
    let mut card_shelf_ids = HashSet::new();
    let mut profile_ids = HashSet::new();
    let mut candidates: Vec<MusicItem> = Vec::new();

    let mut push_item = |item: MusicItem, is_top: bool, is_profile: bool| {
        if is_top {
            card_shelf_ids.insert(item.id.clone());
        }
        if is_profile {
            profile_ids.insert(item.id.clone());
        }
        if !seen.insert(item.id.clone()) {
            return;
        }
        candidates.push(item.clone());
        match item.kind {
            ItemKind::Song => results.songs.push(item),
            ItemKind::Artist => results.artists.push(item),
            ItemKind::Album => results.albums.push(item),
            ItemKind::Playlist => results.playlists.push(item),
            ItemKind::Video => results.videos.push(item),
            _ => {}
        }
    };

    let mut cards = Vec::new();
    collect_renderers(resp, "musicCardShelfRenderer", &mut cards);
    for card in &cards {
        let card_credit = card
            .pointer("/onTap/browseEndpoint")
            .filter(|ep| page_type_of(Some(ep)).contains("ARTIST"))
            .and_then(|ep| {
                let cid = ep.get("browseId")?.as_str()?;
                let name = runs_text(card.get("title"));
                (!name.is_empty()).then(|| ExtractedCredits {
                    artists: vec![ArtistRef {
                        name,
                        id: Some(cid.to_string()),
                    }],
                    album: None,
                })
            })
            .unwrap_or_default();

        if let Some(top_item) = parse_card_shelf_item(card) {
            let pt = page_type_of(card.pointer("/onTap/browseEndpoint"));
            let is_profile = top_item.kind == ItemKind::Artist && is_profile_item(pt, &top_item.subtitle);
            push_item(top_item, true, is_profile);
        }
        let mut inner = Vec::new();
        collect_renderers(card, "musicResponsiveListItemRenderer", &mut inner);
        for r in inner {
            if let Some(item) = parse_responsive_music_item(r, &card_credit) {
                let pt = page_type_of(r.pointer("/navigationEndpoint/browseEndpoint"));
                let is_profile = item.kind == ItemKind::Artist && is_profile_item(pt, &item.subtitle);
                push_item(item, false, is_profile);
            }
        }
    }

    let empty = ExtractedCredits::default();
    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
    for r in rows {
        if let Some(item) = parse_responsive_music_item(r, &empty) {
            let pt = page_type_of(r.pointer("/navigationEndpoint/browseEndpoint"));
            let is_profile = item.kind == ItemKind::Artist && is_profile_item(pt, &item.subtitle);
            push_item(item, false, is_profile);
        }
    }

    // Keep verified/real artists ahead of UC... user profiles.
    results
        .artists
        .sort_by_key(|a| profile_ids.contains(&a.id));

    // Rank top results by relevance and prefer audio (songs/albums) over playlists/profiles.
    let query_norm = normalize_search_text(query);
    let query_tokens: Vec<&str> = query_norm.split_whitespace().collect();
    let mut scored: Vec<(i32, MusicItem)> = candidates
        .into_iter()
        .map(|item| {
            let is_profile = profile_ids.contains(&item.id);
            let is_card = card_shelf_ids.contains(&item.id);
            let score = search_relevance_score(&item, &query_norm, &query_tokens, is_profile, is_card);
            (score, item)
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0));

    let has_non_profile = scored.iter().any(|(_, item)| !profile_ids.contains(&item.id));
    results.top = scored
        .into_iter()
        .filter(|(_, item)| !has_non_profile || !profile_ids.contains(&item.id))
        .take(6)
        .map(|(_, item)| item)
        .collect();

    results
}

pub fn parse_search_suggestions(resp: &Value) -> Suggestions {
    let mut queries = Vec::new();
    let mut seen_q = HashSet::new();
    let mut sug_renderers = Vec::new();
    collect_renderers(resp, "searchSuggestionRenderer", &mut sug_renderers);
    for r in sug_renderers {
        let runs = r
            .pointer("/suggestion/runs")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let typed: String = runs
            .iter()
            .filter(|run| run.get("bold").and_then(Value::as_bool).unwrap_or(false))
            .filter_map(|run| run.get("text").and_then(Value::as_str))
            .collect();
        let rest: String = runs
            .iter()
            .filter(|run| !run.get("bold").and_then(Value::as_bool).unwrap_or(false))
            .filter_map(|run| run.get("text").and_then(Value::as_str))
            .collect();
        let text = r
            .pointer("/navigationEndpoint/searchEndpoint/query")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| format!("{typed}{rest}"));
        if !text.trim().is_empty() && seen_q.insert(text.clone()) {
            queries.push(SuggestionQuery { text, typed, rest });
        }
    }

    let empty = ExtractedCredits::default();
    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
    let mut seen_i = HashSet::new();
    let mut items = Vec::new();
    for r in rows {
        if let Some(item) = parse_responsive_music_item(r, &empty) {
            if seen_i.insert(item.id.clone()) {
                items.push(item);
            }
        }
    }

    Suggestions { queries, items }
}

pub fn parse_browse(fallback_title: &str, resp: &Value) -> BrowsePage {
    let title = runs_text(resp.pointer("/header/musicHeaderRenderer/title"))
        .or_fallback(|| find_header(resp).map(|h| runs_text(h.get("title"))).unwrap_or_default())
        .or_fallback(|| fallback_title.to_string());

    let home = parse_home(resp);
    let mut grid = Vec::new();
    let mut seen_grid = HashSet::new();
    let mut grid_renderers = Vec::new();
    collect_renderers(resp, "gridRenderer", &mut grid_renderers);
    for g in grid_renderers {
        if let Some(items) = g.get("items").and_then(Value::as_array) {
            for entry in items {
                if let Some(two) = entry.get("musicTwoRowItemRenderer") {
                    if let Some(item) = parse_two_row_item(two) {
                        if seen_grid.insert(item.id.clone()) {
                            grid.push(item);
                        }
                    }
                }
            }
        }
    }

    let empty = ExtractedCredits::default();
    let mut tracks = Vec::new();
    if home.shelves.is_empty() && grid.is_empty() {
        let mut rows = Vec::new();
        collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
        let mut seen_t = HashSet::new();
        for r in rows {
            if let Some(t) = parse_responsive_track(r, &empty, None) {
                if seen_t.insert(t.video_id.clone()) {
                    tracks.push(t);
                }
            } else if let Some(item) = parse_responsive_music_item(r, &empty) {
                if seen_grid.insert(item.id.clone()) {
                    grid.push(item);
                }
            }
        }
    }

    BrowsePage {
        title,
        shelves: home.shelves,
        grid,
        tracks,
    }
}

pub fn parse_watch_queue(resp: &Value) -> Vec<Track> {
    let mut panels = Vec::new();
    collect_renderers(resp, "playlistPanelVideoRenderer", &mut panels);
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for p in panels {
        let Some(video_id) = p.get("videoId").and_then(Value::as_str) else {
            continue;
        };
        if !seen.insert(video_id.to_string()) {
            continue;
        }
        let title = runs_text(p.get("title"));
        if title.is_empty() {
            continue;
        }
        let runs = p
            .pointer("/longBylineText/runs")
            .or_else(|| p.pointer("/shortBylineText/runs"))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut credits = extract_credits_from_runs(&runs);
        if credits.artists.is_empty() {
            let sub = runs_text(p.get("shortBylineText"));
            if let Some(name) = fallback_artist_from_subtitle(&sub) {
                credits.artists.push(ArtistRef { name, id: None });
            }
        }
        let duration_sec = parse_duration_sec(&runs_text(p.get("lengthText")));
        let thumb = best_thumb_from(thumbnails_array(p.get("thumbnail")));
        tracks.push(Track {
            video_id: video_id.to_string(),
            title,
            artists: credits.artists,
            album: credits.album,
            duration_sec,
            explicit: has_explicit_badge(p.get("badges")),
            thumbnail: thumb,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        });
    }
    tracks
}

pub fn parse_account(resp: &Value) -> Option<AccountProfile> {
    let mut headers = Vec::new();
    collect_renderers(resp, "activeAccountHeaderRenderer", &mut headers);
    let header = headers.first()?;
    let name = runs_text(header.get("accountName"));
    if name.is_empty() {
        return None;
    }
    let email = runs_text(header.get("email")).or_fallback(|| runs_text(header.get("channelHandle")));
    let thumbnail = best_thumb_from(thumbnails_array(header.get("accountPhoto")));
    Some(AccountProfile {
        name,
        email,
        thumbnail,
    })
}

pub fn answered_signed_out(resp: &Value) -> bool {
    let Some(groups) = resp
        .pointer("/responseContext/serviceTrackingParams")
        .and_then(Value::as_array)
    else {
        return false;
    };
    for group in groups {
        let Some(params) = group.get("params").and_then(Value::as_array) else {
            continue;
        };
        for p in params {
            if p.get("key").and_then(Value::as_str) == Some("logged_in") {
                return p.get("value").and_then(Value::as_str) == Some("0");
            }
        }
    }
    false
}

pub fn continuation_token(resp: &Value) -> Option<String> {
    let mut cont_items = Vec::new();
    collect_renderers(resp, "continuationItemRenderer", &mut cont_items);
    for item in cont_items {
        if let Some(tok) = item
            .pointer("/continuationEndpoint/continuationCommand/token")
            .and_then(Value::as_str)
        {
            return Some(tok.to_string());
        }
    }
    let mut next_data = Vec::new();
    collect_renderers(resp, "nextContinuationData", &mut next_data);
    for data in next_data {
        if let Some(tok) = data.get("continuation").and_then(Value::as_str) {
            return Some(tok.to_string());
        }
    }
    None
}

pub fn parse_playlist_tracks_page(resp: &Value) -> (Vec<Track>, Option<String>) {
    let empty = ExtractedCredits::default();
    let mut rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut rows);
    let mut seen = HashSet::new();
    let mut tracks = Vec::new();
    for r in rows {
        if let Some(t) = parse_responsive_track(r, &empty, None) {
            if seen.insert(t.video_id.clone()) {
                tracks.push(t);
            }
        }
    }
    (tracks, continuation_token(resp))
}

pub fn parse_library_item_page(resp: &Value) -> (Vec<MusicItem>, Option<String>) {
    let mut items = Vec::new();
    let mut seen = HashSet::new();

    let mut two_rows = Vec::new();
    collect_renderers(resp, "musicTwoRowItemRenderer", &mut two_rows);
    for r in two_rows {
        if let Some(item) = parse_two_row_item(r) {
            if seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
    }

    let empty = ExtractedCredits::default();
    let mut list_rows = Vec::new();
    collect_renderers(resp, "musicResponsiveListItemRenderer", &mut list_rows);
    for r in list_rows {
        if let Some(item) = parse_responsive_music_item(r, &empty) {
            if !matches!(item.kind, ItemKind::Song | ItemKind::Video) && seen.insert(item.id.clone()) {
                items.push(item);
            }
        }
    }

    (items, continuation_token(resp))
}

pub fn loose_library_playlists(resp: &Value) -> Vec<MusicItem> {
    fn normalize_pid(id: &str) -> Option<String> {
        if id.starts_with("VL") {
            Some(id.to_string())
        } else if id.starts_with("PL") || id.starts_with("RD") || id.starts_with("OLAK") {
            Some(format!("VL{id}"))
        } else {
            None
        }
    }
    fn first_pid(node: &Value) -> Option<String> {
        match node {
            Value::Object(map) => map
                .get("browseEndpoint")
                .and_then(|b| b.get("browseId"))
                .and_then(Value::as_str)
                .and_then(normalize_pid)
                .or_else(|| map.values().find_map(first_pid)),
            Value::Array(arr) => arr.iter().find_map(first_pid),
            _ => None,
        }
    }
    fn first_thumb(node: &Value) -> Option<String> {
        match node {
            Value::Object(map) => best_thumb_from(map.get("thumbnails").and_then(Value::as_array))
                .or_else(|| {
                    map.get("sources")
                        .and_then(Value::as_array)
                        .and_then(|a| a.last())
                        .and_then(|s| s.get("url"))
                        .and_then(Value::as_str)
                        .map(ToOwned::to_owned)
                })
                .or_else(|| map.values().find_map(first_thumb)),
            Value::Array(arr) => arr.iter().find_map(first_thumb),
            _ => None,
        }
    }
    fn walk(node: &Value, seen: &mut HashSet<String>, out: &mut Vec<MusicItem>) {
        match node {
            Value::Object(map) => {
                if let Some(lockup) = map.get("lockupViewModel") {
                    let id = lockup
                        .get("contentId")
                        .and_then(Value::as_str)
                        .and_then(normalize_pid)
                        .or_else(|| first_pid(lockup));
                    let meta = lockup.pointer("/metadata/lockupMetadataViewModel");
                    let title = runs_text(meta.and_then(|m| m.get("title")));
                    if let (Some(id), false) = (id, title.is_empty()) {
                        if seen.insert(id.clone()) {
                            out.push(MusicItem {
                                kind: ItemKind::Playlist,
                                id,
                                title,
                                subtitle: String::new(),
                                artists: Vec::new(),
                                album: None,
                                thumbnail: first_thumb(lockup.get("contentImage").unwrap_or(lockup)),
                                wide: false,
                                duration_sec: None,
                                explicit: false,
                            });
                        }
                    }
                }
                for v in map.values() {
                    walk(v, seen, out);
                }
            }
            Value::Array(arr) => {
                for v in arr {
                    walk(v, seen, out);
                }
            }
            _ => {}
        }
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    walk(resp, &mut seen, &mut out);
    out
}

trait StrFallback {
    fn or_fallback<F: FnOnce() -> String>(self, f: F) -> String;
}
impl StrFallback for String {
    fn or_fallback<F: FnOnce() -> String>(self, f: F) -> String {
        if self.trim().is_empty() { f() } else { self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_moods_with_stripe_colors() {
        let resp = json!({
            "contents": {
                "singleColumnBrowseResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [{
                                        "gridRenderer": {
                                            "header": { "gridHeaderRenderer": { "title": { "runs": [{ "text": "Moods & moments" }] } } },
                                            "items": [{
                                                "musicNavigationButtonRenderer": {
                                                    "buttonText": { "runs": [{ "text": "Chill" }] },
                                                    "solid": { "leftStripeColor": 4282594442_i64 },
                                                    "clickCommand": { "browseEndpoint": { "browseId": "FEmusic_moods_and_genres_category", "params": "ggMPOg1uX1JOQWZFeDByc2Jm" } }
                                                }
                                            }]
                                        }
                                    }]
                                }
                            }
                        }
                    }]
                }
            }
        });
        let groups = parse_mood_and_genres(&resp);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].title, "Moods & moments");
        assert_eq!(groups[0].categories[0].title, "Chill");
        assert_eq!(groups[0].categories[0].color, "rgb(67, 52, 138)");
        assert_eq!(
            groups[0].categories[0].link.params.as_deref(),
            Some("ggMPOg1uX1JOQWZFeDByc2Jm")
        );
    }

    #[test]
    fn parses_duration_formats() {
        assert_eq!(parse_duration_sec("3:45"), Some(225));
        assert_eq!(parse_duration_sec("1:02:03"), Some(3723));
        assert_eq!(parse_duration_sec("2024"), None);
    }

    #[test]
    fn parses_search_suggestions_typed_and_rest() {
        let resp = json!({
            "contents": [{
                "searchSuggestionsSectionRenderer": {
                    "contents": [{
                        "searchSuggestionRenderer": {
                            "suggestion": {
                                "runs": [
                                    { "text": "daft ", "bold": true },
                                    { "text": "punk" }
                                ]
                            },
                            "navigationEndpoint": { "searchEndpoint": { "query": "daft punk" } }
                        }
                    }]
                }
            }]
        });
        let s = parse_search_suggestions(&resp);
        assert_eq!(s.queries.len(), 1);
        assert_eq!(s.queries[0].text, "daft punk");
        assert_eq!(s.queries[0].typed, "daft ");
        assert_eq!(s.queries[0].rest, "punk");
    }

    #[test]
    fn parses_account_and_signed_out_flag() {
        let resp = json!({
            "actions": [{
                "openPopupAction": {
                    "popup": {
                        "multiPageMenuRenderer": {
                            "header": {
                                "activeAccountHeaderRenderer": {
                                    "accountName": { "runs": [{ "text": "Alex" }] },
                                    "channelHandle": { "runs": [{ "text": "@alexmusic" }] },
                                    "accountPhoto": {
                                        "thumbnails": [{ "url": "https://img/a.jpg", "width": 64 }]
                                    }
                                }
                            }
                        }
                    }
                }
            }]
        });
        let acct = parse_account(&resp).unwrap();
        assert_eq!(acct.name, "Alex");
        assert_eq!(acct.email, "@alexmusic");
        assert_eq!(acct.thumbnail.as_deref(), Some("https://img/a.jpg"));

        let signed_out = json!({
            "responseContext": {
                "serviceTrackingParams": [{
                    "params": [{ "key": "logged_in", "value": "0" }]
                }]
            }
        });
        assert!(answered_signed_out(&signed_out));
        assert!(!answered_signed_out(&resp));
    }

    #[test]
    fn editable_playlist_tracks_preserve_repeated_videos_and_follow_continuations() {
        let row = |set_id| json!({
            "musicResponsiveListItemRenderer": {
                "playlistItemData": { "videoId": "video", "playlistSetVideoId": set_id },
                "flexColumns": [{"musicResponsiveListItemFlexColumnRenderer": {
                    "text": { "runs": [{"text": "Song"}] }
                }}]
            }
        });
        let first = json!({
            "header": { "musicEditablePlaylistDetailHeaderRenderer": {} },
            "contents": { "musicPlaylistShelfRenderer": { "contents": [
                row("first"), row("second"),
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "next"}}}}
            ]}}
        });
        let (tracks, next) = parse_editable_playlist_rows(&first, true).unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].video_id, tracks[1].video_id);
        assert_eq!(tracks[1].set_video_id.as_deref(), Some("second"));
        assert_eq!(next.as_deref(), Some("next"));
        let more = json!({"onResponseReceivedActions": [
            {"appendContinuationItemsAction": {"continuationItems": [row("third")]}}
        ]});
        let (tracks, next) = parse_editable_playlist_rows(&more, false).unwrap();
        assert_eq!(tracks[0].set_video_id.as_deref(), Some("third"));
        assert_eq!(next, None);
        assert!(parse_editable_playlist_rows(&more, true).is_none());
    }

    #[test]
    fn parses_library_items_and_continuation() {
        let resp = json!({
            "contents": {
                "gridRenderer": {
                    "items": [
                        {
                            "musicTwoRowItemRenderer": {
                                "title": { "runs": [{ "text": "Road Trip" }] },
                                "subtitle": { "runs": [{ "text": "Playlist • 12 songs" }] },
                                "navigationEndpoint": {
                                    "browseEndpoint": {
                                        "browseId": "VLPL123",
                                        "browseEndpointContextSupportedConfigs": {
                                            "browseEndpointContextMusicConfig": {
                                                "pageType": "MUSIC_PAGE_TYPE_PLAYLIST"
                                            }
                                        }
                                    }
                                }
                            }
                        },
                        {
                            "continuationItemRenderer": {
                                "continuationEndpoint": {
                                    "continuationCommand": { "token": "tok_next_1" }
                                }
                            }
                        }
                    ]
                }
            }
        });
        let (items, cont) = parse_library_item_page(&resp);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "VLPL123");
        assert_eq!(items[0].kind, ItemKind::Playlist);
        assert_eq!(cont.as_deref(), Some("tok_next_1"));
    }

    #[test]
    fn search_ranks_matching_song_above_profile_and_playlist() {
        let resp = json!({
            "contents": {
                "tabbedSearchResultsRenderer": {
                    "tabs": [{
                        "tabRenderer": {
                            "content": {
                                "sectionListRenderer": {
                                    "contents": [
                                        {
                                            "musicCardShelfRenderer": {
                                                "title": { "runs": [{ "text": "Audit" }] },
                                                "subtitle": { "runs": [{ "text": "Profile • @audit" }] },
                                                "onTap": {
                                                    "browseEndpoint": {
                                                        "browseId": "UC_profile_1",
                                                        "browseEndpointContextSupportedConfigs": {
                                                            "browseEndpointContextMusicConfig": {
                                                                "pageType": "MUSIC_PAGE_TYPE_USER_CHANNEL"
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        },
                                        {
                                            "musicShelfRenderer": {
                                                "contents": [
                                                    {
                                                        "musicResponsiveListItemRenderer": {
                                                            "flexColumns": [
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Audit Playlist" }] } } },
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Playlist • User" }] } } }
                                                            ],
                                                            "navigationEndpoint": {
                                                                "browseEndpoint": {
                                                                    "browseId": "VLPL_audit",
                                                                    "browseEndpointContextSupportedConfigs": {
                                                                        "browseEndpointContextMusicConfig": {
                                                                            "pageType": "MUSIC_PAGE_TYPE_PLAYLIST"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    },
                                                    {
                                                        "musicResponsiveListItemRenderer": {
                                                            "flexColumns": [
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Audit" }] } } },
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Song • Some Artist • 3:10" }] } } }
                                                            ],
                                                            "overlay": {
                                                                "musicItemThumbnailOverlayRenderer": {
                                                                    "content": {
                                                                        "musicPlayButtonRenderer": {
                                                                            "playNavigationEndpoint": {
                                                                                "watchEndpoint": { "videoId": "vid_audit" }
                                                                            }
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    },
                                                    {
                                                        "musicResponsiveListItemRenderer": {
                                                            "flexColumns": [
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Audit Band" }] } } },
                                                                { "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": [{ "text": "Artist • 1K monthly audience" }] } } }
                                                            ],
                                                            "navigationEndpoint": {
                                                                "browseEndpoint": {
                                                                    "browseId": "UC_artist_1",
                                                                    "browseEndpointContextSupportedConfigs": {
                                                                        "browseEndpointContextMusicConfig": {
                                                                            "pageType": "MUSIC_PAGE_TYPE_ARTIST"
                                                                        }
                                                                    }
                                                                }
                                                            }
                                                        }
                                                    }
                                                ]
                                            }
                                        }
                                    ]
                                }
                            }
                        }
                    }]
                }
            }
        });

        let results = parse_search_for_query(&resp, "audit");
        assert_eq!(results.top[0].id, "vid_audit");
        assert_eq!(results.top[0].kind, ItemKind::Song);
        assert!(!results.top.iter().any(|i| i.id == "UC_profile_1"));
        assert_eq!(results.artists[0].id, "UC_artist_1");
        assert_eq!(results.artists[1].id, "UC_profile_1");
    }
}
