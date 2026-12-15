//! On-device personalized DJ mix engine driven by local TasteProfile, play history, and recs.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::catalog::CatalogService;
use crate::catalog::types::{MusicItem, Track};
use crate::library::LibraryStore;
use crate::recs::{RecsService, TasteProfile};
use crate::stats::{PlayRecord, main_artist};

const SET_SIZE: usize = 15;
const THROWBACK_AGE_MS: i64 = 14 * 24 * 3600 * 1000;
const SKIP_MS: i64 = 30_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DjVibe {
    #[default]
    ForYou,
    Favorites,
    Discovery,
    Throwback,
    Chill,
}

impl DjVibe {
    pub fn title(self) -> &'static str {
        match self {
            Self::ForYou => "For You Mix",
            Self::Favorites => "Heavy Rotation",
            Self::Discovery => "Fresh Finds",
            Self::Throwback => "Throwbacks & Deep Cuts",
            Self::Chill => "Late Night Chill",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DjSessionSet {
    pub vibe: DjVibe,
    pub title: String,
    pub commentary: String,
    pub seed_artists: Vec<String>,
    pub tracks: Vec<Track>,
}

/// Builds a personalized DJ set for `vibe`, avoiding recently played DJ track IDs in `exclude_ids`.
pub async fn build_dj_set(
    vibe: DjVibe,
    exclude_ids: &[String],
    catalog: &CatalogService,
    recs: &RecsService,
    library: &LibraryStore,
) -> Result<DjSessionSet, String> {
    let snap = library.snapshot().map_err(|e| e.to_string())?;
    let history = library.list_play_records().map_err(|e| e.to_string())?;
    let now_ms = chrono::Utc::now().timestamp_millis();
    let excluded: HashSet<&str> = exclude_ids.iter().map(String::as_str).collect();

    let (local_tracks, mut seed_artists) =
        select_local_pool(vibe, &snap.liked_songs, &history, &excluded, now_ms);

    let needs_remote = matches!(vibe, DjVibe::ForYou | DjVibe::Discovery)
        || local_tracks.len() < 6;

    let mut remote_tracks: Vec<Track> = Vec::new();
    if needs_remote {
        if let Ok(home) = recs.home(catalog.client(), library).await {
            for shelf in home.shelves {
                for item in shelf.items {
                    if let Some(track) = music_item_to_track(item) {
                        if !excluded.contains(track.video_id.as_str()) {
                            remote_tracks.push(track);
                        }
                    }
                }
            }
        }
        if remote_tracks.len() < 6 {
            if let Some(seed) = local_tracks
                .first()
                .or_else(|| snap.liked_songs.first())
                .or_else(|| history.last().map(|r| &r.track))
            {
                if let Ok(radio) = catalog.song_radio(&seed.video_id).await {
                    let taste = TasteProfile::build(&history, &snap.liked_songs, now_ms);
                    let reranked = taste.rerank(seed, radio, now_ms);
                    remote_tracks.extend(
                        reranked
                            .into_iter()
                            .filter(|t| !excluded.contains(t.video_id.as_str())),
                    );
                }
            }
        }
    }

    let combined = match vibe {
        DjVibe::Discovery => merge_tracks(remote_tracks, local_tracks, SET_SIZE),
        DjVibe::ForYou => interleave_tracks(local_tracks, remote_tracks, SET_SIZE),
        DjVibe::Favorites | DjVibe::Throwback | DjVibe::Chill => {
            merge_tracks(local_tracks, remote_tracks, SET_SIZE)
        }
    };

    let tracks = spread_artists(combined, SET_SIZE);
    if seed_artists.is_empty() {
        seed_artists = extract_seed_artists(&tracks);
    }
    let commentary = build_commentary(vibe, &seed_artists, tracks.len());

    Ok(DjSessionSet {
        vibe,
        title: vibe.title().to_string(),
        commentary,
        seed_artists,
        tracks,
    })
}

pub fn select_local_pool(
    vibe: DjVibe,
    liked: &[Track],
    history: &[PlayRecord],
    excluded: &HashSet<&str>,
    now_ms: i64,
) -> (Vec<Track>, Vec<String>) {
    let mut play_counts: HashMap<&str, (u32, u32, i64, &Track)> = HashMap::new();
    for rec in history {
        let skipped = !rec.completed && rec.listened_ms > 0 && rec.listened_ms < SKIP_MS;
        let entry = play_counts
            .entry(rec.track.video_id.as_str())
            .or_insert((0, 0, rec.played_at, &rec.track));
        entry.0 += 1;
        entry.1 += u32::from(skipped);
        entry.2 = entry.2.max(rec.played_at);
    }

    let mut scored: Vec<(f64, Track)> = Vec::new();
    let mut seen: HashSet<&str> = HashSet::new();

    for (vid, (plays, skips, last_at, track)) in &play_counts {
        if excluded.contains(*vid) || track.source.is_some() {
            continue;
        }
        let finished = plays.saturating_sub(*skips);
        if finished == 0 && *skips >= 2 {
            continue;
        }
        let age_ms = (now_ms - *last_at).max(0);
        let is_liked = liked.iter().any(|l| l.video_id == *vid);
        let score = match vibe {
            DjVibe::Favorites | DjVibe::ForYou => {
                f64::from(finished) * 2.0 + if is_liked { 3.0 } else { 0.0 }
                    - f64::from(*skips) * 1.5
            }
            DjVibe::Throwback => {
                let age_days = age_ms as f64 / (24.0 * 3600.0 * 1000.0);
                let old_bonus = if age_ms >= THROWBACK_AGE_MS { 10.0 } else { 0.0 };
                old_bonus + age_days.min(90.0) * 0.1 + if is_liked { 2.0 } else { 0.0 }
            }
            DjVibe::Chill => {
                let skip_rate = f64::from(*skips) / f64::from((*plays).max(1));
                (1.0 - skip_rate) * 5.0 + if is_liked { 1.5 } else { 0.0 }
            }
            DjVibe::Discovery => 1.0,
        };
        seen.insert(*vid);
        scored.push((score, (*track).clone()));
    }

    for track in liked {
        if excluded.contains(track.video_id.as_str())
            || track.source.is_some()
            || !seen.insert(track.video_id.as_str())
        {
            continue;
        }
        let base = match vibe {
            DjVibe::Throwback => 6.0,
            DjVibe::Favorites | DjVibe::ForYou => 3.5,
            DjVibe::Chill => 3.0,
            DjVibe::Discovery => 0.5,
        };
        scored.push((base, track.clone()));
    }

    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.video_id.cmp(&b.1.video_id)));
    let tracks: Vec<Track> = scored.into_iter().map(|(_, t)| t).collect();
    let seeds = extract_seed_artists(&tracks);
    (tracks, seeds)
}

