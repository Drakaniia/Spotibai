// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/data/history/{History,Wrapped,Streaks}.kt. Modified for Spotibai, 2026-12-05.
//! Listening stats behind Wrapped, Replay and Home's streak badges. Everything is computed on the
//! device from `play_history`; nothing is sent anywhere.

mod recorder;
mod replay;
mod streaks;
mod wrapped;

use std::collections::HashMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, TimeZone, Timelike};
use serde::{Deserialize, Serialize};

use crate::catalog::types::{Track, TrackSource};

pub use recorder::{ListenRecorder, counts_after_ms, is_live_radio};
pub use replay::{ReplayRange, ReplaySummary, member_since, replay};
pub use streaks::{Badge, badges, day_streak};
pub use wrapped::{Clock, MonthMinutes, WrappedPeriod, WrappedSummary, wrapped, wrapped_window};

/// A record with no measured listen counts as this much; most songs run about three minutes.
pub const GUESSED_MS: i64 = 3 * 60_000;

/// One stored listen: a track heard long enough to count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayRecord {
    pub id: i64,
    pub track: Track,
    /// Wall-clock start of the listen, ms since the epoch.
    pub played_at: i64,
    /// Time actually heard; 0 = not measured (history kept before listened time was recorded).
    pub listened_ms: i64,
    /// Played through to the end.
    pub completed: bool,
    /// What it was played from (the queue's source title: an album, "Replay", a radio...).
    pub context: Option<String>,
}

/// One line of a ranking: a song, artist, album or genre with what it took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopEntry {
    /// The grouping key: video id, main artist name, album name or genre.
    pub key: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
    pub plays: u32,
    pub listened_ms: i64,
    pub minutes: i64,
    /// A track to play for this entry (the first listen of the group), when it has one.
    pub track: Option<Track>,
    /// Artist channel id (artists) or album browse id (albums), to open its page.
    pub browse_id: Option<String>,
}

/// What a record counts for: the measured time, else the track's length, else three minutes.
pub fn listened_ms(r: &PlayRecord) -> i64 {
    if r.listened_ms > 0 {
        r.listened_ms
    } else {
        r.track
            .duration_sec
            .filter(|d| *d > 0)
            .map(|d| i64::from(d) * 1000)
            .unwrap_or(GUESSED_MS)
    }
}

pub(crate) fn minutes_of(ms: i64) -> i64 {
    ms.max(0) / 60_000
}

/// "Arijit Singh, Shreya Ghoshal" counts for Arijit Singh, like Replay.
pub fn main_artist_name(name: &str) -> &str {
    let first = name.split(',').next().unwrap_or("");
    first.split(" & ").next().unwrap_or("").trim()
}

/// The main (first-billed) artist of a track, by name.
pub fn main_artist(track: &Track) -> &str {
    track.artists.first().map(|a| main_artist_name(&a.name)).unwrap_or("")
}

fn main_artist_id(track: &Track) -> Option<String> {
    let first = track.artists.first()?;
    // The id is theirs only when the credit names them alone.
    (main_artist_name(&first.name) == first.name.trim())
        .then(|| first.id.clone())
        .flatten()
}

