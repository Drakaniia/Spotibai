// Derived from OpenTune core/src/main/java/com/opentune/data/innertube/potoken/JavaScriptUtil.kt
// and PoTokenWebView.kt (GPL-3.0). Modified 2026-12-05 for Spotibai.

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

pub const GOOGLE_API_KEY: &str = "AIzaSyDyT5W0Jh49F30Pqqtyfdf7pDLFKLJoAnw";
pub const REQUEST_KEY: &str = "O43z0dpjhgX20SCx4KAo";
pub const BOTGUARD_CREATE_URL: &str = "https://www.youtube.com/api/jnn/v1/Create";
pub const BOTGUARD_GENERATE_IT_URL: &str = "https://www.youtube.com/api/jnn/v1/GenerateIT";
pub const BOTGUARD_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.3";

#[derive(Debug, Error)]
pub enum PoTokenError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid botguard response: {0}")]
    InvalidResponse(String),
    #[error("base64 decode error: {0}")]
    Base64(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoTokenPair {
    pub player_request_po_token: String,
    pub streaming_data_po_token: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityToken {
    pub token_bytes: Vec<u8>,
    pub expires_in_secs: i64,
}

/// Fetches BotGuard challenge from Google's jnn Create endpoint and returns the parsed JSON
/// ready to pass directly into `runBotGuard(data)` in `po_token.html`.
pub async fn fetch_challenge(http: &reqwest::Client) -> Result<Value, PoTokenError> {
    let body = botguard_post(http, BOTGUARD_CREATE_URL, format!("[ \"{REQUEST_KEY}\" ]")).await?;
    parse_challenge_data(&body)
}

/// Exchanges the BotGuard snapshot response for an integrity token.
pub async fn generate_integrity_token(
    http: &reqwest::Client,
    botguard_response: &str,
) -> Result<IntegrityToken, PoTokenError> {
    let payload = serde_json::to_string(&json!([REQUEST_KEY, botguard_response]))?;
    let body = botguard_post(http, BOTGUARD_GENERATE_IT_URL, payload).await?;
    parse_integrity_token_data(&body)
}

async fn botguard_post(
    http: &reqwest::Client,
    url: &str,
    body: String,
) -> Result<String, PoTokenError> {
    let resp = http
        .post(url)
        .header("User-Agent", BOTGUARD_USER_AGENT)
        .header("Accept", "application/json")
        .header("Content-Type", "application/json+protobuf")
        .header("x-goog-api-key", GOOGLE_API_KEY)
        .header("x-user-agent", "grpc-web-javascript/0.1")
        .body(body)
        .send()
        .await?;
    let status = resp.status();
    let text = resp.text().await?;
    if !status.is_success() || text.is_empty() {
        return Err(PoTokenError::InvalidResponse(format!(
            "HTTP {status}, empty={}",
            text.is_empty()
        )));
    }
    Ok(text)
}

pub fn parse_challenge_data(raw: &str) -> Result<Value, PoTokenError> {
    let scrambled: Value = serde_json::from_str(raw)?;
    let arr = scrambled
        .as_array()
        .ok_or_else(|| PoTokenError::InvalidResponse("expected top-level array".into()))?;

    let challenge_owned: Value;
    let challenge = if arr.len() > 1 && arr[1].is_string() {
        let s = arr[1].as_str().unwrap_or_default();
        let descrambled = descramble(s)?;
        challenge_owned = serde_json::from_str(&descrambled)?;
        challenge_owned
            .as_array()
            .ok_or_else(|| PoTokenError::InvalidResponse("descrambled is not array".into()))?
    } else {
        arr.first()
            .and_then(Value::as_array)
            .ok_or_else(|| PoTokenError::InvalidResponse("missing challenge array".into()))?
    };

    let get_str = |idx: usize| -> Result<&str, PoTokenError> {
        challenge
            .get(idx)
            .and_then(Value::as_str)
            .ok_or_else(|| PoTokenError::InvalidResponse(format!("missing string at [{idx}]")))
    };

    let find_first_str = |idx: usize| -> Value {
        challenge
            .get(idx)
            .and_then(Value::as_array)
            .and_then(|a| a.iter().find(|v| v.is_string()))
            .cloned()
            .unwrap_or(Value::Null)
    };

    Ok(json!({
        "messageId": get_str(0)?,
        "interpreterJavascript": {
            "privateDoNotAccessOrElseSafeScriptWrappedValue": find_first_str(1),
            "privateDoNotAccessOrElseTrustedResourceUrlWrappedValue": find_first_str(2),
        },
        "interpreterHash": get_str(3)?,
        "program": get_str(4)?,
        "globalName": get_str(5)?,
        "clientExperimentsStateBlob": get_str(7)?,
    }))
}

pub fn parse_integrity_token_data(raw: &str) -> Result<IntegrityToken, PoTokenError> {
    let val: Value = serde_json::from_str(raw)?;
    let arr = val
        .as_array()
        .ok_or_else(|| PoTokenError::InvalidResponse("expected integrity array".into()))?;
    let b64 = arr
        .first()
        .and_then(Value::as_str)
        .ok_or_else(|| PoTokenError::InvalidResponse("missing integrity token string".into()))?;
    let expires = arr
        .get(1)
        .and_then(Value::as_i64)
        .ok_or_else(|| PoTokenError::InvalidResponse("missing expiration".into()))?;
    Ok(IntegrityToken {
        token_bytes: yt_base64_decode(b64)?,
        expires_in_secs: expires,
    })
}

pub fn descramble(scrambled: &str) -> Result<String, PoTokenError> {
    let bytes: Vec<u8> = yt_base64_decode(scrambled)?
        .into_iter()
        .map(|b| b.wrapping_add(97))
        .collect();
    String::from_utf8(bytes).map_err(|e| PoTokenError::InvalidResponse(e.to_string()))
}

pub fn yt_base64_decode(input: &str) -> Result<Vec<u8>, PoTokenError> {
    let mut s: String = input
        .chars()
        .map(|c| match c {
            '-' => '+',
            '_' => '/',
            '.' => '=',
            _ => c,
        })
        .collect();
    while s.len() % 4 != 0 {
        s.push('=');
    }
    BASE64_STD
        .decode(s.as_bytes())
        .map_err(|e| PoTokenError::Base64(e.to_string()))
}

/// Converts a minted Uint8Array byte slice to YouTube's URL-safe base64 poToken format.
pub fn bytes_to_potoken(bytes: &[u8]) -> String {
    BASE64_STD
        .encode(bytes)
        .replace('+', "-")
        .replace('/', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descramble_and_base64_roundtrip() {
        let plain = r#"["msg",["js"],null,"hash","prog","gn",null,"blob"]"#;
        let shifted: Vec<u8> = plain.bytes().map(|b| b.wrapping_sub(97)).collect();
        let encoded = BASE64_STD
            .encode(&shifted)
            .replace('+', "-")
            .replace('/', "_")
            .replace('=', ".");
        let raw = serde_json::to_string(&json!([null, encoded])).unwrap();
        let parsed = parse_challenge_data(&raw).unwrap();
        assert_eq!(parsed["messageId"], "msg");
        assert_eq!(parsed["globalName"], "gn");
        assert_eq!(
            parsed["interpreterJavascript"]["privateDoNotAccessOrElseSafeScriptWrappedValue"],
            "js"
        );
    }

    #[test]
    fn bytes_to_potoken_uses_url_safe_chars() {
        // bytes [251, 255] -> standard base64 "+/8=" -> url-safe "-_8="
        assert_eq!(bytes_to_potoken(&[251, 255]), "-_8=");
    }
}
