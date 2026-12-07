//! Tracks how long the current song has actually been playing so quick skips stay out of stats
//! and real listens carry measured duration, completion, and playback context.

use crate::catalog::types::Track;

use super::is_live;

/// Default listen threshold: 30 seconds of real playback.
pub const DEFAULT_COUNTS_AFTER_MS: i64 = 30_000;
/// Floor for very short tracks (interludes, skits).
const MIN_COUNTS_AFTER_MS: i64 = 5_000;

/// Live radio stations are never counted as song listens.
pub fn is_live_radio(track: &Track) -> bool {
    is_live(track)
}

/// Minimum milliseconds of real listening before a play counts in stats.
pub fn counts_after_ms(track: &Track) -> i64 {
    match track.duration_sec.filter(|&s| s > 0) {
        Some(secs) => {
            let half = i64::from(secs) * 500;
            half.min(DEFAULT_COUNTS_AFTER_MS).max(MIN_COUNTS_AFTER_MS)
        }
        None => DEFAULT_COUNTS_AFTER_MS,
    }
}

/// A listen ready to persist (either initial commit or final flush with updated time).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedListen {
    pub record_id: Option<i64>,
    pub track: Track,
    pub played_at: i64,
    pub listened_ms: i64,
    pub completed: bool,
    pub context: Option<String>,
}

struct ActiveListen {
    track: Track,
    played_at: i64,
    context: Option<String>,
    listened_ms: i64,
    playing_since: Option<i64>,
    record_id: Option<i64>,
}

/// Stateful accumulator fed by `PlaybackController` play/pause/track-change/end events.
#[derive(Default)]
pub struct ListenRecorder {
    active: Option<ActiveListen>,
}

impl ListenRecorder {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts tracking a new track, returning any previous track's final listen to flush.
    pub fn on_track_change(
        &mut self,
        track: Option<Track>,
        context: Option<String>,
        playing: bool,
        now_ms: i64,
    ) -> Option<RecordedListen> {
        let flushed = self.flush_internal(false, now_ms);
        self.active = track.filter(|t| !is_live_radio(t)).map(|t| ActiveListen {
            track: t,
            played_at: now_ms,
            context: context.filter(|c| !c.trim().is_empty()),
            listened_ms: 0,
            playing_since: playing.then_some(now_ms),
            record_id: None,
        });
        flushed
    }

    /// Updates play/pause state; returns a listen when it first crosses `counts_after_ms`.
    pub fn on_play_state(&mut self, playing: bool, now_ms: i64) -> Option<RecordedListen> {
        let active = self.active.as_mut()?;
        Self::advance(active, now_ms);
        active.playing_since = playing.then_some(now_ms);
        if active.record_id.is_none() && active.listened_ms >= counts_after_ms(&active.track) {
            return Some(RecordedListen {
                record_id: None,
                track: active.track.clone(),
                played_at: active.played_at,
                listened_ms: active.listened_ms,
                completed: false,
                context: active.context.clone(),
            });
        }
        None
    }

    /// Stores the SQLite row id after the caller inserts the initial committed listen.
    pub fn set_record_id(&mut self, video_id: &str, record_id: i64) {
        if let Some(active) = self.active.as_mut() {
            if active.track.video_id == video_id && active.record_id.is_none() {
                active.record_id = Some(record_id);
            }
        }
    }

    /// Marks the active track finished (or stopped) and emits a final listen if it qualifies.
    pub fn on_ended(&mut self, now_ms: i64) -> Option<RecordedListen> {
        self.flush_internal(true, now_ms)
    }

    /// Flushes the current listen (e.g. on stop or shutdown).
    pub fn flush(&mut self, now_ms: i64) -> Option<RecordedListen> {
        self.flush_internal(false, now_ms)
    }

    fn flush_internal(&mut self, completed: bool, now_ms: i64) -> Option<RecordedListen> {
        let mut active = self.active.take()?;
        Self::advance(&mut active, now_ms);
        let threshold = counts_after_ms(&active.track);
        if active.record_id.is_none() && active.listened_ms < threshold && !completed {
            return None;
        }
        if active.listened_ms < MIN_COUNTS_AFTER_MS && active.record_id.is_none() {
            return None;
        }
        Some(RecordedListen {
            record_id: active.record_id,
            track: active.track,
            played_at: active.played_at,
            listened_ms: active.listened_ms,
            completed,
            context: active.context,
        })
    }

    fn advance(active: &mut ActiveListen, now_ms: i64) {
        if let Some(since) = active.playing_since {
            let delta = (now_ms - since).max(0);
            // Cap a single gap so sleep/hibernation doesn't inflate listening minutes.
            let max_step = active
                .track
                .duration_sec
                .map(|s| i64::from(s) * 1000)
                .unwrap_or(600_000)
                .max(60_000);
            active.listened_ms += delta.min(max_step);
            active.playing_since = Some(now_ms);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::test_support::track;

    #[test]
    fn skips_short_previews_and_commits_after_threshold() {
        let mut rec = ListenRecorder::new();
        let t = track("v1", "Daft Punk", None, Some(200));
        assert!(rec.on_track_change(Some(t.clone()), Some("Album".into()), true, 1_000).is_none());
        // Paused after 10s -> below 30s threshold, not committed yet.
        assert!(rec.on_play_state(false, 11_000).is_none());
        // Skipped to next track -> nothing flushed.
        let t2 = track("v2", "Justice", None, Some(180));
        assert!(rec.on_track_change(Some(t2), None, true, 12_000).is_none());
        // Plays 31s -> crosses threshold.
        let hit = rec.on_play_state(true, 43_000).expect("should count at 31s");
        assert_eq!(hit.track.video_id, "v2");
        assert_eq!(hit.listened_ms, 31_000);
        rec.set_record_id("v2", 99);
        let done = rec.on_ended(192_000).expect("final flush");
        assert_eq!(done.record_id, Some(99));
        assert!(done.completed);
        assert_eq!(done.listened_ms, 180_000);
    }

    #[test]
    fn live_radio_is_ignored() {
        let mut rec = ListenRecorder::new();
        let mut t = track("radio:abc", "FM", None, None);
        t.video_id = "radio:abc".into();
        assert!(is_live_radio(&t));
        assert!(rec.on_track_change(Some(t), None, true, 0).is_none());
        assert!(rec.on_play_state(true, 60_000).is_none());
    }
}