fn music_item_to_track(item: MusicItem) -> Option<Track> {
    if item.id.trim().is_empty() {
        return None;
    }
    Some(Track {
        video_id: item.id,
        title: item.title,
        artists: item.artists,
        album: item.album,
        duration_sec: item.duration_sec,
        explicit: item.explicit,
        thumbnail: item.thumbnail,
        index: None,
        plays: None,
        set_video_id: None,
        source: None,
    })
}

fn merge_tracks(primary: Vec<Track>, secondary: Vec<Track>, limit: usize) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in primary.into_iter().chain(secondary) {
        if out.len() >= limit {
            break;
        }
        if seen.insert(t.video_id.clone()) {
            out.push(t);
        }
    }
    out
}

fn interleave_tracks(a: Vec<Track>, b: Vec<Track>, limit: usize) -> Vec<Track> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let max_len = a.len().max(b.len());
    for i in 0..max_len {
        if out.len() >= limit {
            break;
        }
        if let Some(t) = a.get(i) {
            if seen.insert(t.video_id.clone()) {
                out.push(t.clone());
            }
        }
        if out.len() >= limit {
            break;
        }
        if let Some(t) = b.get(i) {
            if seen.insert(t.video_id.clone()) {
                out.push(t.clone());
            }
        }
    }
    out
}