fn artist_line(track: &Track) -> String {
    track
        .artists
        .iter()
        .map(|a| a.name.trim())
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn album_name(track: &Track) -> Option<&str> {
    track
        .album
        .as_ref()
        .map(|a| a.name.trim())
        .filter(|n| !n.is_empty())
}

/// Groups records by `key` (blank keys dropped), keeping first-seen order for ties.
fn group_by<'a>(
    records: &[&'a PlayRecord],
    key: impl Fn(&PlayRecord) -> Option<String>,
) -> Vec<(String, Vec<&'a PlayRecord>)> {
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<(String, Vec<&'a PlayRecord>)> = Vec::new();
    for r in records {
        let Some(k) = key(r).filter(|k| !k.trim().is_empty()) else {
            continue;
        };
        match index.get(&k) {
            Some(&i) => groups[i].1.push(r),
            None => {
                index.insert(k.clone(), groups.len());
                groups.push((k, vec![r]));
            }
        }
    }
    groups
}

fn total_ms(list: &[&PlayRecord]) -> i64 {
    list.iter().map(|r| listened_ms(r)).sum()
}

/// Most plays first, then most time.
fn rank(groups: &mut [(String, Vec<&PlayRecord>)]) {
    groups.sort_by(|a, b| {
        b.1.len()
            .cmp(&a.1.len())
            .then_with(|| total_ms(&b.1).cmp(&total_ms(&a.1)))
    });
}

#[derive(Clone, Copy)]
enum EntryKind {
    Song,
    Artist,
    Album,
}

fn entry(kind: EntryKind, key: &str, list: &[&PlayRecord]) -> TopEntry {
    let first = list[0];
    let ms = total_ms(list);
    let (title, subtitle, browse_id) = match kind {
        EntryKind::Song => (first.track.title.clone(), artist_line(&first.track), None),
        EntryKind::Artist => {
            let distinct = list
                .iter()
                .map(|r| r.track.video_id.as_str())
                .collect::<std::collections::HashSet<_>>()
                .len();
            let id = list.iter().find_map(|r| main_artist_id(&r.track));
            (
                key.to_string(),
                format!("{distinct} {}", if distinct == 1 { "song" } else { "songs" }),
                id,
            )
        }
        EntryKind::Album => (
            key.to_string(),
            main_artist(&first.track).to_string(),
            list.iter()
                .find_map(|r| r.track.album.as_ref().and_then(|a| a.id.clone())),
        ),
    };
    TopEntry {
        key: key.to_string(),
        title,
        subtitle,
        thumbnail: list.iter().find_map(|r| r.track.thumbnail.clone()),
        plays: list.len() as u32,
        listened_ms: ms,
        minutes: minutes_of(ms),
        track: Some(first.track.clone()),
        browse_id,
    }
}

fn top_songs(window: &[&PlayRecord], take: usize) -> Vec<TopEntry> {
    let mut g = group_by(window, |r| Some(r.track.video_id.clone()));
    rank(&mut g);
    g.iter().take(take).map(|(k, l)| entry(EntryKind::Song, k, l)).collect()
}

fn top_artists(window: &[&PlayRecord], take: usize) -> Vec<TopEntry> {
    let mut g = group_by(window, |r| Some(main_artist(&r.track).to_string()));
    rank(&mut g);
    g.iter().take(take).map(|(k, l)| entry(EntryKind::Artist, k, l)).collect()
}

fn top_albums(window: &[&PlayRecord], take: usize) -> Vec<TopEntry> {
    let mut g = group_by(window, |r| album_name(&r.track).map(str::to_string));
    rank(&mut g);
    g.iter().take(take).map(|(k, l)| entry(EntryKind::Album, k, l)).collect()
}

/// Each listen goes under its main artist's genre ([genre_of], from the metadata cache); genres
/// with no known artist are left out, nothing is guessed.
pub fn top_genres(
    window: &[&PlayRecord],
    genre_of: &dyn Fn(&str) -> Option<String>,
    take: usize,
) -> Vec<TopEntry> {
    let mut cache: HashMap<String, Option<String>> = HashMap::new();
    let mut g = group_by(window, |r| {
        let artist = main_artist(&r.track);
        if artist.is_empty() {
            return None;
        }
        cache
            .entry(artist.to_string())
            .or_insert_with(|| genre_of(artist).map(|g| g.trim().to_string()))
            .clone()
    });
    // One genre whatever its case.
    let mut merged: Vec<(String, Vec<&PlayRecord>)> = Vec::new();
    for (name, list) in g.drain(..) {
        match merged.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(&name)) {
            Some((_, l)) => l.extend(list),
            None => merged.push((name, list)),
        }
    }
    rank(&mut merged);
    merged
        .iter()
        .take(take)
        .map(|(name, list)| {
            let ms = total_ms(list);
            let artists = list
                .iter()
                .map(|r| main_artist(&r.track))
                .collect::<std::collections::HashSet<_>>()
                .len();
            TopEntry {
                key: name.to_lowercase(),
                title: name.clone(),
                subtitle: format!("{artists} {}", if artists == 1 { "artist" } else { "artists" }),
                thumbnail: list.iter().find_map(|r| r.track.thumbnail.clone()),
                plays: list.len() as u32,
                listened_ms: ms,
                minutes: minutes_of(ms),
                track: None,
                browse_id: None,
            }
        })
        .collect()
}

// ---- Calendar helpers (in the device's time zone) ----

pub(crate) fn local<Tz: TimeZone>(tz: &Tz, ms: i64) -> DateTime<Tz> {
    tz.timestamp_millis_opt(ms)
        .earliest()
        .unwrap_or_else(|| tz.timestamp_millis_opt(0).unwrap())
}

/// Start of the local day `date`, as ms since the epoch.
pub(crate) fn start_of<Tz: TimeZone>(tz: &Tz, date: NaiveDate) -> i64 {
    let midnight = date.and_hms_opt(0, 0, 0).unwrap();
    match tz.from_local_datetime(&midnight).earliest() {
        Some(dt) => dt.timestamp_millis(),
        // A day that skips midnight (DST at 00:00): its first existing hour.
        None => tz
            .from_local_datetime(&(midnight + Duration::hours(1)))
            .earliest()
            .map(|dt| dt.timestamp_millis())
            .unwrap_or_else(|| midnight.and_utc().timestamp_millis()),
    }
}

pub(crate) fn day_of<Tz: TimeZone>(tz: &Tz, ms: i64) -> NaiveDate {
    local(tz, ms).date_naive()
}

pub(crate) fn hour_of<Tz: TimeZone>(tz: &Tz, ms: i64) -> usize {
    local(tz, ms).hour() as usize
}

/// Monday first.
pub(crate) fn weekday_of<Tz: TimeZone>(tz: &Tz, ms: i64) -> usize {
    local(tz, ms).weekday().num_days_from_monday() as usize
}

pub(crate) fn month_start(year: i32, month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, 1).unwrap()
}

