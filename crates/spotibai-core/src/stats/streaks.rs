//! Quiet listening milestones computed purely from on-device play history.

use std::collections::{HashMap, HashSet};

use chrono::{Duration, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use super::{PlayRecord, day_of, listened_ms, main_artist};

const COUNTS_MS: i64 = 30_000;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const HOUR_MILESTONES: &[u32] = &[1, 5, 10, 25, 50, 100, 250, 500];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Badge {
    DayStreak { days: u32 },
    NewArtists { count: u32 },
    ArtistHours { artist: String, hours: u32 },
}

/// Consecutive local calendar days with a qualifying play, ending today or yesterday.
pub fn day_streak<Tz: TimeZone>(records: &[PlayRecord], now_ms: i64, tz: &Tz) -> u32 {
    let days: HashSet<NaiveDate> = records
        .iter()
        .filter(|r| r.listened_ms >= COUNTS_MS || r.listened_ms == 0)
        .map(|r| day_of(tz, r.played_at))
        .collect();
    if days.is_empty() {
        return 0;
    }
    let mut cursor = day_of(tz, now_ms);
    if !days.contains(&cursor) {
        cursor -= Duration::days(1);
    }
    let mut count = 0u32;
    while days.contains(&cursor) {
        count += 1;
        cursor -= Duration::days(1);
    }
    count
}

pub fn badges<Tz: TimeZone>(records: &[PlayRecord], now_ms: i64, tz: &Tz) -> Vec<Badge> {
    let plays: Vec<&PlayRecord> = records
        .iter()
        .filter(|r| r.listened_ms >= COUNTS_MS || r.listened_ms == 0)
        .collect();
    if plays.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let streak = day_streak(records, now_ms, tz);
    if streak >= 2 {
        out.push(Badge::DayStreak { days: streak });
    }

    let mut first_heard: HashMap<&str, i64> = HashMap::new();
    let mut earliest = i64::MAX;
    for r in &plays {
        earliest = earliest.min(r.played_at);
        let artist = main_artist(&r.track);
        if !artist.is_empty() {
            first_heard
                .entry(artist)
                .and_modify(|t| *t = (*t).min(r.played_at))
                .or_insert(r.played_at);
        }
    }

    let week_ago = now_ms - 7 * DAY_MS;
    if now_ms - earliest > 14 * DAY_MS {
        let new_artists = first_heard.values().filter(|&&t| t >= week_ago).count() as u32;
        if new_artists >= 2 {
            out.push(Badge::NewArtists { count: new_artists });
        }
    }

    let mut by_artist: HashMap<&str, (i64, i64)> = HashMap::new();
    for r in &plays {
        let artist = main_artist(&r.track);
        if artist.is_empty() {
            continue;
        }
        let ms = listened_ms(r);
        let entry = by_artist.entry(artist).or_insert((0, 0));
        entry.0 += ms;
        if r.played_at < week_ago {
            entry.1 += ms;
        }
    }

    if let Some((artist, hours)) = by_artist
        .into_iter()
        .filter_map(|(artist, (total, before))| {
            let milestone = HOUR_MILESTONES
                .iter()
                .rev()
                .copied()
                .find(|&h| {
                    let target = i64::from(h) * 3_600_000;
                    total >= target && before < target
                })?;
            Some((artist, milestone))
        })
        .max_by_key(|&(_, h)| h)
    {
        out.push(Badge::ArtistHours {
            artist: artist.to_string(),
            hours,
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::test_support::{at, rec, track, tz};

    #[test]
    fn computes_day_streak_and_artist_hour_milestone() {
        let t = track("a", "Daft Punk", None, Some(3600));
        let now = at(2026, 12, 7, 15, 0);
        let records = [
            rec(1, &t, at(2026, 12, 5, 12, 0), 1_200_000),
            rec(2, &t, at(2026, 12, 6, 12, 0), 1_200_000),
            rec(3, &t, at(2026, 12, 7, 12, 0), 1_500_000),
        ];
        assert_eq!(day_streak(&records, now, &tz()), 3);
        let found = badges(&records, now, &tz());
        assert!(found.contains(&Badge::DayStreak { days: 3 }));
        assert!(found.contains(&Badge::ArtistHours {
            artist: "Daft Punk".into(),
            hours: 1,
        }));
    }
}
