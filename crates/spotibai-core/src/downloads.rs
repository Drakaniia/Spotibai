use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, CONTENT_TYPE, HeaderMap, HeaderName, HeaderValue, RANGE};
use tokio::io::AsyncWriteExt;

// Matches InnertubeClient::probe_stream (2 MB) so googlevideo accepts Range chunks instead of 403ing un-ranged GETs.
const DOWNLOAD_CHUNK_BYTES: u64 = 2 * 1024 * 1024;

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
    extension_for_download(mime, header, false)
}

/// Resolves the saved audio extension; when `save_opus_as_ogg` is on, Opus streams save as `.ogg`.
pub fn extension_for_download(
    mime: Option<&str>,
    header: &[u8],
    save_opus_as_ogg: bool,
) -> &'static str {
    let m = mime.unwrap_or("").to_ascii_lowercase();
    if save_opus_as_ogg && m.contains("opus") {
        return "ogg";
    }
    if let Some(ext) = sniff_audio_container(header) {
        return ext;
    }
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

#[derive(Clone)]
pub struct DownloadClient {
    client: reqwest::Client,
}

impl Default for DownloadClient {
    fn default() -> Self {
        Self::new()
    }
}

impl DownloadClient {
    pub fn new() -> Self {
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(30))
            .build()
            .unwrap_or_default();
        Self { client }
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
    on_progress: P,
) -> Result<(u64, Option<String>, [u8; 32], usize), String>
where
    F: Fn() -> bool,
    P: FnMut(u64, Option<u64>),
{
    download_stream_chunked(
        client,
        url,
        headers,
        dest_part,
        DOWNLOAD_CHUNK_BYTES,
        is_cancelled,
        on_progress,
    )
    .await
}

fn parse_content_range(value: &str) -> Option<(u64, Option<u64>)> {
    let rest = value.trim().strip_prefix("bytes ")?.trim();
    let (range_part, total_part) = rest.split_once('/')?;
    let (start_str, _) = range_part.split_once('-')?;
    let start = start_str.trim().parse::<u64>().ok()?;
    let total = if total_part.trim() == "*" {
        None
    } else {
        Some(total_part.trim().parse::<u64>().ok()?)
    };
    Some((start, total))
}

