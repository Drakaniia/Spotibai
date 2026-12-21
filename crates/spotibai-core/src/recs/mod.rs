//! The home feed: Deezer recommendations seeded by the user's own listening,
//! matched to YouTube Music songs so playback stays on the YouTube path.

mod deezer;
pub mod matching;
mod mixes;
mod taste;

use std::collections::{HashMap, HashSet};

use futures_util::stream::{self, StreamExt};

use crate::catalog::types::{HomePage, MusicItem, Shelf, ShelfLayout, Track};
use crate::innertube::InnertubeClient;
use crate::library::{LibraryError, LibraryStore, SavedItem};
use crate::stats::{PlayRecord, main_artist};

pub use deezer::{DeezerClient, DeezerError, DeezerTrack};
pub use mixes::MIX_PREFIX;
pub use taste::TasteProfile;

/// Seeds shown per day, rotated through the top `SEED_POOL` artists.
const SEEDS_PER_DAY: usize = 4;
const SEED_POOL: usize = 12;
const SHELF_SIZE: usize = 10;
const CHART_SIZE: usize = 20;
/// Deezer picks searched per shelf; some find no YouTube match or were heard recently.
const CANDIDATES_PER_SHELF: usize = 14;
const SEARCH_CONCURRENCY: usize = 6;
const MATCH_CACHE_SECS: i64 = 30 * 24 * 3600;
/// Songs played this recently stay out of recommendations.
const RECENT_PLAY_MS: i64 = 14 * 24 * 3600 * 1000;
const DAY_MS: i64 = 24 * 3600 * 1000;

