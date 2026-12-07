//! Replay: weekly, monthly, yearly, and all-time listening summaries computed on device.

use std::collections::HashSet;

use chrono::{Datelike, Duration, TimeZone};
use serde::{Deserialize, Serialize};

use super::{
    MONTH_LONG, PlayRecord, TopEntry, hour_of, listened_ms, local, main_artist, minutes_of,
    month_start, start_of, top_albums, top_artists, top_genres, top_songs, weekday_of,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReplayRange {
    Week,
    Month,
    Year,
    All,
}

impl ReplayRange {
    pub fn since<Tz: TimeZone>(self, tz: &Tz, now_ms: i64) -> i64 {
        if self == Self::All {
            return 0;
        }
        let today = local(tz, now_ms).date_naive();
        let start = match self {
            Self::Week => {
                let offset = i64::from(today.weekday().num_days_from_monday());
                today - Duration::days(offset)
            }
            Self::Month => month_start(today.year(), today.month()),
            Self::Year => month_start(today.year(), 1),
            Self::All => unreachable!(),
        };
        start_of(tz, start)
    }

    pub fn heading<Tz: TimeZone>(self, tz: &Tz, now_ms: i64) -> String {
        let dt = local(tz, now_ms);
        match self {
            Self::Week => "This week".to_string(),
            Self::Month => format!("{} {}", MONTH_LONG[(dt.month() - 1) as usize], dt.year()),
            Self::Year => dt.year().to_string(),
            Self::All => "All time".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplaySummary {
    pub range: ReplayRange,
    pub heading: String,
    pub since_ms: i64,
    pub minutes: i64,
    pub plays: u32,
    pub songs: u32,
    pub artists: u32,
    pub top_songs: Vec<TopEntry>,
    pub top_artists: Vec<TopEntry>,
    pub top_albums: Vec<TopEntry>,
    pub top_genres: Vec<TopEntry>,
    /// Minutes listened per hour of day (0..24).
    pub hours: Vec<i64>,
    /// Minutes listened per weekday (Monday = 0 .. Sunday = 6).
    pub weekdays: Vec<i64>,
    pub member_since_ms: Option<i64>,
}

/// Earliest timestamp in local history.
pub fn member_since(records: &[PlayRecord]) -> Option<i64> {
    records.iter().map(|r| r.played_at).min()
}

pub fn replay<Tz: TimeZone>(
    records: &[PlayRecord],
    range: ReplayRange,
    now_ms: i64,
    tz: &Tz,
    genre_of: &dyn Fn(&str) -> Option<String>,
) -> ReplaySummary {
    let since_ms = range.since(tz, now_ms);
    let window: Vec<&PlayRecord> = records
        .iter()
        .filter(|r| r.played_at >= since_ms && r.played_at <= now_ms)
        .collect();

    let mut total_ms = 0i64;
    let mut hour_ms = [0i64; 24];
    let mut weekday_ms = [0i64; 7];
    let mut distinct_songs = HashSet::new();
    let mut distinct_artists = HashSet::new();

    for r in &window {
        let ms = listened_ms(r);
        total_ms += ms;
        hour_ms[hour_of(tz, r.played_at)] += ms;
        weekday_ms[weekday_of(tz, r.played_at)] += ms;
        distinct_songs.insert(r.track.video_id.as_str());
        let artist = main_artist(&r.track);
        if !artist.is_empty() {
            distinct_artists.insert(artist);
        }
    }

    ReplaySummary {
        range,
        heading: range.heading(tz, now_ms),
        since_ms,
        minutes: minutes_of(total_ms),
        plays: window.len() as u32,
        songs: distinct_songs.len() as u32,
        artists: distinct_artists.len() as u32,
        top_songs: top_songs(&window, 10),
        top_artists: top_artists(&window, 10),
        top_albums: top_albums(&window, 8),
        top_genres: top_genres(&window, genre_of, 6),
        hours: hour_ms.into_iter().map(minutes_of).collect(),
        weekdays: weekday_ms.into_iter().map(minutes_of).collect(),
        member_since_ms: member_since(records),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::test_support::{at, rec, track, tz};

    #[test]
    fn replay_filters_by_range_and_ranks_entries() {
        let t1 = track("a", "Daft Punk", Some("Discovery"), Some(240));
        let t2 = track("b", "Justice", Some("Cross"), Some(180));
        let now = at(2026, 12, 7, 20, 0); // Monday
        let records = [
            rec(1, &t1, at(2026, 12, 7, 10, 0), 240_000),
            rec(2, &t1, at(2026, 12, 7, 18, 0), 240_000),
            rec(3, &t2, at(2026, 11, 20, 12, 0), 180_000),
        ];

        let week = replay(&records, ReplayRange::Week, now, &tz(), &|_| None);
        assert_eq!(week.plays, 2);
        assert_eq!(week.minutes, 8);
        assert_eq!(week.top_songs[0].key, "a");
        assert_eq!(week.heading, "This week");

        let all = replay(&records, ReplayRange::All, now, &tz(), &|_| None);
        assert_eq!(all.plays, 3);
        assert_eq!(all.artists, 2);
        assert_eq!(all.member_since_ms, Some(at(2026, 11, 20, 12, 0)));
    }
}