async fn download_stream_chunked<F, P>(
    client: &reqwest::Client,
    url: &str,
    headers: &BTreeMap<String, String>,
    dest_part: &Path,
    chunk_bytes: u64,
    is_cancelled: F,
    mut on_progress: P,
) -> Result<(u64, Option<String>, [u8; 32], usize), String>
where
    F: Fn() -> bool,
    P: FnMut(u64, Option<u64>),
{
    let chunk_bytes = chunk_bytes.max(1);
    let mut base_headers = HeaderMap::new();
    for (k, v) in headers {
        if k.eq_ignore_ascii_case("range") {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_bytes()),
            HeaderValue::from_str(v),
        ) {
            base_headers.insert(name, val);
        }
    }

    let mut file: Option<tokio::fs::File> = None;
    let mut downloaded: u64 = 0;
    let mut total_bytes: Option<u64> = None;
    let mut mime_type: Option<String> = None;
    let mut magic = [0u8; 32];
    let mut magic_len = 0usize;

    let result: Result<(), String> = async {
        loop {
            if is_cancelled() {
                return Err("cancelled".to_string());
            }

            let end = match total_bytes {
                Some(total) if downloaded >= total => break,
                Some(total) => (downloaded + chunk_bytes - 1).min(total - 1),
                None => downloaded + chunk_bytes - 1,
            };
            let requested = end - downloaded + 1;

            let mut resp = client
                .get(url)
                .headers(base_headers.clone())
                .header(RANGE, format!("bytes={downloaded}-{end}"))
                .send()
                .await
                .map_err(|e| format!("download request failed: {e}"))?;

            let status = resp.status();
            if status == StatusCode::RANGE_NOT_SATISFIABLE && downloaded > 0 {
                break;
            }
            if !status.is_success() {
                return Err(format!("download HTTP {status}"));
            }

            if mime_type.is_none() {
                mime_type = resp
                    .headers()
                    .get(CONTENT_TYPE)
                    .and_then(|v| v.to_str().ok())
                    .map(|s| s.split(';').next().unwrap_or(s).trim().to_string());
            }

            let is_partial = status == StatusCode::PARTIAL_CONTENT;
            if !is_partial && downloaded > 0 {
                return Err(format!("unexpected HTTP {status} mid-download"));
            }
            if is_partial {
                if let Some(cr) = resp
                    .headers()
                    .get(CONTENT_RANGE)
                    .and_then(|v| v.to_str().ok())
                    .and_then(parse_content_range)
                {
                    if cr.0 != downloaded {
                        return Err(format!(
                            "unexpected Content-Range start {} (expected {downloaded})",
                            cr.0
                        ));
                    }
                    if cr.1.is_some() {
                        total_bytes = cr.1;
                    }
                }
            } else {
                total_bytes = resp.content_length();
            }

            if file.is_none() {
                if let Some(parent) = dest_part.parent() {
                    tokio::fs::create_dir_all(parent)
                        .await
                        .map_err(|e| format!("create download dir failed: {e}"))?;
                }
                file = Some(
                    tokio::fs::File::create(dest_part)
                        .await
                        .map_err(|e| format!("create temp file failed: {e}"))?,
                );
            }
            let out = file.as_mut().unwrap();

            let mut received: u64 = 0;
            while let Some(chunk) = resp
                .chunk()
                .await
                .map_err(|e| format!("download stream error: {e}"))?
            {
                if is_cancelled() {
                    return Err("cancelled".to_string());
                }
                if magic_len < magic.len() {
                    let take = (magic.len() - magic_len).min(chunk.len());
                    magic[magic_len..magic_len + take].copy_from_slice(&chunk[..take]);
                    magic_len += take;
                }
                out.write_all(&chunk)
                    .await
                    .map_err(|e| format!("write file failed: {e}"))?;
                received += chunk.len() as u64;
                downloaded += chunk.len() as u64;
                on_progress(downloaded, total_bytes);
            }

            if !is_partial || received == 0 {
                break;
            }
            if total_bytes.is_some_and(|total| downloaded >= total) {
                break;
            }
            if total_bytes.is_none() && received < requested {
                break;
            }
        }

        if let Some(ref mut out) = file {
            out.flush()
                .await
                .map_err(|e| format!("flush file failed: {e}"))?;
        }
        Ok(())
    }
    .await;

    // Close handle before deleting so Windows does not reject remove_file.
    drop(file);

    if let Err(err) = result {
        let _ = tokio::fs::remove_file(dest_part).await;
        return Err(err);
    }

    if downloaded == 0 {
        let _ = tokio::fs::remove_file(dest_part).await;
        return Err("server returned empty audio".to_string());
    }

    Ok((downloaded, mime_type, magic, magic_len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn sniff_containers_and_sanitize() {
        assert_eq!(sniff_audio_container(b"\x00\x00\x00\x18ftypM4A "), Some("m4a"));
        assert_eq!(sniff_audio_container(&[0x1A, 0x45, 0xDF, 0xA3, 0x9F]), Some("webm"));
        assert_eq!(sniff_audio_container(b"OggS\x00\x02"), Some("ogg"));
        assert_eq!(sniff_audio_container(b"fLaC\x00\x00"), Some("flac"));
        assert_eq!(sniff_audio_container(b"<!DOCTYPE html>"), None);
        assert_eq!(sanitize_filename("Artist: Song / Remix?"), "Artist_ Song _ Remix_");
    }

    #[test]
    fn opus_extension_respects_save_as_ogg() {
        let webm_magic = [0x1A, 0x45, 0xDF, 0xA3, 0x9F];
        assert_eq!(
            extension_for_download(Some("audio/webm; codecs=opus"), &webm_magic, false),
            "webm"
        );
        assert_eq!(
            extension_for_download(Some("audio/webm; codecs=opus"), &webm_magic, true),
            "ogg"
        );
    }

    #[test]
    fn parse_content_range_variants() {
        assert_eq!(parse_content_range("bytes 0-99/250"), Some((0, Some(250))));
        assert_eq!(parse_content_range("bytes 100-199/*"), Some((100, None)));
        assert_eq!(parse_content_range("invalid"), None);
    }

    async fn spawn_mock_server(payload: Vec<u8>, require_range: bool) -> (String, Arc<AtomicUsize>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let requests = Arc::new(AtomicUsize::new(0));
        let req_count = Arc::clone(&requests);

        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let payload = payload.clone();
                let req_count = Arc::clone(&req_count);
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    if n == 0 {
                        return;
                    }
                    req_count.fetch_add(1, Ordering::SeqCst);
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let range = req.lines().find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        k.trim().eq_ignore_ascii_case("range").then(|| v.trim().to_string())
                    });

                    if require_range {
                        let Some(r) = range.and_then(|v| v.strip_prefix("bytes=").map(str::to_string)) else {
                            let _ = sock
                                .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                            return;
                        };
                        let (s, e) = r.split_once('-').unwrap();
                        let start: usize = s.parse().unwrap();
                        let end: usize = e.parse::<usize>().unwrap().min(payload.len().saturating_sub(1));
                        let slice = &payload[start..=end];
                        let head = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Type: audio/mp4\r\nContent-Range: bytes {start}-{end}/{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len(),
                            slice.len()
                        );
                        let _ = sock.write_all(head.as_bytes()).await;
                        let _ = sock.write_all(slice).await;
                    } else {
                        let head = format!(
                            "HTTP/1.1 200 OK\r\nContent-Type: audio/mp4\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            payload.len()
                        );
                        let _ = sock.write_all(head.as_bytes()).await;
                        let _ = sock.write_all(&payload).await;
                    }
                });
            }
        });

        (format!("http://{addr}/audio"), requests)
    }

    #[tokio::test]
    async fn chunked_range_download_assembles_full_file() {
        let mut payload = b"\x00\x00\x00\x18ftypM4A ".to_vec();
        payload.extend((0u8..200).cycle().take(180));
        let (url, reqs) = spawn_mock_server(payload.clone(), true).await;

        let part = std::env::temp_dir().join(format!("spotibai-dl-test-206-{}.part", std::process::id()));
        let client = reqwest::Client::new();
        let mut last_progress = (0u64, None);
        let (bytes, mime, magic, magic_len) = download_stream_chunked(
            &client,
            &url,
            &BTreeMap::new(),
            &part,
            64,
            || false,
            |d, t| last_progress = (d, t),
        )
        .await
        .unwrap();

        assert_eq!(bytes, payload.len() as u64);
        assert_eq!(mime.as_deref(), Some("audio/mp4"));
        assert_eq!(sniff_audio_container(&magic[..magic_len]), Some("m4a"));
        assert_eq!(last_progress, (payload.len() as u64, Some(payload.len() as u64)));
        assert_eq!(reqs.load(Ordering::SeqCst), 3);
        assert_eq!(tokio::fs::read(&part).await.unwrap(), payload);
        let _ = tokio::fs::remove_file(&part).await;
    }

    #[tokio::test]
    async fn falls_back_cleanly_on_200_ok_server() {
        let mut payload = b"\x00\x00\x00\x18ftypM4A ".to_vec();
        payload.extend_from_slice(&[0x55; 100]);
        let (url, reqs) = spawn_mock_server(payload.clone(), false).await;

        let part = std::env::temp_dir().join(format!("spotibai-dl-test-200-{}.part", std::process::id()));
        let client = reqwest::Client::new();
        let (bytes, _, magic, magic_len) = download_stream_chunked(
            &client,
            &url,
            &BTreeMap::new(),
            &part,
            64,
            || false,
            |_, _| {},
        )
        .await
        .unwrap();

        assert_eq!(bytes, payload.len() as u64);
        assert_eq!(sniff_audio_container(&magic[..magic_len]), Some("m4a"));
        assert_eq!(reqs.load(Ordering::SeqCst), 1);
        assert_eq!(tokio::fs::read(&part).await.unwrap(), payload);
        let _ = tokio::fs::remove_file(&part).await;
    }
}
