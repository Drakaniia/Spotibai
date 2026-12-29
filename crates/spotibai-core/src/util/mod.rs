#[allow(dead_code)]
pub(crate) mod js;
#[allow(dead_code)]
pub(crate) mod utf16;

use std::sync::LazyLock;

use regex::Regex;
use sha2::{Digest, Sha256};

/// Streaming SHA-256 helper reusing workspace `sha2` + `hex` dependencies.
#[derive(Default)]
pub struct Sha256Hasher(Sha256);

impl Sha256Hasher {
    pub fn new() -> Self {
        Self(Sha256::new())
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub fn finalize_hex(self) -> String {
        hex::encode(self.0.finalize())
    }
}

static SECRET_PARAM_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([?&](?:token|cookie|key|sig|signature|auth|pot|po_token)=)[^&\s]+").unwrap()
});

/// Strips home directory paths and sensitive query parameters before writing error logs.
pub fn redact_log_text(raw: &str) -> String {
    let mut out = SECRET_PARAM_RE.replace_all(raw, "$1[REDACTED]").into_owned();
    for var in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(var) {
            let trimmed = home.trim_end_matches(['\\', '/']);
            if trimmed.len() >= 4 {
                out = out.replace(trimmed, "~");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_bytes_and_redacts_secrets() {
        let mut h = Sha256Hasher::new();
        h.update(b"spotibai");
        assert_eq!(h.finalize_hex().len(), 64);

        let redacted = redact_log_text("GET https://example.com/a?sig=secret123&ok=1&token=abc");
        assert_eq!(
            redacted,
            "GET https://example.com/a?sig=[REDACTED]&ok=1&token=[REDACTED]"
        );
    }
}
