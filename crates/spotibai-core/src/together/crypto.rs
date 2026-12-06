// Ported from OpenTune (GPL-3.0): web/app/src/together/crypto.ts (byte-for-byte wire-compatible).
// 12-char room code -> PBKDF2 lobby key & relay tag, AES-256-GCM with tag AAD,
// secp256k1 BIP-340 Schnorr signing & ECDH room-key wrapping.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use k256::elliptic_curve::sec1::ToEncodedPoint;
use k256::schnorr::SigningKey;
use k256::{PublicKey, SecretKey};
use pbkdf2::pbkdf2_hmac;
use sha2::{Digest, Sha256};

pub const ALPHABET: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
pub const CODE_LENGTH: usize = 12;
const PBKDF2_ITERATIONS: u32 = 40_000;

fn random_bytes<const N: usize>() -> [u8; N] {
    let mut buf = [0u8; N];
    getrandom::getrandom(&mut buf).expect("OS CSPRNG unavailable");
    buf
}

pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn gcm_seal(key: &[u8; 32], tag: &str, plain: &str) -> Result<String, String> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|e| e.to_string())?;
    let iv = random_bytes::<12>();
    let nonce = Nonce::from_slice(&iv);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload {
                msg: plain.as_bytes(),
                aad: tag.as_bytes(),
            },
        )
        .map_err(|e| format!("aes-gcm encrypt: {e}"))?;
    let mut all = Vec::with_capacity(12 + ciphertext.len());
    all.extend_from_slice(&iv);
    all.extend_from_slice(&ciphertext);
    Ok(B64.encode(all))
}

pub fn gcm_open(key: &[u8; 32], tag: &str, sealed: &str) -> Option<String> {
    let all = B64.decode(sealed.trim()).ok()?;
    if all.len() < 12 + 16 {
        return None;
    }
    let cipher = Aes256Gcm::new_from_slice(key).ok()?;
    let nonce = Nonce::from_slice(&all[..12]);
    let plain = cipher
        .decrypt(
            nonce,
            Payload {
                msg: &all[12..],
                aad: tag.as_bytes(),
            },
        )
        .ok()?;
    String::from_utf8(plain).ok()
}

#[derive(Clone)]
pub struct RoomCode {
    pub raw: String,
    pub tag: String,
    key: [u8; 32],
}

impl RoomCode {
    pub fn of(raw: &str) -> Self {
        let tag_hash = sha256(format!("opentune/together/tag/{raw}").as_bytes());
        let tag = hex::encode(tag_hash)[..32].to_string();
        let mut key = [0u8; 32];
        pbkdf2_hmac::<Sha256>(
            raw.as_bytes(),
            b"opentune/together/key",
            PBKDF2_ITERATIONS,
            &mut key,
        );
        Self {
            raw: raw.to_string(),
            tag,
            key,
        }
    }

    pub fn generate() -> String {
        let bytes = random_bytes::<CODE_LENGTH>();
        bytes
            .iter()
            .map(|&b| ALPHABET[(b as usize) % ALPHABET.len()] as char)
            .collect()
    }

    pub fn pretty(&self) -> String {
        format!(
            "{}-{}-{}",
            &self.raw[0..4],
            &self.raw[4..8],
            &self.raw[8..12]
        )
    }

    pub fn parse(text: &str) -> Option<String> {
        let mut value = text.trim();
        if value.is_empty() {
            return None;
        }
        let lower = value.to_ascii_lowercase();
        for prefix in [
            "https://justshivv.github.io/opentune/together/#code=",
            "https://justshivv.github.io/opentune/together#code=",
            "opentune://together/",
            "spotibai://together/",
            "spotibai://invite/",
        ] {
            if lower.starts_with(prefix) {
                value = &value[prefix.len()..];
                break;
            }
        }
        if value.contains("://") {
            return None;
        }
        if !value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c.is_ascii_whitespace() || c == '-')
        {
            return None;
        }
        let cleaned: String = value
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_uppercase())
            .collect();
        if cleaned.len() == CODE_LENGTH
            && cleaned.bytes().all(|b| ALPHABET.contains(&b))
        {
            Some(cleaned)
        } else {
            None
        }
    }

    pub fn seal(&self, plain: &str) -> Result<String, String> {
        gcm_seal(&self.key, &self.tag, plain)
    }

    pub fn open(&self, sealed: &str) -> Option<String> {
        gcm_open(&self.key, &self.tag, sealed)
    }
}

#[derive(Clone)]
pub struct RoomKey {
    bytes: [u8; 32],
    tag: String,
}

impl RoomKey {
    pub fn random(tag: impl Into<String>) -> Self {
        Self {
            bytes: random_bytes::<32>(),
            tag: tag.into(),
        }
    }

