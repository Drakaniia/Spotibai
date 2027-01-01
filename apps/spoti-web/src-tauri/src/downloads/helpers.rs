use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde_json::Value;
use spotibai_core::catalog::types::Track;

use super::types::{PreviewTrack, ResolvedPreview, SpotibaiConfig};
use super::LOCAL_AUDIO_PREFIX;
pub struct AudioSlice {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub start: u64,
    pub end: u64,
    pub total: u64,
    pub is_partial: bool,
}

pub fn parse_local_audio_id(raw_url: &str) -> Option<String> {
    let rest = raw_url.strip_prefix(LOCAL_AUDIO_PREFIX)?;
    let id = rest.split(['?', '#', '/']).next()?.trim();
    is_valid_video_id(id).then(|| id.to_string())
}

pub fn is_valid_video_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub(super) fn join_artists(track: &Track) -> String {
    track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

pub(super) fn mime_for_path(path: &Path, stored: Option<&str>) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("m4a") | Some("mp4") => "audio/mp4",
        Some("webm") => "audio/webm",
        Some("ogg") | Some("opus") => "audio/ogg",
        Some("mp3") => "audio/mpeg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        _ => {
            let s = stored.unwrap_or("").to_ascii_lowercase();
            if s.contains("webm") {
                "audio/webm"
            } else if s.contains("ogg") || s.contains("opus") {
                "audio/ogg"
            } else if s.contains("mpeg") || s.contains("mp3") {
                "audio/mpeg"
            } else {
                "audio/mp4"
            }
        }
    }
}

pub(super) fn parse_range_u64(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    let last = total - 1;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some((total.saturating_sub(suffix), last));
    }
    let start: u64 = start_s.parse().ok()?;
    if start > last {
        return None;
    }
    let end = if end_s.is_empty() {
        last
    } else {
        end_s.parse::<u64>().ok()?.min(last)
    };
    (start <= end).then_some((start, end))
}

pub(super) fn parse_spotify_link(raw: &str) -> Option<(String, String)> {
    if let Some(rest) = raw.strip_prefix("spotify:") {
        let mut parts = rest.split(':');
        let kind = parts.next()?.to_ascii_lowercase();
        let id = parts.next()?.trim();
        if matches!(kind.as_str(), "track" | "album" | "playlist") && is_valid_video_id(id) {
            return Some((kind, id.to_string()));
        }
        return None;
    }
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "open.spotify.com" {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|s| !s.is_empty() && !s.starts_with("intl-"))
        .collect();
    if segments.len() >= 2 {
        let kind = segments[0].to_ascii_lowercase();
        let id = segments[1].trim();
        if matches!(kind.as_str(), "track" | "album" | "playlist") && is_valid_video_id(id) {
            return Some((kind, id.to_string()));
        }
    }
    None
}

pub(super) enum YoutubeTarget {
    Playlist(String),
    Album(String),
    Video(String),
}

pub(super) fn parse_youtube_link(raw: &str) -> Option<YoutubeTarget> {
    if raw.starts_with("MPREb_") && is_valid_video_id(raw) {
        return Some(YoutubeTarget::Album(raw.to_string()));
    }
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_yt = matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
    );
    if !is_yt {
        return None;
    }
    if host == "youtu.be" {
        let id = parsed.path_segments()?.next()?.trim();
        return is_valid_video_id(id).then(|| YoutubeTarget::Video(id.to_string()));
    }
    if let Some(vid) = parsed
        .query_pairs()
        .find(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned())
    {
        if is_valid_video_id(&vid) {
            return Some(YoutubeTarget::Video(vid));
        }
    }
    if let Some(list) = parsed
        .query_pairs()
        .find(|(k, _)| k == "list")
        .map(|(_, v)| v.into_owned())
    {
        if list.starts_with("OLAK5uy_") || is_valid_video_id(&list) {
            return Some(YoutubeTarget::Playlist(list));
        }
    }
    let path = parsed.path();
    if let Some(rest) = path.strip_prefix("/browse/") {
        let id = rest.split('/').next().unwrap_or("");
        if id.starts_with("MPREb_") && is_valid_video_id(id) {
            return Some(YoutubeTarget::Album(id.to_string()));
        }
        if id.starts_with("VL") && is_valid_video_id(id) {
            return Some(YoutubeTarget::Playlist(id.to_string()));
        }
    }
    None
}

