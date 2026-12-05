// Ported from OpenTune (GPL-3.0): core/src/main/java/com/opentune/cast/Cast.kt, core/src/main/java/com/opentune/playback/CastMirror.kt. Modified for Spotibai, 2026-12-05.

use spotibai_core::catalog::types::Track;

/// Where the player's transport intents go while a cast session mirrors the queue.
/// Implemented by the cast mirror; installed with `PlaybackController::set_output_route`.
pub trait OutputRoute: Send + Sync {
    /// The current track was (re)loaded at `position_ms`, playing or paused.
    fn on_track(&self, track: &Track, position_ms: i64, play: bool);
    /// The person paused or resumed.
    fn on_play_when_ready(&self, play: bool);
    /// The person seeked within the current track.
    fn on_seek(&self, position_ms: i64);
    /// Playback stopped or the queue ended.
    fn on_stop(&self);
}