    pub fn seal(&self, plain: &str) -> Result<String, String> {
        gcm_seal(&self.bytes, &self.tag, plain)
    }

    pub fn open(&self, sealed: &str) -> Option<String> {
        gcm_open(&self.bytes, &self.tag, sealed)
    }

    pub fn wrap_for(&self, my_private: &[u8; 32], their_public_hex: &str) -> Option<String> {
        let shared = shared_secret(my_private, their_public_hex)?;
        let key = admit_key(&shared);
        gcm_seal(&key, &self.tag, &B64.encode(self.bytes)).ok()
    }

    pub fn unwrap(
        wrapped: &str,
        my_private: &[u8; 32],
        their_public_hex: &str,
        tag: &str,
    ) -> Option<Self> {
        let shared = shared_secret(my_private, their_public_hex)?;
        let key = admit_key(&shared);
        let plain = gcm_open(&key, tag, wrapped)?;
        let decoded = B64.decode(plain.trim()).ok()?;
        let bytes: [u8; 32] = decoded.try_into().ok()?;
        Some(Self {
            bytes,
            tag: tag.to_string(),
        })
    }
}

fn admit_key(shared: &[u8; 32]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"opentune/together/admit");
    hasher.update(shared);
    hasher.finalize().into()
}

/// ECDH x-coordinate on secp256k1 using compressed even-y point `02 || their_public_hex`,
/// matching OpenTune's `Schnorr.sharedSecret`.
pub fn shared_secret(private_key: &[u8; 32], public_key_hex: &str) -> Option<[u8; 32]> {
    if public_key_hex.len() != 64 {
        return None;
    }
    let x_bytes = hex::decode(public_key_hex).ok()?;
    let mut sec1 = [0u8; 33];
    sec1[0] = 0x02;
    sec1[1..].copy_from_slice(&x_bytes);
    let secret = SecretKey::from_slice(private_key).ok()?;
    let public = PublicKey::from_sec1_bytes(&sec1).ok()?;
    let shared = k256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), public.as_affine());
    let mut out = [0u8; 32];
    out.copy_from_slice(shared.raw_secret_bytes());
    Some(out)
}

#[derive(Clone)]
pub struct SessionKeys {
    pub private: [u8; 32],
    pub public_hex: String,
}

impl SessionKeys {
    pub fn generate() -> Self {
        loop {
            let candidate = random_bytes::<32>();
            if let Ok(sk) = SecretKey::from_slice(&candidate) {
                let pt = sk.public_key().to_encoded_point(true);
                let x_hex = hex::encode(&pt.as_bytes()[1..33]);
                return Self {
                    private: candidate,
                    public_hex: x_hex,
                };
            }
        }
    }

    pub fn sign_id(&self, id: &[u8; 32]) -> Result<String, String> {
        let signing_key = SigningKey::from_bytes(&self.private).map_err(|e| e.to_string())?;
        let aux = random_bytes::<32>();
        let sig = signing_key
            .sign_prehash_with_aux_rand(id, &aux)
            .map_err(|e| e.to_string())?;
        Ok(hex::encode(sig.to_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn room_code_parse_and_seal_round_trip() {
        assert_eq!(
            RoomCode::parse("k7qx m2pa-9dte").as_deref(),
            Some("K7QXM2PA9DTE")
        );
        assert_eq!(
            RoomCode::parse("https://justshivv.github.io/Opentune/together/#code=K7QX-M2PA-9DTE")
                .as_deref(),
            Some("K7QXM2PA9DTE")
        );
        assert!(RoomCode::parse("0000-1111-OOOO").is_none());
        assert!(RoomCode::parse("https://evil.example.com/K7QXM2PA9DTE").is_none());

        let code = RoomCode::of("K7QXM2PA9DTE");
        assert_eq!(code.tag.len(), 32);
        let sealed = code.seal(r#"{"t":"hello","name":"Ada"}"#).unwrap();
        assert_eq!(
            code.open(&sealed).as_deref(),
            Some(r#"{"t":"hello","name":"Ada"}"#)
        );
        let other = RoomCode::of("23456789ABCD");
        assert!(other.open(&sealed).is_none());
    }

    #[test]
    fn room_key_wrap_and_unwrap_via_ecdh() {
        let host = SessionKeys::generate();
        let guest = SessionKeys::generate();
        let code = RoomCode::of(&RoomCode::generate());
        let rk = RoomKey::random(&code.tag);

        let wrapped = rk.wrap_for(&host.private, &guest.public_hex).unwrap();
        let unwrapped = RoomKey::unwrap(&wrapped, &guest.private, &host.public_hex, &code.tag)
            .expect("guest should unwrap host's room key");
        let msg = rk.seal("hello room").unwrap();
        assert_eq!(unwrapped.open(&msg).as_deref(), Some("hello room"));
    }
}
