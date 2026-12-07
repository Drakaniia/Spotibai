//! Audio fingerprinting and Shazam song recognition.
//! Only the binary peak signature leaves the device; raw microphone audio is never uploaded.

pub mod resample;
pub mod signature;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

use resample::Resampler;
use signature::{SAMPLE_RATE, Signature};

const SHAZAM_BASE: &str = "https://amp.shazam.com/discovery/v5/en/US/android/-/tag";
const SHAZAM_UA: &str =
    "Dalvik/2.1.0 (Linux; U; Android 14; Pixel 8 Build/UQ1A.240205.004)";

#[derive(Debug, Error)]
pub enum RecognizeError {
    #[error("not enough audio to fingerprint ({0} ms)")]
    TooShort(u64),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("shazam returned HTTP {0}")]
    Status(u16),
    #[error("invalid response json: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecognizedTrack {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<i64>,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub cover_url: Option<String>,
    pub shazam_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_id: Option<String>,
    pub found_at: i64,
}

#[derive(Debug, Clone)]
pub struct Fingerprint {
    pub bytes: Vec<u8>,
    pub duration_ms: u64,
    pub peak_count: usize,
}

/// Resamples mono PCM from `sample_rate` Hz to 16 kHz and builds a Shazam binary signature.
pub fn fingerprint_pcm(pcm: &[i16], sample_rate: u32) -> Result<Fingerprint, RecognizeError> {
    let rate = if sample_rate == 0 { SAMPLE_RATE } else { sample_rate };
    let mut resampler = Resampler::new(rate, SAMPLE_RATE);
    let mut mono_16k = Vec::with_capacity(pcm.len() * SAMPLE_RATE as usize / rate as usize + 64);
    resampler.process(pcm, &mut mono_16k);

    let mut sig = Signature::new();
    sig.add(&mono_16k);
    let duration_ms = sig.duration_ms();
    if duration_ms < 1500 {
        return Err(RecognizeError::TooShort(duration_ms));
    }
    Ok(Fingerprint {
        bytes: sig.encode(),
        duration_ms,
        peak_count: sig.peak_count(),
    })
}

/// Looks a binary signature up with Shazam's discovery endpoint.
pub async fn lookup_shazam(
    http: &Client,
    signature: &[u8],
    duration_ms: u64,
) -> Result<Option<RecognizedTrack>, RecognizeError> {
    let uri = format!("data:audio/vnd.shazam.sig;base64,{}", STANDARD.encode(signature));
    let now = now_millis();
    let body = json!({
        "timezone": "UTC",
        "signature": {
            "uri": uri,
            "samplems": duration_ms,
        },
        "timestamp": now,
        "context": {},
        "geolocation": {},
    });
    let url = format!(
        "{SHAZAM_BASE}/{}/{}?sync=true&webv3=true&sampling=true&connected=&shazamapiversion=v3&sharehub=true&hubv5minorversion=v5.1&hidelb=true&video=v3",
        random_uuid(),
        random_uuid(),
    );
    let resp = http
        .post(url)
        .timeout(Duration::from_secs(12))
        .header("User-Agent", SHAZAM_UA)
        .header("Content-Language", "en_US")
        .json(&body)
        .send()
        .await?;
    if !resp.status().is_success() {
        return Err(RecognizeError::Status(resp.status().as_u16()));
    }
    let text = resp.text().await?;
    parse_shazam_response(&text, now)
}

/// Parses Shazam's JSON response into a [RecognizedTrack], returning `Ok(None)` when unmatched.
pub fn parse_shazam_response(
    json_str: &str,
    found_at: i64,
) -> Result<Option<RecognizedTrack>, RecognizeError> {
    let root: Value = serde_json::from_str(json_str)?;
    let Some(track) = root.get("track").and_then(Value::as_object) else {
        return Ok(None);
    };
    let Some(title) = track
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };
    let artist = track
        .get("subtitle")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let images = track.get("images").and_then(Value::as_object);
    let cover_url = images
        .and_then(|i| i.get("coverarthq").or_else(|| i.get("coverart")))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let shazam_url = track
        .get("url")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let album = track
        .get("sections")
        .and_then(Value::as_array)
        .and_then(|sections| {
            sections
                .iter()
                .filter_map(|s| s.get("metadata").and_then(Value::as_array))
                .flatten()
                .find(|m| {
                    m.get("title")
                        .and_then(Value::as_str)
                        .is_some_and(|t| t.eq_ignore_ascii_case("Album"))
                })
                .and_then(|m| m.get("text").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        });

    Ok(Some(RecognizedTrack {
        id: None,
        title: title.to_string(),
        artist,
        album,
        cover_url,
        shazam_url,
        video_id: None,
        found_at,
    }))
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

fn random_uuid() -> String {
    let mut b = [0u8; 16];
    let _ = getrandom::getrandom(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_matched_shazam_payload() {
        let raw = r#"{
            "track": {
                "title": "Instant Crush",
                "subtitle": "Daft Punk feat. Julian Casablancas",
                "url": "https://www.shazam.com/track/123",
                "images": { "coverarthq": "https://img.example/hq.jpg" },
                "sections": [
                    { "metadata": [{ "title": "Album", "text": "Random Access Memories" }] }
                ]
            }
        }"#;
        let hit = parse_shazam_response(raw, 42).unwrap().unwrap();
        assert_eq!(hit.title, "Instant Crush");
        assert_eq!(hit.artist, "Daft Punk feat. Julian Casablancas");
        assert_eq!(hit.album.as_deref(), Some("Random Access Memories"));
        assert_eq!(hit.cover_url.as_deref(), Some("https://img.example/hq.jpg"));
        assert_eq!(hit.found_at, 42);
    }

    #[test]
    fn parses_unmatched_shazam_payload_as_none() {
        assert!(parse_shazam_response(r#"{"matches":[]}"#, 0).unwrap().is_none());
    }

    #[test]
    fn fingerprints_48khz_audio_to_shazam_signature() {
        // 3 seconds of dual-tone audio at 48 kHz.
        let pcm: Vec<i16> = (0..48_000 * 3)
            .map(|i| {
                let t = i as f64 / 48_000.0;
                ((2.0 * std::f64::consts::PI * 660.0 * t).sin() * 8000.0
                    + (2.0 * std::f64::consts::PI * 1320.0 * t).sin() * 8000.0) as i16
            })
            .collect();
        let fp = fingerprint_pcm(&pcm, 48_000).unwrap();
        assert!(fp.duration_ms >= 2500);
        assert!(!fp.bytes.is_empty());
    }
}
