//! Audio format probing and local lossless/file track import (FLAC, WAV, M4A, MP3, OGG, Opus).

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::catalog::types::{AlbumRef, ArtistRef, Track, TrackSource};
use crate::innertube::ResolvedStream;

pub const SUPPORTED_AUDIO_EXTS: &[&str] = &["flac", "wav", "m4a", "mp4", "mp3", "ogg", "opus", "webm"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioInfo {
    pub codec: Option<String>,
    pub kbps: Option<u32>,
    pub sample_rate: Option<u32>,
    pub bit_depth: Option<u8>,
    pub lossless: bool,
    pub source_label: String,
}

impl AudioInfo {
    pub fn from_stream(stream: &ResolvedStream, source_label: impl Into<String>) -> Self {
        let codec = stream
            .codec
            .as_deref()
            .map(normalize_codec_label)
            .or_else(|| codec_from_mime(&stream.mime_type));
        Self {
            codec,
            kbps: (stream.kbps > 0).then_some(stream.kbps),
            sample_rate: stream.sample_rate,
            bit_depth: None,
            lossless: false,
            source_label: source_label.into(),
        }
    }

    pub fn radio() -> Self {
        Self {
            codec: Some("LIVE".into()),
            kbps: None,
            sample_rate: None,
            bit_depth: None,
            lossless: false,
            source_label: "Radio".into(),
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ParsedTags {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    duration_sec: Option<u32>,
}

/// Probes audio format metadata (sample rate, bit depth, bitrate, lossless flag) from a local file.
pub fn probe_audio_file(path: &Path, source_label: impl Into<String>) -> AudioInfo {
    let source_label = source_label.into();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());
    let file_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);

    let mut buf = vec![0u8; 64 * 1024];
    let n = File::open(path)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    let head = &buf[..n];

    if let Some((sr, bps, duration_sec)) = parse_flac_streaminfo(head) {
        let kbps = estimate_kbps(file_len, duration_sec);
        return AudioInfo {
            codec: Some("FLAC".into()),
            kbps,
            sample_rate: Some(sr),
            bit_depth: Some(bps),
            lossless: true,
            source_label,
        };
    }

    if let Some((sr, bps, duration_sec)) = parse_wav_header(head, file_len) {
        let kbps = estimate_kbps(file_len, duration_sec);
        return AudioInfo {
            codec: Some("WAV".into()),
            kbps,
            sample_rate: Some(sr),
            bit_depth: Some(bps),
            lossless: true,
            source_label,
        };
    }

    let codec = match ext.as_deref() {
        Some("flac") => Some("FLAC".into()),
        Some("wav") => Some("WAV".into()),
        Some("m4a" | "mp4") => Some("AAC".into()),
        Some("webm" | "opus") => Some("OPUS".into()),
        Some("ogg") => Some("OGG".into()),
        Some("mp3") => Some("MP3".into()),
        _ => None,
    };
    let lossless = matches!(codec.as_deref(), Some("FLAC" | "WAV"));
    AudioInfo {
        codec,
        kbps: None,
        sample_rate: None,
        bit_depth: None,
        lossless,
        source_label,
    }
}

/// Builds a playable local `Track` from a file on disk, reading FLAC Vorbis tags when present.
pub fn track_from_local_file(path: &Path) -> Result<Track, String> {
    if !path.is_file() {
        return Err(format!("not a file: {}", path.display()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if !SUPPORTED_AUDIO_EXTS.contains(&ext.as_str()) {
        return Err(format!("unsupported audio format: .{ext}"));
    }

    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path_str = canonical.to_string_lossy().to_string();
    let file_len = std::fs::metadata(&canonical).map(|m| m.len()).unwrap_or(0);

    let mut buf = vec![0u8; 256 * 1024];
    let n = File::open(&canonical)
        .and_then(|mut f| f.read(&mut buf))
        .unwrap_or(0);
    let head = &buf[..n];

    let mut tags = parse_flac_tags(head);
    if tags.duration_sec.is_none() {
        if let Some((_, _, dur)) = parse_wav_header(head, file_len) {
            tags.duration_sec = dur;
        }
    }

    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Local track")
        .trim();
    let (fallback_artist, fallback_title) = split_filename_stem(stem);

    let title = tags.title.unwrap_or(fallback_title);
    let artist_name = tags.artist.or(fallback_artist).unwrap_or_else(|| "Local file".into());

    let mut hasher = Sha1::new();
    hasher.update(path_str.as_bytes());
    let digest = hex::encode(hasher.finalize());
    let video_id = format!("local_{}", &digest[..16]);

    Ok(Track {
        video_id,
        title,
        artists: vec![ArtistRef {
            name: artist_name,
            id: None,
        }],
        album: tags.album.map(|name| AlbumRef { name, id: None }),
        duration_sec: tags.duration_sec,
        explicit: false,
        thumbnail: None,
        index: None,
        plays: None,
        set_video_id: None,
        source: Some(TrackSource::File { path: path_str }),
    })
}

/// Expands a list of file or directory paths into supported audio files (1 level deep for folders).
pub fn collect_audio_paths(inputs: &[String]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for raw in inputs {
        let trimmed = raw.trim().trim_matches('"');
        if trimmed.is_empty() {
            continue;
        }
        let p = PathBuf::from(trimmed);
        if p.is_file() && is_supported_audio(&p) {
            out.push(p);
        } else if p.is_dir() {
            collect_dir_audio(&p, 3, &mut out);
        }
    }
    out.sort();
    out.dedup();
    out
}

fn collect_dir_audio(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() && is_supported_audio(&path) {
            out.push(path);
        } else if depth > 0 && path.is_dir() {
            collect_dir_audio(&path, depth - 1, out);
        }
    }
}

fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .is_some_and(|ext| SUPPORTED_AUDIO_EXTS.contains(&ext.as_str()))
}

fn split_filename_stem(stem: &str) -> (Option<String>, String) {
    if let Some((a, t)) = stem.split_once(" - ") {
        let a = a.trim();
        let t = t.trim();
        if !a.is_empty() && !t.is_empty() {
            return (Some(a.to_string()), t.to_string());
        }
    }
    (None, stem.to_string())
}

fn estimate_kbps(file_len: u64, duration_sec: Option<u32>) -> Option<u32> {
    let dur = duration_sec? as u64;
    if dur == 0 || file_len == 0 {
        return None;
    }
    Some(((file_len.saturating_mul(8)) / (dur * 1000)) as u32)
}

fn normalize_codec_label(raw: &str) -> String {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("opus") {
        "OPUS".into()
    } else if lower.contains("mp4a") || lower.contains("aac") {
        "AAC".into()
    } else if lower.contains("flac") {
        "FLAC".into()
    } else if lower.contains("vorbis") {
        "OGG".into()
    } else if lower.contains("mp3") || lower.contains("mpeg") {
        "MP3".into()
    } else {
        raw.to_ascii_uppercase()
    }
}

fn codec_from_mime(mime: &str) -> Option<String> {
    let m = mime.to_ascii_lowercase();
    if m.contains("flac") {
        Some("FLAC".into())
    } else if m.contains("opus") || m.contains("webm") {
        Some("OPUS".into())
    } else if m.contains("mp4") || m.contains("aac") {
        Some("AAC".into())
    } else if m.contains("mpeg") || m.contains("mp3") {
        Some("MP3".into())
    } else if m.contains("ogg") {
        Some("OGG".into())
    } else if m.contains("wav") {
        Some("WAV".into())
    } else {
        None
    }
}

/// Parses FLAC STREAMINFO block -> (sample_rate_hz, bits_per_sample, duration_sec).
fn parse_flac_streaminfo(data: &[u8]) -> Option<(u32, u8, Option<u32>)> {
    if data.len() < 42 || &data[0..4] != b"fLaC" {
        return None;
    }
    let block_type = data[4] & 0x7F;
    let block_len = ((data[5] as usize) << 16) | ((data[6] as usize) << 8) | (data[7] as usize);
    if block_type != 0 || block_len < 34 || data.len() < 8 + 34 {
        return None;
    }
    let s = &data[8..42];
    // STREAMINFO bytes 10..18 hold: sample_rate (20b) | channels-1 (3b) | bps-1 (5b) | total_samples (36b).
    let sr = ((s[10] as u32) << 12) | ((s[11] as u32) << 4) | ((s[12] as u32) >> 4);
    let bps = (((s[12] & 0x01) << 4) | (s[13] >> 4)) + 1;
    let total_samples = (((s[13] & 0x0F) as u64) << 32)
        | ((s[14] as u64) << 24)
        | ((s[15] as u64) << 16)
        | ((s[16] as u64) << 8)
        | (s[17] as u64);
    if sr == 0 {
        return None;
    }
    let duration_sec = (total_samples > 0).then_some((total_samples / sr as u64) as u32);
    Some((sr, bps, duration_sec))
}

/// Parses FLAC STREAMINFO duration + Vorbis comment TITLE/ARTIST/ALBUM blocks.
fn parse_flac_tags(data: &[u8]) -> ParsedTags {
    let mut tags = ParsedTags::default();
    if let Some((_, _, dur)) = parse_flac_streaminfo(data) {
        tags.duration_sec = dur;
    } else {
        return tags;
    }
    let mut pos = 4usize;
    while pos + 4 <= data.len() {
        let header = data[pos];
        let is_last = (header & 0x80) != 0;
        let block_type = header & 0x7F;
        let len = ((data[pos + 1] as usize) << 16)
            | ((data[pos + 2] as usize) << 8)
            | (data[pos + 3] as usize);
        pos += 4;
        if pos + len > data.len() {
            break;
        }
        if block_type == 4 {
            parse_vorbis_comment(&data[pos..pos + len], &mut tags);
            break;
        }
        pos += len;
        if is_last {
            break;
        }
    }
    tags
}

fn parse_vorbis_comment(block: &[u8], tags: &mut ParsedTags) {
    if block.len() < 8 {
        return;
    }
    let vendor_len = u32::from_le_bytes(block[0..4].try_into().unwrap_or([0; 4])) as usize;
    let mut pos = 4usize.saturating_add(vendor_len);
    if pos + 4 > block.len() {
        return;
    }
    let count = u32::from_le_bytes(block[pos..pos + 4].try_into().unwrap_or([0; 4])) as usize;
    pos += 4;
    for _ in 0..count.min(256) {
        if pos + 4 > block.len() {
            break;
        }
        let len = u32::from_le_bytes(block[pos..pos + 4].try_into().unwrap_or([0; 4])) as usize;
        pos += 4;
        if pos + len > block.len() {
            break;
        }
        if let Ok(entry) = std::str::from_utf8(&block[pos..pos + len]) {
            if let Some((k, v)) = entry.split_once('=') {
                let val = v.trim();
                if val.is_empty() {
                    pos += len;
                    continue;
                }
                if k.eq_ignore_ascii_case("TITLE") && tags.title.is_none() {
                    tags.title = Some(val.to_string());
                } else if (k.eq_ignore_ascii_case("ARTIST") || k.eq_ignore_ascii_case("ALBUMARTIST"))
                    && tags.artist.is_none()
                {
                    tags.artist = Some(val.to_string());
                } else if k.eq_ignore_ascii_case("ALBUM") && tags.album.is_none() {
                    tags.album = Some(val.to_string());
                }
            }
        }
        pos += len;
    }
}

/// Parses RIFF/WAVE fmt chunk -> (sample_rate_hz, bits_per_sample, duration_sec).
fn parse_wav_header(data: &[u8], file_len: u64) -> Option<(u32, u8, Option<u32>)> {
    if data.len() < 44 || &data[0..4] != b"RIFF" || &data[8..12] != b"WAVE" {
        return None;
    }
    let mut pos = 12usize;
    let mut sample_rate = None;
    let mut byte_rate = None;
    let mut bps = None;
    let mut data_bytes = None;
    while pos + 8 <= data.len() {
        let id = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?) as usize;
        pos += 8;
        if id == b"fmt " && size >= 16 && pos + 16 <= data.len() {
            sample_rate = Some(u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?));
            byte_rate = Some(u32::from_le_bytes(data[pos + 8..pos + 12].try_into().ok()?));
            bps = Some(u16::from_le_bytes(data[pos + 14..pos + 16].try_into().ok()?) as u8);
        } else if id == b"data" {
            data_bytes = Some(size as u64);
            break;
        }
        pos = pos.saturating_add(size + (size & 1));
    }
    let sr = sample_rate.filter(|&r| r > 0)?;
    let bits = bps.filter(|&b| b > 0)?;
    let payload = data_bytes.unwrap_or_else(|| file_len.saturating_sub(44));
    let dur = byte_rate
        .filter(|&br| br > 0)
        .map(|br| (payload / br as u64) as u32);
    Some((sr, bits, dur))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_flac(sample_rate: u32, bps: u8, total_samples: u64, comments: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"fLaC");
        let has_comments = !comments.is_empty();
        // STREAMINFO header (type 0, length 34).
        out.push(if has_comments { 0x00 } else { 0x80 });
        out.extend_from_slice(&[0, 0, 34]);
        let mut info = [0u8; 34];
        // Pack sample_rate (20b) | channels-1 (3b, stereo=1) | bps-1 (5b) | total_samples (36b).
        let bps_m1 = bps - 1;
        info[10] = ((sample_rate >> 12) & 0xFF) as u8;
        info[11] = ((sample_rate >> 4) & 0xFF) as u8;
        info[12] = (((sample_rate & 0x0F) as u8) << 4) | (1 << 1) | ((bps_m1 >> 4) & 0x01);
        info[13] = ((bps_m1 & 0x0F) << 4) | (((total_samples >> 32) & 0x0F) as u8);
        info[14] = ((total_samples >> 24) & 0xFF) as u8;
        info[15] = ((total_samples >> 16) & 0xFF) as u8;
        info[16] = ((total_samples >> 8) & 0xFF) as u8;
        info[17] = (total_samples & 0xFF) as u8;
        out.extend_from_slice(&info);

        if has_comments {
            let mut body = Vec::new();
            let vendor = b"spotibai-test";
            body.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
            body.extend_from_slice(vendor);
            body.extend_from_slice(&(comments.len() as u32).to_le_bytes());
            for c in comments {
                body.extend_from_slice(&(c.len() as u32).to_le_bytes());
                body.extend_from_slice(c.as_bytes());
            }
            let len = body.len();
            out.push(0x80 | 4);
            out.extend_from_slice(&[((len >> 16) & 0xFF) as u8, ((len >> 8) & 0xFF) as u8, (len & 0xFF) as u8]);
            out.extend_from_slice(&body);
        }
        out
    }

    #[test]
    fn parses_flac_24bit_44_1khz_and_vorbis_tags() {
        let bytes = synthetic_flac(
            44_100,
            24,
            44_100 * 215,
            &["TITLE=Random Access Memories", "ARTIST=Daft Punk", "ALBUM=RAM"],
        );
        let (sr, bps, dur) = parse_flac_streaminfo(&bytes).unwrap();
        assert_eq!(sr, 44_100);
        assert_eq!(bps, 24);
        assert_eq!(dur, Some(215));

        let tags = parse_flac_tags(&bytes);
        assert_eq!(tags.title.as_deref(), Some("Random Access Memories"));
        assert_eq!(tags.artist.as_deref(), Some("Daft Punk"));
        assert_eq!(tags.album.as_deref(), Some("RAM"));
        assert_eq!(tags.duration_sec, Some(215));
    }

    #[test]
    fn parses_wav_header() {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&100u32.to_le_bytes());
        wav.extend_from_slice(b"WAVE");
        wav.extend_from_slice(b"fmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&2u16.to_le_bytes()); // stereo
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&(48_000u32 * 4).to_le_bytes()); // byte_rate (16-bit stereo)
        wav.extend_from_slice(&4u16.to_le_bytes()); // block align
        wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(48_000u32 * 4 * 10).to_le_bytes()); // 10 seconds
        let (sr, bps, dur) = parse_wav_header(&wav, 44 + 48_000 * 4 * 10).unwrap();
        assert_eq!(sr, 48_000);
        assert_eq!(bps, 16);
        assert_eq!(dur, Some(10));
    }

    #[test]
    fn splits_artist_title_from_filename() {
        assert_eq!(
            split_filename_stem("Nujabes - Feather"),
            (Some("Nujabes".into()), "Feather".into())
        );
        assert_eq!(split_filename_stem("Instrumental"), (None, "Instrumental".into()));
    }
}