/// Reorders tracks greedily so the same primary artist does not repeat back-to-back when avoidable.
fn spread_artists(mut tracks: Vec<Track>, limit: usize) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::with_capacity(tracks.len().min(limit));
    while !tracks.is_empty() && out.len() < limit {
        let last_artist = out.last().map(|t| main_artist(t).to_lowercase());
        let pick = tracks
            .iter()
            .position(|t| last_artist.as_deref() != Some(&main_artist(t).to_lowercase()))
            .unwrap_or(0);
        out.push(tracks.remove(pick));
    }
    out
}

fn extract_seed_artists(tracks: &[Track]) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for t in tracks {
        let name = main_artist(t).trim();
        if !name.is_empty() && seen.insert(name.to_lowercase()) {
            out.push(name.to_string());
            if out.len() >= 3 {
                break;
            }
        }
    }
    out
}

pub fn build_commentary(vibe: DjVibe, seeds: &[String], count: usize) -> String {
    if count == 0 {
        return "Play or like a few songs first so your DJ can learn your taste.".into();
    }
    let artist_phrase = match seeds {
        [] => "your library".to_string(),
        [a] => a.clone(),
        [a, b, ..] => format!("{a} and {b}"),
    };
    match vibe {
        DjVibe::ForYou => format!(
            "Spinning up a personalized set around {artist_phrase} — {count} tracks mixing favorites with fresh picks."
        ),
        DjVibe::Favorites => format!(
            "Here is your Heavy Rotation — {count} tracks you keep coming back to, led by {artist_phrase}."
        ),
        DjVibe::Discovery => format!(
            "Switching it up with Fresh Finds inspired by {artist_phrase} — {count} tracks to explore next."
        ),
        DjVibe::Throwback => format!(
            "Digging into your Throwbacks and deep cuts — {count} songs you haven't spun lately, starting near {artist_phrase}."
        ),
        DjVibe::Chill => format!(
            "Dialing things down for Late Night Chill — {count} steady, no-skip tracks anchored by {artist_phrase}."
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: vec![ArtistRef {
                name: artist.into(),
                id: None,
            }],
            album: None,
            duration_sec: Some(200),
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn throwback_prefers_older_plays_and_respects_exclusions() {
        let now = 30 * 24 * 3600 * 1000_i64;
        let history = vec![
            PlayRecord {
                id: 1,
                track: track("old1", "Nujabes"),
                played_at: 1_000,
                listened_ms: 190_000,
                completed: true,
                context: None,
            },
            PlayRecord {
                id: 2,
                track: track("recent1", "Daft Punk"),
                played_at: now - 3600_000,
                listened_ms: 190_000,
                completed: true,
                context: None,
            },
        ];
        let excluded = HashSet::new();
        let (pool, seeds) = select_local_pool(DjVibe::Throwback, &[], &history, &excluded, now);
        assert_eq!(pool[0].video_id, "old1");
        assert_eq!(seeds[0], "Nujabes");

        let mut excl = HashSet::new();
        excl.insert("old1");
        let (filtered, _) = select_local_pool(DjVibe::Throwback, &[], &history, &excl, now);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].video_id, "recent1");
    }

    #[test]
    fn spread_artists_avoids_consecutive_same_artist() {
        let input = vec![
            track("1", "Daft Punk"),
            track("2", "Daft Punk"),
            track("3", "Nujabes"),
        ];
        let out = spread_artists(input, 10);
        assert_eq!(out[0].artists[0].name, "Daft Punk");
        assert_eq!(out[1].artists[0].name, "Nujabes");
        assert_eq!(out[2].artists[0].name, "Daft Punk");
    }

    #[test]
    fn commentary_mentions_seed_artists() {
        let text = build_commentary(DjVibe::ForYou, &["Daft Punk".into(), "Justice".into()], 12);
        assert!(text.contains("Daft Punk and Justice"));
        assert!(text.contains("12 tracks"));
    }
}