#[derive(Debug, thiserror::Error)]
pub enum RecsError {
    #[error(transparent)]
    Deezer(#[from] DeezerError),
    #[error(transparent)]
    Library(#[from] LibraryError),
}

#[derive(Default)]
pub struct RecsService {
    deezer: DeezerClient,
}

impl RecsService {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shelves of songs the user has not liked or played lately. Empty when
    /// Deezer gives nothing that matches on YouTube Music.
    pub async fn home(
        &self,
        yt: &InnertubeClient,
        library: &LibraryStore,
    ) -> Result<HomePage, RecsError> {
        let snapshot = library.snapshot()?;
        let history = library.list_play_records()?;
        let now_ms = chrono::Utc::now().timestamp_millis();
        let ranked = rank_artists(&snapshot.saved_artists, &snapshot.liked_songs, &history);
        let seeds = daily_seeds(ranked, now_ms.div_euclid(DAY_MS));
        let mixes = self.mixes_shelf(library, &history, &snapshot.liked_songs, now_ms)?;
        let taste = TasteProfile::build(&history, &snapshot.liked_songs, now_ms);

        let picks: Vec<(String, Vec<DeezerTrack>)> = if seeds.is_empty() {
            vec![("Top songs right now".to_owned(), self.deezer.chart().await?)]
        } else {
            let lists = futures_util::future::join_all(seeds.iter().map(|s| self.seed_picks(s, &taste))).await;
            seeds
                .iter()
                .zip(lists)
                .filter_map(|(seed, list)| Some((format!("Because you like {seed}"), list.ok()?)))
                .collect()
        };

        let mut wanted = HashSet::new();
        // Owned tracks: closures over borrowed ones are not Send-general inside a Tauri command.
        let searches: Vec<DeezerTrack> = picks
            .iter()
            .flat_map(|(_, list)| list.iter().take(CANDIDATES_PER_SHELF))
            .filter(|track| wanted.insert(track.id))
            .cloned()
            .collect();
        let resolved: HashMap<i64, MusicItem> = stream::iter(searches)
            .map(|track| resolve(yt, library, track))
            .buffer_unordered(SEARCH_CONCURRENCY)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .flatten()
            .collect();

        let mut seen: HashSet<String> = snapshot.liked_songs.iter().map(|t| t.video_id.clone()).collect();
        seen.extend(
            history
                .iter()
                .filter(|r| now_ms - r.played_at < RECENT_PLAY_MS)
                .map(|r| r.track.video_id.clone()),
        );
        let mut shelves: Vec<Shelf> = picks
            .into_iter()
            .filter_map(|(title, list)| {
                let items: Vec<MusicItem> = list
                    .iter()
                    .take(CANDIDATES_PER_SHELF)
                    .filter_map(|track| resolved.get(&track.id))
                    .filter(|item| seen.insert(item.id.clone()))
                    .take(SHELF_SIZE)
                    .cloned()
                    .collect();
                (!items.is_empty()).then_some((title, items))
            })
            .enumerate()
            .map(|(i, (title, items))| Shelf {
                title,
                strapline: None,
                layout: if i == 0 { ShelfLayout::Tracks } else { ShelfLayout::Square },
                items,
                see_all: None,
            })
            .collect();
        shelves.splice(0..0, mixes);
        Ok(HomePage { shelves, continuation: None })
    }

    /// What everyone is playing, not just this user: Deezer's country and global
    /// top songs in rank order, matched to YouTube Music. A list Deezer cannot
    /// supply is left out.
    pub async fn charts(&self, yt: &InnertubeClient, library: &LibraryStore, country_name: &str) -> Vec<Shelf> {
        let (country, global) = tokio::join!(
            self.deezer.country_top(country_name, CHART_SIZE),
            self.deezer.chart(),
        );
        let lists = [
            (format!("Top songs in {country_name}"), ShelfLayout::Tracks, country.unwrap_or_default()),
            ("Global top songs".to_owned(), ShelfLayout::Square, global.unwrap_or_default()),
        ];
        let mut shelves = Vec::new();
        for (title, layout, tracks) in lists {
            let resolved: HashMap<i64, MusicItem> = stream::iter(tracks.iter().take(CHART_SIZE).cloned())
                .map(|track| resolve(yt, library, track))
                .buffer_unordered(SEARCH_CONCURRENCY)
                .collect::<Vec<_>>()
                .await
                .into_iter()
                .flatten()
                .collect();
            let items: Vec<MusicItem> = tracks.iter().filter_map(|t| resolved.get(&t.id)).cloned().collect();
            if !items.is_empty() {
                shelves.push(Shelf { title, strapline: None, layout, items, see_all: None });
            }
        }
        shelves
    }

    /// Deezer artist radio resolved to official YouTube Music tracks for autoplay.
    pub async fn artist_radio_tracks(
        &self,
        yt: &InnertubeClient,
        library: &LibraryStore,
        artist_name: &str,
        limit: usize,
    ) -> Vec<Track> {
        let name = artist_name.trim();
        if name.is_empty() || limit == 0 {
            return Vec::new();
        }
        let Ok(Some(artist)) = self.deezer.find_artist(name).await else {
            return Vec::new();
        };
        let Ok(radio) = self.deezer.artist_radio(artist.id).await else {
            return Vec::new();
        };
        let candidates: Vec<DeezerTrack> = radio.into_iter().take(limit.saturating_add(10)).collect();
        stream::iter(candidates)
            .map(|track| resolve(yt, library, track))
            .buffered(SEARCH_CONCURRENCY)
            .collect::<Vec<_>>()
            .await
            .into_iter()
            .flatten()
            .map(|(_, item)| Track {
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
            .take(limit)
            .collect()
    }

    /// Radio picks for a seed artist, minus the artist's own songs, by artists the user plays.
    async fn seed_picks(&self, seed: &str, taste: &TasteProfile) -> Result<Vec<DeezerTrack>, DeezerError> {
        let Some(artist) = self.deezer.find_artist(seed).await? else {
            return Ok(Vec::new());
        };
        let radio = self.deezer.artist_radio(artist.id).await?;
        Ok(radio
            .into_iter()
            .filter(|t| t.artist.id != artist.id && taste.plays_artist(&t.artist.name))
            .collect())
    }
}

/// The YouTube Music song for a Deezer track. Matches and misses are cached;
/// failed searches are not, so they are retried next time.
async fn resolve(yt: &InnertubeClient, library: &LibraryStore, track: DeezerTrack) -> Option<(i64, MusicItem)> {
    let key = format!("recs:yt:{}", track.id);
    if let Ok(Some(hit)) = library.cache_get(&key, MATCH_CACHE_SECS)
        && let Ok(item) = serde_json::from_str::<Option<MusicItem>>(&hit)
    {
        return item.map(|item| (track.id, item));
    }
    let query = format!("{} {}", track.title, track.artist.name);
    let candidates = yt.spotify_import_song_search(&query).await.ok()?;
    let item = matching::best_match(&track.title, &track.artist.name, &track.album.title, candidates);
    if let Ok(json) = serde_json::to_string(&item) {
        let _ = library.cache_set(&key, &json);
    }
    item.map(|item| (track.id, item))
}

/// Artist names, most-listened first: saved artists, then liked songs, then plays.
fn rank_artists(saved: &[SavedItem], liked: &[Track], history: &[PlayRecord]) -> Vec<String> {
    let mut scores: HashMap<String, (String, u32)> = HashMap::new();
    let mut add = |name: &str, points: u32| {
        let name = name.trim();
        let key = matching::normalize(name);
        if !key.is_empty() {
            scores.entry(key).or_insert_with(|| (name.to_owned(), 0)).1 += points;
        }
    };
    for artist in saved {
        add(&artist.title, 5);
    }
    for track in liked {
        add(main_artist(track), 3);
    }
    // listened_ms 0 = history from before listen time was measured.
    for play in history.iter().filter(|p| p.completed || p.listened_ms == 0 || p.listened_ms >= 30_000) {
        add(main_artist(&play.track), 1);
    }
    let mut ranked: Vec<(String, u32)> = scores.into_values().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    ranked.into_iter().map(|(name, _)| name).collect()
}

/// A different slice of the favourite artists each day, so home does not repeat.
fn daily_seeds(mut ranked: Vec<String>, day: i64) -> Vec<String> {
    ranked.truncate(SEED_POOL);
    if ranked.is_empty() {
        return ranked;
    }
    let len = ranked.len() as i64;
    let start = (day.rem_euclid(len) * SEEDS_PER_DAY as i64 % len) as usize;
    ranked.rotate_left(start);
    ranked.truncate(SEEDS_PER_DAY);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            video_id: id.into(),
            title: id.into(),
            artists: vec![ArtistRef { name: artist.into(), id: None }],
            album: None,
            duration_sec: None,
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    fn play(artist: &str, listened_ms: i64) -> PlayRecord {
        PlayRecord {
            id: 0,
            track: track("x", artist),
            played_at: 0,
            listened_ms,
            completed: false,
            context: None,
        }
    }

    #[test]
    fn ranks_saved_then_liked_then_played_and_skips_short_plays() {
        let saved = vec![SavedItem {
            kind: "artist".into(),
            id: "UC1".into(),
            title: "Beyoncé".into(),
            subtitle: String::new(),
            thumbnail: None,
            playlist_id: None,
        }];
        let liked = vec![track("a", "Daft Punk, Pharrell Williams")];
        let history = vec![
            play("Lorde", 60_000),
            play("Lorde", 60_000),
            play("Skipped", 5_000),
            play("beyonce", 60_000),
        ];
        assert_eq!(rank_artists(&saved, &liked, &history), ["Beyoncé", "Daft Punk", "Lorde"]);
    }

    #[test]
    fn rotates_seeds_daily() {
        let ranked: Vec<String> = (0..12).map(|n| n.to_string()).collect();
        assert_eq!(daily_seeds(ranked.clone(), 0), ["0", "1", "2", "3"]);
        assert_eq!(daily_seeds(ranked.clone(), 1), ["4", "5", "6", "7"]);
        assert_eq!(daily_seeds(ranked.clone(), 3), ["0", "1", "2", "3"]);
        assert_eq!(daily_seeds(vec!["solo".into()], 7), ["solo"]);
        assert!(daily_seeds(Vec::new(), 1).is_empty());
    }
}
