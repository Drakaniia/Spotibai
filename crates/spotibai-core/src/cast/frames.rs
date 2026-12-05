// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/cast/Chromecast.kt (CastFrames). Modified for Spotibai, 2026-12-05.

//! The Cast protocol's message, by hand: a protobuf with the protocol version,
//! who it's from and to, the namespace, and a UTF-8 payload. Only the string
//! payload is used, so that's all this reads and writes. On the wire each
//! message is preceded by its length as a 4-byte big-endian integer.

/// The largest message accepted from a device.
pub const MAX_FRAME: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub source: String,
    pub destination: String,
    pub namespace: String,
    pub payload: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("truncated frame")]
    Truncated,
    #[error("unknown wire type {0}")]
    WireType(u64),
    #[error("varint too long")]
    Varint,
    #[error("payload is not UTF-8")]
    Utf8,
}

/// A `CastMessage` with protocol_version CASTV2_1_0 and a STRING payload.
pub fn encode(source: &str, destination: &str, namespace: &str, payload: &str) -> Vec<u8> {
    let mut out =
        Vec::with_capacity(16 + source.len() + destination.len() + namespace.len() + payload.len());
    out.extend_from_slice(&[0x08, 0x00]); // protocol_version = CASTV2_1_0
    string(&mut out, 2, source);
    string(&mut out, 3, destination);
    string(&mut out, 4, namespace);
    out.extend_from_slice(&[0x28, 0x00]); // payload_type = STRING
    string(&mut out, 6, payload);
    out
}

/// [encode] with the 4-byte big-endian length prefix, ready for the socket.
pub fn encode_prefixed(source: &str, destination: &str, namespace: &str, payload: &str) -> Vec<u8> {
    let body = encode(source, destination, namespace, payload);
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&(body.len() as u32).to_be_bytes());
    out.extend_from_slice(&body);
    out
}

pub fn decode(bytes: &[u8]) -> Result<Frame, FrameError> {
    let mut i = 0usize;
    let mut source = None;
    let mut destination = None;
    let mut namespace = None;
    let mut payload = None;
    while i < bytes.len() {
        let key = varint(bytes, &mut i)?;
        let field = key >> 3;
        match key & 7 {
            0 => {
                varint(bytes, &mut i)?;
            }
            1 => skip(bytes, &mut i, 8)?,
            2 => {
                let length = varint(bytes, &mut i)? as usize;
                let end = i.checked_add(length).ok_or(FrameError::Truncated)?;
                let raw = bytes.get(i..end).ok_or(FrameError::Truncated)?;
                i = end;
                let slot = match field {
                    2 => &mut source,
                    3 => &mut destination,
                    4 => &mut namespace,
                    6 => &mut payload,
                    // payload_binary and anything newer: not used.
                    _ => continue,
                };
                *slot = Some(std::str::from_utf8(raw).map_err(|_| FrameError::Utf8)?.to_owned());
            }
            5 => skip(bytes, &mut i, 4)?,
            other => return Err(FrameError::WireType(other)),
        }
    }
    Ok(Frame {
        source: source.unwrap_or_default(),
        destination: destination.unwrap_or_default(),
        namespace: namespace.unwrap_or_default(),
        payload,
    })
}

fn varint(bytes: &[u8], i: &mut usize) -> Result<u64, FrameError> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *bytes.get(*i).ok_or(FrameError::Truncated)?;
        *i += 1;
        if shift >= 64 {
            return Err(FrameError::Varint);
        }
        result |= u64::from(b & 0x7f) << shift;
        if b & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
    }
}

fn skip(bytes: &[u8], i: &mut usize, n: usize) -> Result<(), FrameError> {
    if bytes.len() < *i + n {
        return Err(FrameError::Truncated);
    }
    *i += n;
    Ok(())
}

fn string(out: &mut Vec<u8>, field: u8, value: &str) {
    out.push((field << 3) | 2);
    let mut v = value.len();
    while v >= 0x80 {
        out.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
    out.extend_from_slice(value.as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_exact_protobuf_bytes() {
        let bytes = encode("s", "r", "ns", "{}");
        assert_eq!(
            bytes,
            vec![
                0x08, 0x00, // version
                0x12, 1, b's', // source
                0x1a, 1, b'r', // destination
                0x22, 2, b'n', b's', // namespace
                0x28, 0x00, // payload type
                0x32, 2, b'{', b'}', // payload
            ]
        );
    }

    #[test]
    fn round_trips_long_payloads_with_multibyte_lengths() {
        let payload = format!("{{\"title\":\"{}\"}}", "é".repeat(300));
        let bytes = encode(
            "sender-0",
            "receiver-0",
            "urn:x-cast:com.google.cast.media",
            &payload,
        );
        let frame = decode(&bytes).unwrap();
        assert_eq!(frame.source, "sender-0");
        assert_eq!(frame.destination, "receiver-0");
        assert_eq!(frame.namespace, "urn:x-cast:com.google.cast.media");
        assert_eq!(frame.payload.as_deref(), Some(payload.as_str()));
    }

    #[test]
    fn prefix_is_big_endian_body_length() {
        let framed = encode_prefixed("a", "b", "c", "d");
        let len = u32::from_be_bytes(framed[..4].try_into().unwrap()) as usize;
        assert_eq!(len, framed.len() - 4);
        assert_eq!(decode(&framed[4..]).unwrap().payload.as_deref(), Some("d"));
    }

    #[test]
    fn skips_unknown_fields_and_binary_payloads() {
        let mut bytes = encode("a", "b", "c", "x");
        bytes.extend_from_slice(&[0x3a, 2, 0xff, 0xfe]); // field 7, payload_binary
        bytes.extend_from_slice(&[0x45, 1, 2, 3, 4]); // field 8, fixed32
        bytes.extend_from_slice(&[0x49, 0, 0, 0, 0, 0, 0, 0, 0]); // field 9, fixed64
        let frame = decode(&bytes).unwrap();
        assert_eq!(frame.payload.as_deref(), Some("x"));
    }

    #[test]
    fn rejects_truncated_input() {
        let bytes = encode("sender", "receiver", "ns", "payload");
        assert_eq!(decode(&bytes[..bytes.len() - 3]), Err(FrameError::Truncated));
        assert_eq!(decode(&[0x0b]), Err(FrameError::WireType(3)));
    }
}