pub(super) fn parse_spotify_next_data(kind: &str, id: &str, html: &str) -> Option<ResolvedPreview> {
    let re = Regex::new(r#"(?s)<script[^>]*id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).ok()?;
    let json_text = re.captures(html)?.get(1)?.as_str();
    let root: Value = serde_json::from_str(json_text).ok()?;
    let entity = root
        .pointer("/props/pageProps/state/data/entity")
        .or_else(|| root.pointer("/props/pageProps/state/data/defaultAudioFileObject"))?;

    let title = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify")
        .to_string();

    let thumb = entity
        .pointer("/coverArt/sources/0/url")
        .or_else(|| entity.pointer("/visualIdentity/image/0/url"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    let subtitle = entity
        .get("subtitle")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            entity.get("artists").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        })
        .unwrap_or_else(|| format!("Spotify {kind}"));

    if kind == "track" {
        let artist = entity
            .get("artists")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let duration_sec = entity
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| (ms / 1000) as u32);
        return Some(ResolvedPreview {
            kind: "track".into(),
            id: id.into(),
            title: title.clone(),
            subtitle: artist.clone(),
            thumbnail: thumb.clone(),
            source: "spotify",
            tracks: vec![PreviewTrack {
                key: format!("sp:{id}"),
                title,
                artist,
                album: None,
                duration_sec,
                thumbnail: thumb,
                track: None,
                source: "spotify",
            }],
        });
    }

    let list_items = entity.get("trackList").and_then(Value::as_array)?;
    let album_name = (kind == "album").then(|| title.clone());
    let mut tracks = Vec::with_capacity(list_items.len());
    for (idx, item) in list_items.iter().enumerate() {
        let t_title = item.get("title").and_then(Value::as_str).unwrap_or("").trim();
        if t_title.is_empty() {
            continue;
        }
        let artist = item
            .get("subtitle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .replace('\u{00A0}', " ");
        let duration_sec = item
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| (ms / 1000) as u32);
        let uri = item.get("uri").and_then(Value::as_str).unwrap_or("");
        let key = if !uri.is_empty() {
            uri.to_string()
        } else {
            format!("sp:{id}:{idx}")
        };
        let track_thumb = if kind == "album" {
            thumb.clone()
        } else {
            item.pointer("/coverArt/sources/0/url")
                .or_else(|| item.pointer("/image/0/url"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
        };
        tracks.push(PreviewTrack {
            key,
            title: t_title.to_string(),
            artist,
            album: album_name.clone(),
            duration_sec,
            thumbnail: track_thumb,
            track: None,
            source: "spotify",
        });
    }

    Some(ResolvedPreview {
        kind: kind.into(),
        id: id.into(),
        title,
        subtitle,
        thumbnail: thumb,
        source: "spotify",
        tracks,
    })
}

pub(super) fn load_config(path: &Path) -> SpotibaiConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub(super) fn save_config(path: &Path, cfg: &SpotibaiConfig) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

pub(super) fn parse_spotify_track_id(raw: &str) -> Option<String> {
    let s = raw.trim();
    let id = s
        .strip_prefix("sp:")
        .or_else(|| s.strip_prefix("spotify:track:"))?;
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric()) {
        Some(id.to_string())
    } else {
        None
    }
}

pub(super) fn is_playlist_mosaic_url(url: &str) -> bool {
    url.contains("mosaic.scdn.co")
}

pub(super) fn format_track_filename(artist: &str, title: &str, ext: &str, video_id: &str) -> String {
    let artist = artist.trim();
    let title = title.trim();
    let raw = match (artist.is_empty(), title.is_empty()) {
        (false, false) => format!("{artist} - {title}"),
        (true, false) => title.to_string(),
        (false, true) => artist.to_string(),
        (true, true) => video_id.to_string(),
    };
    let clean = spotibai_core::downloads::sanitize_filename(&raw);
    let clean = clean.trim_matches([' ', '.', '-']);
    let mut base = if clean.is_empty() {
        spotibai_core::downloads::sanitize_filename(video_id)
    } else {
        clean.to_string()
    };
    if base.chars().count() > 140 {
        base = base.chars().take(140).collect::<String>();
        base = base.trim_end_matches([' ', '.', '-']).to_string();
    }
    format!("{base}.{ext}")
}

pub(super) fn unique_track_path(
    dir: &Path,
    artist: &str,
    title: &str,
    ext: &str,
    video_id: &str,
    current_path: Option<&Path>,
) -> std::path::PathBuf {
    let primary = dir.join(format_track_filename(artist, title, ext, video_id));
    if !primary.exists() || current_path.is_some_and(|p| p == primary) {
        return primary;
    }
    let stem = primary
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(video_id);
    let safe_id = spotibai_core::downloads::sanitize_filename(video_id);
    dir.join(format!("{stem} ({safe_id}).{ext}"))
}

pub(super) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

