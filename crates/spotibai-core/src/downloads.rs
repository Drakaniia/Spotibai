use std::collections::BTreeMap;
use std::path::Path;

use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use tokio::io::AsyncWriteExt;

/// Sniffs common audio container magic bytes so corrupt/HTML error bodies are rejected.
pub fn sniff_audio_container(header: &[u8]) -> Option<&'static str> {
    if header.len() >= 8 && &header[4..8] == b"ftyp" {
        return Some("m4a");
    }
    if header.len() >= 4 && header[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        return Some("webm");
    }
    if header.len() >= 4 && &header[..4] == b"OggS" {
        return Some("ogg");
    }
    if header.len() >= 4 && &header[..4] == b"fLaC" {
        return Some("flac");
    }
    if header.len() >= 12 && &header[..4] == b"RIFF" && &header[8..12] == b"WAVE" {
        return Some("wav");
    }
    if (header.len() >= 3 && &header[..3] == b"ID3")
        || (header.len() >= 2 && header[0] == 0xFF && (header[1] & 0xE0) == 0xE0)
    {
        return Some("mp3");
    }
    None
}

pub fn extension_for_mime(mime: Option<&str>, header: &[u8]) -> &'static str {
    if let Some(ext) = sniff_audio_container(header) {
        return ext;
    }
    let m = mime.unwrap_or("").to_ascii_lowercase();
    if m.contains("mp4") || m.contains("m4a") || m.contains("aac") {
        "m4a"
    } else if m.contains("webm") || m.contains("matroska") {
        "webm"
    } else if m.contains("ogg") || m.contains("opus") {
        "ogg"
    } else if m.contains("flac") {
        "flac"
    } else if m.contains("mpeg") || m.contains("mp3") {
        "mp3"
    } else {
        "m4a"
    }
}

pub fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "Track".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

#[derive(Clone, Default)]
pub struct DownloadClient {
    client: reqwest::Client,
}

impl DownloadClient {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    pub async fn download_to_file<F, P>(
        &self,
        url: &str,
        headers: &BTreeMap<String, String>,
        dest_part: &Path,
        is_cancelled: F,
        on_progress: P,
    ) -> Result<(u64, Option<String>, [u8; 32], usize), String>
    where
        F: Fn() -> bool,
        P: FnMut(u64, Option<u64>),
    {
        download_stream_to_file(&self.client, url, headers, dest_part, is_cancelled, on_progress).await
    }
}

pub async fn download_stream_to_file<F, P>(
    client: &reqwest::Client,
    url: &str,
    headers: &BTreeMap<String, String>,
    dest_part: &Path,
    is_cancelled: F,
    mut on_progress: P,
) -> Result<(u64, Option<String>, [u8; 32], usize), String>
where
    F: Fn() -> bool,
    P: FnMut(u64, Option<u64>),
{
    let mut header_map = HeaderMap::new();
    for (k, v) in headers {
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            header_map.insert(name, val);
        }
    }

    let mut resp = client
        .get(url)
        .headers(header_map)
        .send()
        .await
        .map_err(|e| format!("download request failed: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("download HTTP {}", resp.status()));
    }

    let mime_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
    let total_bytes = resp.content_length();

    if let Some(parent) = dest_part.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("create download dir failed: {e}"))?;
    }

    let mut file = tokio::fs::File::create(dest_part)
        .await
        .map_err(|e| format!("create temp file failed: {e}"))?;

    let mut downloaded: u64 = 0;
    let mut magic = [0u8; 32];
    let mut magic_len = 0usize;

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("download stream error: {e}"))?
    {
        if is_cancelled() {
            let _ = file.shutdown().await;
            let _ = tokio::fs::remove_file(dest_part).await;
            return Err("cancelled".to_string());
        }
        if magic_len < magic.len() {
            let take = (magic.len() - magic_len).min(chunk.len());
            magic[magic_len..magic_len + take].copy_from_slice(&chunk[..take]);
            magic_len += take;
        }
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("write file failed: {e}"))?;
        downloaded += chunk.len() as u64;
        on_progress(downloaded, total_bytes);
    }

    file.flush()
        .await
        .map_err(|e| format!("flush file failed: {e}"))?;

    if downloaded == 0 {
        let _ = tokio::fs::remove_file(dest_part).await;
        return Err("server returned empty audio".to_string());
    }

    Ok((downloaded, mime_type, magic, magic_len))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sniff_containers_and_sanitize() {
        assert_eq!(sniff_audio_container(b"\x00\x00\x00\x18ftypM4A "), Some("m4a"));
        assert_eq!(sniff_audio_container(&[0x1A, 0x45, 0xDF, 0xA3, 0x9F]), Some("webm"));
        assert_eq!(sniff_audio_container(b"OggS\x00\x02"), Some("ogg"));
        assert_eq!(sniff_audio_container(b"fLaC\x00\x00"), Some("flac"));
        assert_eq!(sniff_audio_container(b"<!DOCTYPE html>"), None);
        assert_eq!(sanitize_filename("Artist: Song / Remix?"), "Artist_ Song _ Remix_");
    }
}
