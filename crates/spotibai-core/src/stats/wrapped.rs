//! Wrapped story summary: totals, top charts, listening clock personality, monthly trend,
//! busiest day, longest streak, and most-repeated track in a single day.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, Duration, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};

use super::{
    EntryKind, MONTH_SHORT, PlayRecord, TopEntry, add_months, day_of, entry, hour_of, listened_ms,
    local, main_artist, minutes_of, month_start, start_of, top_albums, top_artists, top_songs,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Clock {
    Night,
    Morning,
    Day,
    Evening,
}

impl Clock {
    pub fn title(self) -> &'static str {
        match self {
            Self::Night => "Night owl",
            Self::Morning => "Early bird",
            Self::Day => "Daydreamer",
            Self::Evening => "Sunset chaser",
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            Self::Night => "Your music comes alive after dark",
            Self::Morning => "You start the day with a soundtrack",
            Self::Day => "Your music keeps you company all day",
            Self::Evening => "Evenings are when you press play",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonthMinutes {
    pub month: String,
    pub year: i32,
    pub minutes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "year", rename_all = "camelCase")]
pub enum WrappedPeriod {
    Year(i32),
    Rolling12Months,
    AllTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrappedSummary {
    pub period: WrappedPeriod,
    pub since_ms: i64,
    pub until_ms: i64,
    pub minutes: i64,
    pub plays: u32,
    pub songs: u32,
    pub artists: u32,
    pub top_songs: Vec<TopEntry>,
    pub top_artists: Vec<TopEntry>,
    pub top_album: Option<TopEntry>,
    pub hours: Vec<i64>,
    pub peak_hour: usize,
    pub clock: Clock,
    pub clock_title: String,
    pub clock_line: String,
    pub months: Vec<MonthMinutes>,
    pub busiest_day_ms: Option<i64>,
    pub busiest_day_minutes: i64,
    pub streak_days: u32,
    pub on_repeat: Option<TopEntry>,
    pub first: Option<TopEntry>,
}

pub fn wrapped_window<Tz: TimeZone>(period: WrappedPeriod, now_ms: i64, tz: &Tz) -> (i64, i64) {
    match period {
        WrappedPeriod::Year(y) => {
            let start = start_of(tz, month_start(y, 1));
            let end = start_of(tz, month_start(y + 1, 1)) - 1;
            (start, end.min(now_ms))
        }
        WrappedPeriod::Rolling12Months => {
            let dt = local(tz, now_ms);
            let (sy, sm) = add_months(dt.year(), dt.month(), -11);
            (start_of(tz, month_start(sy, sm)), now_ms)
        }
        WrappedPeriod::AllTime => (0, now_ms),
    }
}

pub fn wrapped<Tz: TimeZone>(
    records: &[PlayRecord],
    period: WrappedPeriod,
    now_ms: i64,
    tz: &Tz,
) -> WrappedSummary {
    let (since_ms, until_ms) = wrapped_window(period, now_ms, tz);
    let window: Vec<&PlayRecord> = records
        .iter()
        .filter(|r| r.played_at >= since_ms && r.played_at <= until_ms)
        .collect();

    let mut total_ms = 0i64;
    let mut hour_ms = [0i64; 24];
    let mut by_day: BTreeMap<NaiveDate, Vec<&PlayRecord>> = BTreeMap::new();
    let mut distinct_songs = HashSet::new();
    let mut distinct_artists = HashSet::new();

    for r in &window {
        let ms = listened_ms(r);
        total_ms += ms;
        hour_ms[hour_of(tz, r.played_at)] += ms;
        by_day.entry(day_of(tz, r.played_at)).or_default().push(r);
        distinct_songs.insert(r.track.video_id.as_str());
        let artist = main_artist(&r.track);
        if !artist.is_empty() {
            distinct_artists.insert(artist);
        }
    }

    let peak_hour = hour_ms
        .iter()
        .enumerate()
        .max_by_key(|&(_, ms)| *ms)
        .filter(|&(_, ms)| *ms > 0)
        .map(|(h, _)| h)
        .unwrap_or(20);

    let clock_buckets: [(Clock, &[usize]); 4] = [
        (Clock::Night, &[22, 23, 0, 1, 2, 3, 4]),
        (Clock::Morning, &[5, 6, 7, 8, 9, 10]),
        (Clock::Day, &[11, 12, 13, 14, 15, 16]),
        (Clock::Evening, &[17, 18, 19, 20, 21]),
    ];
    let clock = clock_buckets
        .iter()
        .max_by_key(|(_, hs)| hs.iter().map(|&h| hour_ms[h]).sum::<i64>())
        .filter(|(_, hs)| hs.iter().map(|&h| hour_ms[h]).sum::<i64>() > 0)
        .map(|(c, _)| *c)
        .unwrap_or(Clock::Evening);

    let (busiest_day_ms, busiest_day_minutes) = by_day
        .iter()
        .map(|(&day, list)| (day, list.iter().map(|r| listened_ms(r)).sum::<i64>()))
        .max_by_key(|&(_, ms)| ms)
        .map(|(day, ms)| (Some(start_of(tz, day)), minutes_of(ms)))
        .unwrap_or((None, 0));

    let mut streak_days = 0u32;
    let mut run = 0u32;
    let mut prev: Option<NaiveDate> = None;
    for &day in by_day.keys() {
        run = if prev.is_some_and(|p| p + Duration::days(1) == day) {
            run + 1
        } else {
            1
        };
        streak_days = streak_days.max(run);
        prev = Some(day);
    }

    // Track played most times in a single day (>= 2 plays).
    let mut best_repeat: Option<Vec<&PlayRecord>> = None;
    for day_list in by_day.values() {
        let mut per_song: HashMap<&str, Vec<&PlayRecord>> = HashMap::new();
        for &r in day_list {
            per_song.entry(r.track.video_id.as_str()).or_default().push(r);
        }
        for group in per_song.into_values() {
            if group.len() < 2 {
                continue;
            }
            let replace = match &best_repeat {
                None => true,
                Some(cur) => {
                    group.len() > cur.len()
                        || (group.len() == cur.len() && group[0].played_at < cur[0].played_at)
                }
            };
            if replace {
                best_repeat = Some(group);
            }
        }
    }
    let on_repeat = best_repeat.map(|group| {
        let key = group[0].track.video_id.clone();
        entry(EntryKind::Song, &key, &group)
    });

    let first = window
        .iter()
        .copied()
        .min_by_key(|r| r.played_at)
        .map(|r| entry(EntryKind::Song, &r.track.video_id, &[r]));

    // Last 12 calendar months ending at `until_ms`.
    let anchor = local(tz, until_ms);
    let mut month_totals: HashMap<(i32, u32), i64> = HashMap::new();
    for r in records {
        let dt = local(tz, r.played_at);
        *month_totals.entry((dt.year(), dt.month())).or_insert(0) += listened_ms(r);
    }
    let months = (-11..=0)
        .map(|delta| {
            let (y, m) = add_months(anchor.year(), anchor.month(), delta);
            let ms = month_totals.get(&(y, m)).copied().unwrap_or(0);
            MonthMinutes {
                month: MONTH_SHORT[(m - 1) as usize].to_string(),
                year: y,
                minutes: minutes_of(ms),
            }
        })
        .collect();

    WrappedSummary {
        period,
        since_ms,
        until_ms,
        minutes: minutes_of(total_ms),
        plays: window.len() as u32,
        songs: distinct_songs.len() as u32,
        artists: distinct_artists.len() as u32,
        top_songs: top_songs(&window, 5),
        top_artists: top_artists(&window, 5),
        top_album: top_albums(&window, 1).into_iter().next(),
        hours: hour_ms.into_iter().map(minutes_of).collect(),
        peak_hour,
        clock,
        clock_title: clock.title().to_string(),
        clock_line: clock.line().to_string(),
        months,
        busiest_day_ms,
        busiest_day_minutes,
        streak_days,
        on_repeat,
        first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::test_support::{at, rec, track, tz};

    #[test]
    fn wrapped_builds_clock_streak_and_on_repeat() {
        let t1 = track("v1", "Daft Punk", Some("Discovery"), Some(240));
        let t2 = track("v2", "Justice", Some("Cross"), Some(180));
        let now = at(2026, 12, 7, 23, 30);
        let records = [
            rec(1, &t1, at(2026, 12, 5, 23, 0), 240_000),
            rec(2, &t1, at(2026, 12, 6, 23, 0), 240_000),
            rec(3, &t1, at(2026, 12, 6, 23, 10), 240_000),
            rec(4, &t2, at(2026, 12, 7, 22, 30), 180_000),
        ];

        let summary = wrapped(&records, WrappedPeriod::Rolling12Months, now, &tz());
        assert_eq!(summary.plays, 4);
        assert_eq!(summary.clock, Clock::Night);
        assert_eq!(summary.streak_days, 3);
        assert_eq!(summary.on_repeat.as_ref().map(|e| e.plays), Some(2));
        assert_eq!(summary.top_album.as_ref().map(|e| e.title.as_str()), Some("Discovery"));
        assert_eq!(summary.months.len(), 12);
    }
}
