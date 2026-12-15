//! Serverless Taste Blend: shareable taste cards, compatibility score, and blended playlists.

use std::collections::{HashMap, HashSet};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::catalog::types::{ArtistRef, Track};
use crate::library::{LibraryError, LibraryStore};
use crate::stats::main_artist;
use crate::together::is_youtube_id;

pub const BLEND_PREFIX: &str = "SPOTIBAI-BLEND-1:";
const MAX_CODE_BYTES: usize = 32 * 1024;
const MAX_ARTISTS: usize = 25;
const MAX_TRACKS: usize = 20;
const BLEND_PLAYLIST_LIMIT: usize = 30;
const SKIP_MS: i64 = 30_000;
const HALF_LIFE_MS: f64 = 45.0 * 24.0 * 3600.0 * 1000.0;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TasteArtist {
    pub name: String,
    /// Normalized affinity weight in 1..=1000.
    pub weight: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlendTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dur: Option<u32>,
}

impl BlendTrack {
    pub fn from_track(track: &Track) -> Option<Self> {
        if !is_youtube_id(&track.video_id) || track.source.is_some() {
            return None;
        }
        let artist = track
            .artists
            .iter()
            .map(|a| a.name.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        Some(Self {
            id: track.video_id.clone(),
            title: track.title.clone(),
            artist,
            thumb: track.thumbnail.clone(),
            dur: track.duration_sec,
        })
    }

    pub fn to_track(&self) -> Track {
        let artists = if self.artist.trim().is_empty() {
            Vec::new()
        } else {
            self.artist
                .split(',')
                .map(|s| ArtistRef {
                    name: s.trim().to_string(),
                    id: None,
                })
                .filter(|a| !a.name.is_empty())
                .collect()
        };
        Track {
            video_id: self.id.clone(),
            title: self.title.clone(),
            artists,
            album: None,
            duration_sec: self.dur,
            explicit: false,
            thumbnail: self.thumb.clone(),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TasteCard {
    pub v: u8,
    pub name: String,
    pub artists: Vec<TasteArtist>,
    pub tracks: Vec<BlendTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlendResult {
    pub my_name: String,
    pub their_name: String,
    pub match_percent: u8,
    pub summary: String,
    pub shared_artists: Vec<String>,
    pub shared_tracks: Vec<Track>,
    pub tracks: Vec<Track>,
}

pub fn build_taste_card(name: &str, library: &LibraryStore) -> Result<TasteCard, LibraryError> {
    let snap = library.snapshot()?;
    let history = library.list_play_records()?;
    let now_ms = chrono::Utc::now().timestamp_millis();

    let clean_name = sanitize_name(name);
    let mut artist_scores: HashMap<String, (String, f64)> = HashMap::new();
    let mut track_scores: HashMap<String, (Track, f64)> = HashMap::new();

    for saved in &snap.saved_artists {
        let key = norm_key(&saved.title);
        if !key.is_empty() {
            let entry = artist_scores
                .entry(key)
                .or_insert_with(|| (saved.title.trim().to_string(), 0.0));
            entry.1 += 3.0;
        }
    }

    for track in &snap.liked_songs {
        let artist = main_artist(track);
        let key = norm_key(artist);
        if !key.is_empty() {
            let entry = artist_scores
                .entry(key)
                .or_insert_with(|| (artist.trim().to_string(), 0.0));
            entry.1 += 2.5;
        }
        if is_youtube_id(&track.video_id) && track.source.is_none() {
            let entry = track_scores
                .entry(track.video_id.clone())
                .or_insert_with(|| (track.clone(), 0.0));
            entry.1 += 3.0;
        }
    }

    for rec in &history {
        let skipped = !rec.completed && rec.listened_ms > 0 && rec.listened_ms < SKIP_MS;
        if skipped {
            continue;
        }
        let age = (now_ms - rec.played_at).max(0) as f64;
        let w = 0.5_f64.powf(age / HALF_LIFE_MS);
        let artist = main_artist(&rec.track);
        let key = norm_key(artist);
        if !key.is_empty() {
            let entry = artist_scores
                .entry(key)
                .or_insert_with(|| (artist.trim().to_string(), 0.0));
            entry.1 += w;
        }
        if is_youtube_id(&rec.track.video_id) && rec.track.source.is_none() {
            let entry = track_scores
                .entry(rec.track.video_id.clone())
                .or_insert_with(|| (rec.track.clone(), 0.0));
            entry.1 += w;
        }
    }

    let mut ranked_artists: Vec<(String, f64)> = artist_scores.into_values().collect();
    ranked_artists.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let max_score = ranked_artists.first().map(|(_, s)| *s).unwrap_or(1.0).max(0.001);
    let artists = ranked_artists
        .into_iter()
        .take(MAX_ARTISTS)
        .map(|(n, s)| TasteArtist {
            name: n,
            weight: ((s / max_score) * 1000.0).round().clamp(1.0, 1000.0) as u16,
        })
        .collect();

    let mut ranked_tracks: Vec<(Track, f64)> = track_scores.into_values().collect();
    ranked_tracks.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.video_id.cmp(&b.0.video_id)));
    let tracks = ranked_tracks
        .into_iter()
        .filter_map(|(t, _)| BlendTrack::from_track(&t))
        .take(MAX_TRACKS)
        .collect();

    Ok(TasteCard {
        v: 1,
        name: clean_name,
        artists,
        tracks,
    })
}

pub fn encode_taste_card(card: &TasteCard) -> Result<String, String> {
    let json = serde_json::to_vec(card).map_err(|e| format!("encode taste card: {e}"))?;
    Ok(format!("{BLEND_PREFIX}{}", URL_SAFE_NO_PAD.encode(json)))
}

pub fn decode_taste_card(raw: &str) -> Result<TasteCard, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Paste a friend's Blend code first.".into());
    }
    if trimmed.len() > MAX_CODE_BYTES {
        return Err("Blend code is too large.".into());
    }
    let payload = if let Some(rest) = trimmed.strip_prefix(BLEND_PREFIX) {
        rest.trim()
    } else if let Some(idx) = trimmed.find(BLEND_PREFIX) {
        trimmed[idx + BLEND_PREFIX.len()..]
            .split(|c: char| c.is_whitespace() || c == '&' || c == '#')
            .next()
            .unwrap_or("")
    } else {
        return Err("Unrecognized Blend code. It should start with SPOTIBAI-BLEND-1:.".into());
    };

    let bytes = URL_SAFE_NO_PAD
        .decode(payload)
        .map_err(|_| "Blend code is malformed or incomplete.".to_string())?;
    let mut card: TasteCard =
        serde_json::from_slice(&bytes).map_err(|_| "Blend code could not be parsed.".to_string())?;
    if card.v != 1 {
        return Err(format!("Unsupported Blend code version: {}", card.v));
    }
    card.name = sanitize_name(&card.name);
    card.artists.truncate(MAX_ARTISTS);
    card.tracks.retain(|t| is_youtube_id(&t.id));
    card.tracks.truncate(MAX_TRACKS);
    if card.artists.is_empty() && card.tracks.is_empty() {
        return Err("This Blend code has no listening data yet.".into());
    }
    Ok(card)
}

pub fn compute_blend(mine: &TasteCard, theirs: &TasteCard) -> BlendResult {
    let my_artists: HashMap<String, (String, f64)> = mine
        .artists
        .iter()
        .filter_map(|a| {
            let k = norm_key(&a.name);
            (!k.is_empty()).then_some((k, (a.name.clone(), f64::from(a.weight.max(1)))))
        })
        .collect();
    let their_artists: HashMap<String, (String, f64)> = theirs
        .artists
        .iter()
        .filter_map(|a| {
            let k = norm_key(&a.name);
            (!k.is_empty()).then_some((k, (a.name.clone(), f64::from(a.weight.max(1)))))
        })
        .collect();

    let mut dot = 0.0_f64;
    let mut shared_scored: Vec<(String, f64)> = Vec::new();
    for (k, (name, w1)) in &my_artists {
        if let Some((_, w2)) = their_artists.get(k) {
            dot += w1 * w2;
            shared_scored.push((name.clone(), w1 + w2));
        }
    }
    let norm1 = my_artists.values().map(|(_, w)| w * w).sum::<f64>().sqrt();
    let norm2 = their_artists.values().map(|(_, w)| w * w).sum::<f64>().sqrt();
    let artist_cosine = if norm1 > 0.0 && norm2 > 0.0 {
        (dot / (norm1 * norm2)).clamp(0.0, 1.0)
    } else {
        0.0
    };

    shared_scored.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let shared_artist_keys: HashSet<String> = shared_scored.iter().map(|(n, _)| norm_key(n)).collect();
    let shared_artists: Vec<String> = shared_scored.into_iter().map(|(n, _)| n).collect();

    let their_ids: HashSet<&str> = theirs.tracks.iter().map(|t| t.id.as_str()).collect();
    let shared_tracks: Vec<Track> = mine
        .tracks
        .iter()
        .filter(|t| their_ids.contains(t.id.as_str()))
        .map(BlendTrack::to_track)
        .collect();

    let track_union = mine
        .tracks
        .iter()
        .map(|t| t.id.as_str())
        .chain(theirs.tracks.iter().map(|t| t.id.as_str()))
        .collect::<HashSet<_>>()
        .len();
    let track_jaccard = if track_union > 0 {
        shared_tracks.len() as f64 / track_union as f64
    } else {
        0.0
    };

    // Weighted blend: artist taste similarity drives 75%, exact shared songs boost up to 25%.
    let raw_score = if my_artists.is_empty() || their_artists.is_empty() {
        track_jaccard
    } else {
        0.75 * artist_cosine + 0.25 * track_jaccard.max(artist_cosine * 0.6)
    };
    let match_percent = (raw_score * 100.0).round().clamp(0.0, 100.0) as u8;

    let mut tracks = Vec::new();
    let mut seen = HashSet::new();

    // 1. Exact shared favorites first.
    for t in &shared_tracks {
        if seen.insert(t.video_id.clone()) {
            tracks.push(t.clone());
        }
    }

    // 2. Tracks by shared artists from either side.
    for t in mine.tracks.iter().chain(theirs.tracks.iter()) {
        if tracks.len() >= BLEND_PLAYLIST_LIMIT {
            break;
        }
        let artist_match = t
            .artist
            .split(',')
            .any(|part| shared_artist_keys.contains(&norm_key(part)));
        if artist_match && seen.insert(t.id.clone()) {
            tracks.push(t.to_track());
        }
    }

    // 3. Interleave signature tracks from both listeners.
    let max_len = mine.tracks.len().max(theirs.tracks.len());
    for i in 0..max_len {
        if tracks.len() >= BLEND_PLAYLIST_LIMIT {
            break;
        }
        if let Some(t) = mine.tracks.get(i) {
            if seen.insert(t.id.clone()) {
                tracks.push(t.to_track());
            }
        }
        if tracks.len() >= BLEND_PLAYLIST_LIMIT {
            break;
        }
        if let Some(t) = theirs.tracks.get(i) {
            if seen.insert(t.id.clone()) {
                tracks.push(t.to_track());
            }
        }
    }

    let summary = blend_summary(match_percent, shared_artists.first().map(String::as_str));

    BlendResult {
        my_name: mine.name.clone(),
        their_name: theirs.name.clone(),
        match_percent,
        summary,
        shared_artists,
        shared_tracks,
        tracks,
    }
}

fn blend_summary(pct: u8, top_shared: Option<&str>) -> String {
    let tier = match pct {
        85..=100 => "Same wavelength",
        65..=84 => "Strong overlap",
        40..=64 => "Balanced mix",
        15..=39 => "Fresh contrast",
        _ => "Two different worlds",
    };
    match top_shared {
        Some(artist) => format!("{tier} · Bonded over {artist}"),
        None => tier.to_string(),
    }
}

fn sanitize_name(raw: &str) -> String {
    let cleaned = raw.trim();
    if cleaned.is_empty() {
        "Listener".into()
    } else {
        cleaned.chars().take(30).collect()
    }
}

fn norm_key(raw: &str) -> String {
    raw.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_card(name: &str, artists: &[(&str, u16)], tracks: &[(&str, &str, &str)]) -> TasteCard {
        TasteCard {
            v: 1,
            name: name.into(),
            artists: artists
                .iter()
                .map(|(n, w)| TasteArtist {
                    name: (*n).into(),
                    weight: *w,
                })
                .collect(),
            tracks: tracks
                .iter()
                .map(|(id, title, artist)| BlendTrack {
                    id: (*id).into(),
                    title: (*title).into(),
                    artist: (*artist).into(),
                    thumb: None,
                    dur: Some(200),
                })
                .collect(),
        }
    }

    #[test]
    fn taste_card_code_roundtrips_and_rejects_bad_input() {
        let card = sample_card(
            "Alex",
            &[("Daft Punk", 1000), ("Justice", 600)],
            &[("dQw4w9WgXcQ", "One More Time", "Daft Punk")],
        );
        let code = encode_taste_card(&card).unwrap();
        assert!(code.starts_with(BLEND_PREFIX));
        assert_eq!(decode_taste_card(&code).unwrap(), card);
        assert!(decode_taste_card("not-a-code").is_err());
        assert!(decode_taste_card("").is_err());
    }

    #[test]
    fn identical_cards_score_100_and_disjoint_score_0() {
        let a = sample_card(
            "Alex",
            &[("Daft Punk", 1000), ("Nujabes", 700)],
            &[
                ("aaaaaaaaaaa", "Track A", "Daft Punk"),
                ("bbbbbbbbbbb", "Track B", "Nujabes"),
            ],
        );
        let same = compute_blend(&a, &a);
        assert_eq!(same.match_percent, 100);
        assert_eq!(same.shared_artists.len(), 2);
        assert_eq!(same.shared_tracks.len(), 2);

        let b = sample_card(
            "Sam",
            &[("Radiohead", 1000)],
            &[("ccccccccccc", "Track C", "Radiohead")],
        );
        let diff = compute_blend(&a, &b);
        assert_eq!(diff.match_percent, 0);
        assert!(diff.shared_artists.is_empty());
        assert_eq!(diff.tracks.len(), 3);
    }

    #[test]
    fn interleaves_shared_tracks_first_then_both_sides() {
        let a = sample_card(
            "Alex",
            &[("Daft Punk", 1000), ("Justice", 500)],
            &[
                ("shared11111", "Shared Song", "Daft Punk"),
                ("alexonly111", "Alex Song", "Justice"),
            ],
        );
        let b = sample_card(
            "Sam",
            &[("Daft Punk", 900), ("Parcels", 600)],
            &[
                ("shared11111", "Shared Song", "Daft Punk"),
                ("samonly1111", "Sam Song", "Parcels"),
            ],
        );
        let res = compute_blend(&a, &b);
        assert!(res.match_percent > 50);
        assert_eq!(res.shared_artists, vec!["Daft Punk".to_string()]);
        assert_eq!(res.tracks[0].video_id, "shared11111");
        assert_eq!(res.tracks.len(), 3);
    }
}
