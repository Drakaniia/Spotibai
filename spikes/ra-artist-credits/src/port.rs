//! The Rust port of `src/lib/artistCredits.ts`.
//!
//! Replace each `unimplemented!` with the port of the source function. Return `Err` where
//! the source throws or raises: the caller gets an error there too. After changing a
//! signature, run `rust-anything refresh` to regenerate the bindings. `rust-anything diff` checks
//! behavior against what the source recorded.

#![forbid(unsafe_code)]

/// Port of `normalizedArtistName` (`src/lib/artistCredits.ts:27`).
pub fn normalized_artist_name(raw: String) -> Result<String, String> {
    let _ = &raw;
    unimplemented!("port `normalizedArtistName` from src/lib/artistCredits.ts")
}

/// Port of `isExactArtistMatch` (`src/lib/artistCredits.ts:32`).
pub fn is_exact_artist_match(answer: String, wanted: String) -> Result<bool, String> {
    let _ = (&answer, &wanted);
    unimplemented!("port `isExactArtistMatch` from src/lib/artistCredits.ts")
}

/// Port of `artistCredits` (`src/lib/artistCredits.ts:59`).
pub fn artist_credits(
    artist: String,
    artists: Vec<serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    let _ = (&artist, &artists);
    unimplemented!("port `artistCredits` from src/lib/artistCredits.ts")
}

/// Port of `creditSegments` (`src/lib/artistCredits.ts:72`).
pub fn credit_segments(
    text: String,
    credits: Vec<serde_json::Value>,
) -> Result<Vec<serde_json::Value>, String> {
    let _ = (&text, &credits);
    unimplemented!("port `creditSegments` from src/lib/artistCredits.ts")
}