/// `(year, month)` moved by `delta` months.
pub(crate) fn add_months(year: i32, month: u32, delta: i32) -> (i32, u32) {
    let idx = year * 12 + month as i32 - 1 + delta;
    (idx.div_euclid(12), (idx.rem_euclid(12) + 1) as u32)
}

pub(crate) const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
pub(crate) const MONTH_LONG: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

/// A live radio station isn't a song: it stays out of history (and so out of stats).
pub(crate) fn is_live(track: &Track) -> bool {
    track.video_id.starts_with("radio:")
        || matches!(&track.source, Some(TrackSource::Url { live: true, .. }))
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::catalog::types::{AlbumRef, ArtistRef};
    use chrono::FixedOffset;

    pub fn tz() -> FixedOffset {
        FixedOffset::east_opt(2 * 3600).unwrap()
    }

    /// Local wall-clock time in [tz] as epoch ms.
    pub fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> i64 {
        tz().with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap().timestamp_millis()
    }

    pub fn track(id: &str, artist: &str, album: Option<&str>, secs: Option<u32>) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: vec![ArtistRef { name: artist.into(), id: Some(format!("UC_{artist}")) }],
            album: album.map(|a| AlbumRef { name: a.into(), id: Some(format!("MPREb_{a}")) }),
            duration_sec: secs,
            explicit: false,
            thumbnail: Some(format!("https://img.example/{id}.jpg")),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    pub fn rec(id: i64, t: &Track, played_at: i64, listened_ms: i64) -> PlayRecord {
        PlayRecord {
            id,
            track: t.clone(),
            played_at,
            listened_ms,
            completed: false,
            context: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::*;
    use super::*;

    #[test]
    fn main_artist_takes_first_credit() {
        assert_eq!(main_artist_name("Arijit Singh, Shreya Ghoshal"), "Arijit Singh");
        assert_eq!(main_artist_name("Simon & Garfunkel"), "Simon");
        assert_eq!(main_artist_name("  Daft Punk "), "Daft Punk");
    }

    #[test]
    fn unmeasured_listens_fall_back_to_length_then_three_minutes() {
        let t = track("a", "A", None, Some(200));
        assert_eq!(listened_ms(&rec(1, &t, 0, 0)), 200_000);
        assert_eq!(listened_ms(&rec(1, &t, 0, 42_000)), 42_000);
        let unknown = track("b", "B", None, None);
        assert_eq!(listened_ms(&rec(2, &unknown, 0, 0)), GUESSED_MS);
    }

    #[test]
    fn genres_rank_by_plays_and_skip_unknown_artists() {
        let a = track("a", "Daft Punk", None, Some(180));
        let b = track("b", "Justice", None, Some(180));
        let c = track("c", "Unknown", None, Some(180));
        let records = [rec(1, &a, 0, 0), rec(2, &a, 1, 0), rec(3, &b, 2, 0), rec(4, &c, 3, 0)];
        let window: Vec<&PlayRecord> = records.iter().collect();
        let genre_of = |artist: &str| match artist {
            "Daft Punk" => Some("French house".to_string()),
            "Justice" => Some("french house".to_string()),
            _ => None,
        };
        let g = top_genres(&window, &genre_of, 6);
        assert_eq!(g.len(), 1);
        assert_eq!(g[0].title, "French house");
        assert_eq!(g[0].plays, 3);
        assert_eq!(g[0].subtitle, "2 artists");
    }

    #[test]
    fn month_arithmetic_wraps_years() {
        assert_eq!(add_months(2026, 1, -1), (2025, 12));
        assert_eq!(add_months(2026, 12, 1), (2027, 1));
        assert_eq!(add_months(2026, 3, -14), (2025, 1));
    }
}
