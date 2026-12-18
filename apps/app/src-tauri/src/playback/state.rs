//! Player state behind the controller's lock and the snapshots sent to the UI.

use super::*;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStateSnapshot {
    pub current_track: Option<Track>,
    pub current_index: Option<usize>,
    pub playing: bool,
    pub buffering: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    pub source_title: String,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub is_podcast: bool,
    pub live: bool,
    pub autoplay: bool,
    pub volume: f64,
    pub muted: bool,
    pub audio_info: Option<AudioInfo>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerHydration {
    pub state: PlayerStateSnapshot,
    pub queue: QueueSnapshot,
}

pub(super) struct PlaybackState {
    pub(super) queue: QueueState,
    pub(super) playing: bool,
    pub(super) buffering: bool,
    pub(super) position_ms: i64,
    pub(super) duration_ms: i64,
    pub(super) error: Option<String>,
    pub(super) playback_gen: u64,
    pub(super) queue_gen: u64,
    pub(super) ended_gen: Option<u64>,
    pub(super) retried_this_track: bool,
    pub(super) autoplay: bool,
    /// Crossfade length in ms; 0 is off.
    pub(super) crossfade_ms: i64,
    /// The playback generation that should fade in over the previous track.
    pub(super) crossfade_gen: Option<u64>,
    pub(super) autoplay_fetching: bool,
    pub(super) autoplay_skip_streak: u32,
    pub(super) last_played_through: Option<Track>,
    pub(super) volume: f64,
    pub(super) muted: bool,
    pub(super) audio_info: Option<AudioInfo>,
    pub(super) po_token: Option<PoTokenPair>,
    pub(super) active_episode: Option<PodcastEpisode>,
    pub(super) last_saved_progress_ms: i64,
    pub(super) recorder: ListenRecorder,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            queue: QueueState::default(),
            playing: false,
            buffering: false,
            position_ms: 0,
            duration_ms: 0,
            error: None,
            playback_gen: 0,
            queue_gen: 0,
            ended_gen: None,
            retried_this_track: false,
            autoplay: true,
            crossfade_ms: 0,
            crossfade_gen: None,
            autoplay_fetching: false,
            autoplay_skip_streak: 0,
            last_played_through: None,
            volume: 1.0,
            muted: false,
            audio_info: None,
            po_token: None,
            active_episode: None,
            last_saved_progress_ms: 0,
            recorder: ListenRecorder::new(),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum FailureRecovery {
    Ignore,
    Retry {
        track: Track,
        new_gen: u64,
        resume_ms: Option<i64>,
    },
    Skip {
        track: Track,
        new_gen: u64,
    },
    Stop,
}

impl PlaybackState {
    fn is_podcast(&self) -> bool {
        self.queue
            .current_track()
            .zip(self.active_episode.as_ref())
            .is_some_and(|(t, ep)| t.video_id == ep.video_id)
    }

    fn is_live(&self) -> bool {
        self.queue.current_track().is_some_and(|t| {
            is_radio_id(&t.video_id)
                || matches!(t.source, Some(TrackSource::Url { live: true, .. }))
        })
    }

    /// True once a song playing through nears its end and the next one should start fading in.
    pub(super) fn crossfade_due(&self) -> bool {
        let remaining = self.duration_ms - self.position_ms;
        self.crossfade_ms > 0
            && self.playing
            && self.duration_ms > self.crossfade_ms * 2
            && remaining > 0
            && remaining <= self.crossfade_ms
            && self.ended_gen != Some(self.playback_gen)
            && self.queue.repeat() != RepeatMode::One
            && self.queue.has_next()
            && !self.is_podcast()
            && !self.is_live()
    }

    pub(super) fn snapshot(&self) -> PlayerStateSnapshot {
        let current_track = self.queue.current_track().cloned();
        let is_podcast = self.is_podcast();
        let live = self.is_live();
        PlayerStateSnapshot {
            current_track,
            current_index: self.queue.current_index(),
            playing: self.playing,
            buffering: self.buffering,
            position_ms: self.position_ms,
            duration_ms: self.duration_ms,
            source_title: self.queue.source_title().to_string(),
            shuffle: self.queue.shuffle(),
            repeat: self.queue.repeat(),
            is_podcast,
            live,
            autoplay: self.autoplay,
            volume: self.volume,
            muted: self.muted,
            audio_info: self.audio_info.clone(),
            error: self.error.clone(),
        }
    }

    pub(super) fn nav(&self) -> NavigationRequest {
        NavigationRequest {
            has_next: self.queue.has_next(),
            has_previous: self.queue.has_previous(),
        }
    }

    pub(super) fn plan_failure_recovery(
        &mut self,
        gen_id: u64,
        video_id: &str,
        reason: String,
    ) -> FailureRecovery {
        if self.playback_gen != gen_id {
            return FailureRecovery::Ignore;
        }
        if self
            .queue
            .current_track()
            .is_none_or(|t| t.video_id != video_id)
        {
            return FailureRecovery::Ignore;
        }
        if !self.playing && !self.buffering && self.error.is_some() {
            return FailureRecovery::Ignore;
        }
        if !self.retried_this_track {
            self.retried_this_track = true;
            self.playback_gen += 1;
            self.ended_gen = None;
            self.playing = false;
            self.buffering = true;
            self.error = None;
            let resume_ms = (self.position_ms > 2_000).then_some(self.position_ms);
            let track = self.queue.current_track().unwrap().clone();
            return FailureRecovery::Retry {
                track,
                new_gen: self.playback_gen,
                resume_ms,
            };
        }
        // Already retried once: advance past the broken track (never infinite-loop Repeat One).
        match self.queue.next(false) {
            QueueStep::Play { track, .. } if track.video_id != video_id => {
                self.playback_gen += 1;
                self.ended_gen = None;
                self.retried_this_track = false;
                self.playing = false;
                self.buffering = true;
                self.position_ms = 0;
                self.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                self.error = Some(reason);
                FailureRecovery::Skip {
                    track,
                    new_gen: self.playback_gen,
                }
            }
            _ => {
                self.playback_gen += 1;
                self.playing = false;
                self.buffering = false;
                self.error = Some(reason);
                FailureRecovery::Stop
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotibai_core::catalog::types::ArtistRef;

    fn sample_track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Song {id}"),
            artists: vec![ArtistRef {
                name: "Artist".into(),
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
    fn crossfade_starts_only_near_the_end_with_a_next_song() {
        let mut st = PlaybackState::default();
        st.queue
            .play_context(vec![sample_track("a"), sample_track("b")], 0, "Album".into());
        st.playing = true;
        st.duration_ms = 200_000;
        st.position_ms = 195_000;
        assert!(!st.crossfade_due(), "off by default");

        st.crossfade_ms = 6_000;
        assert!(st.crossfade_due());

        st.position_ms = 190_000;
        assert!(!st.crossfade_due(), "not yet in the fade window");
        st.position_ms = 195_000;

        st.ended_gen = Some(st.playback_gen);
        assert!(!st.crossfade_due(), "already advanced this track");
        st.ended_gen = None;

        st.queue.cycle_repeat();
        st.queue.cycle_repeat();
        assert_eq!(st.queue.repeat(), RepeatMode::One);
        assert!(!st.crossfade_due(), "repeat one restarts instead");
        st.queue.cycle_repeat();

        st.queue
            .play_context(vec![sample_track("a"), sample_track("b")], 1, "Album".into());
        assert!(!st.crossfade_due(), "last song plays out");
    }

    #[test]
    fn retries_once_with_resume_position_then_skips_and_stops() {
        let mut st = PlaybackState::default();
        st.queue
            .play_context(vec![sample_track("a"), sample_track("b")], 0, "Album".into());
        st.playback_gen = 1;
        st.position_ms = 35_000;

        // Stale generation is ignored.
        assert_eq!(
            st.plan_failure_recovery(0, "a", "HTTP 403".into()),
            FailureRecovery::Ignore
        );

        // First 403 mid-track retries once and preserves resume position.
        assert_eq!(
            st.plan_failure_recovery(1, "a", "HTTP 403".into()),
            FailureRecovery::Retry {
                track: sample_track("a"),
                new_gen: 2,
                resume_ms: Some(35_000),
            }
        );

        // Second failure on same track skips to track "b".
        assert_eq!(
            st.plan_failure_recovery(2, "a", "HTTP 403".into()),
            FailureRecovery::Skip {
                track: sample_track("b"),
                new_gen: 3,
            }
        );

        // Last track: retries once, then stops with error.
        assert_eq!(
            st.plan_failure_recovery(3, "b", "HTTP 403".into()),
            FailureRecovery::Retry {
                track: sample_track("b"),
                new_gen: 4,
                resume_ms: None,
            }
        );
        assert_eq!(
            st.plan_failure_recovery(4, "b", "HTTP 403".into()),
            FailureRecovery::Stop
        );
        assert_eq!(st.error.as_deref(), Some("HTTP 403"));
        // Late errors after stop never overwrite the root error.
        assert_eq!(
            st.plan_failure_recovery(st.playback_gen, "b", "PLAY_REJECTED: AbortError".into()),
            FailureRecovery::Ignore
        );
        assert_eq!(st.error.as_deref(), Some("HTTP 403"));
    }
}
