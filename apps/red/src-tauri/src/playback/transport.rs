//! Play, pause, seek, skip, shuffle, repeat, autoplay toggle and volume.

use super::*;

impl PlaybackController {
    pub async fn toggle_play(&self) -> Result<(), String> {
        let (is_playing, has_track) = {
            let st = self.inner.state.lock().unwrap();
            (st.playing, st.queue.current_track().is_some())
        };
        if !has_track {
            return Ok(());
        }
        if is_playing {
            self.pause().await
        } else {
            self.resume().await
        }
    }

    pub async fn pause(&self) -> Result<(), String> {
        let status = self
            .inner
            .app
            .player()
            .pause()
            .await
            .map_err(|e| e.to_string())?;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.playing = status.is_playing;
            st.buffering = status.playback_state == "BUFFERING";
            st.snapshot()
        };
        if let Some(route) = self.current_route() {
            route.on_play_when_ready(false);
        }
        self.emit_state(snap);
        self.persist_session_now();
        Ok(())
    }

    pub async fn resume(&self) -> Result<(), String> {
        let initial = {
            let mut st = self.inner.state.lock().unwrap();
            if st.needs_initial_load {
                if let Some(track) = st.queue.current_track().cloned() {
                    st.needs_initial_load = false;
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.buffering = true;
                    st.error = None;
                    let resume_ms = (st.position_ms > 0 && !st.is_live()).then_some(st.position_ms);
                    Some((track, st.playback_gen, resume_ms, st.snapshot()))
                } else {
                    st.needs_initial_load = false;
                    None
                }
            } else {
                None
            }
        };
        if let Some((track, gen_id, resume_ms, snap)) = initial {
            self.emit_state(snap);
            self.spawn_resolve_and_play(gen_id, track, resume_ms, false);
            return Ok(());
        }

        let status = self
            .inner
            .app
            .player()
            .resume()
            .await
            .map_err(|e| e.to_string())?;
        let snap = {
            let mut st = self.inner.state.lock().unwrap();
            st.playing = status.is_playing;
            st.buffering = status.playback_state == "BUFFERING";
            st.snapshot()
        };
        if let Some(route) = self.current_route() {
            route.on_play_when_ready(true);
        }
        self.emit_state(snap);
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let _ = self.inner.app.player().stop().await;
        let (snap, flushed) = {
            let mut st = self.inner.state.lock().unwrap();
            st.needs_initial_load = false;
            st.playback_gen += 1;
            st.playing = false;
            st.buffering = false;
            st.position_ms = 0;
            st.audio_info = None;
            let flushed = st.recorder.flush(now_millis());
            (st.snapshot(), flushed)
        };
        self.persist_listen(flushed);
        if let Some(route) = self.current_route() {
            route.on_stop();
        }
        self.emit_state(snap);
        self.persist_session_now();
        Ok(())
    }

    pub async fn seek(&self, position_ms: i64) -> Result<(), String> {
        let clamped = position_ms.max(0);
        let deferred = {
            let mut st = self.inner.state.lock().unwrap();
            if st.needs_initial_load {
                let target = if st.duration_ms > 0 {
                    clamped.min(st.duration_ms)
                } else {
                    clamped
                };
                st.position_ms = target;
                Some(st.snapshot())
            } else {
                None
            }
        };
        if let Some(snap) = deferred {
            self.emit_state(snap);
            self.persist_session_now();
            return Ok(());
        }

        let status = self
            .inner
            .app
            .player()
            .seek(SeekRequest {
                position_ms: clamped,
            })
            .await
            .map_err(|e| e.to_string())?;
        let (snap, pos) = {
            let mut st = self.inner.state.lock().unwrap();
            st.position_ms = if status.position_ms > 0 {
                status.position_ms
            } else {
                clamped
            };
            (st.snapshot(), st.position_ms)
        };
        if let Some(route) = self.current_route() {
            route.on_seek(pos);
        }
        self.emit_state(snap);
        self.persist_session_now();
        Ok(())
    }

    pub async fn skip_next(&self) -> Result<(), String> {
        self.advance_queue(false).await
    }

    pub async fn skip_previous(&self) -> Result<(), String> {
        let action = {
            let mut st = self.inner.state.lock().unwrap();
            let pos_sec = (st.position_ms as f64) / 1000.0;
            match st.queue.previous(pos_sec) {
                QueueStep::RestartCurrent => Some(Err(true)),
                QueueStep::Play { track, .. } => {
                    st.needs_initial_load = false;
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Some(Ok((track, st.playback_gen)))
                }
                QueueStep::Stop => Some(Err(false)),
            }
        };
        match action {
            Some(Ok((track, gen_id))) => {
                self.emit_both();
                self.spawn_resolve_and_play(gen_id, track, None, false);
            }
            Some(Err(true)) => {
                self.seek(0).await?;
                let _ = self.resume().await;
            }
            Some(Err(false)) | None => {}
        }
        Ok(())
    }

    pub async fn toggle_shuffle(&self) -> Result<(), String> {
        let smart = {
            let mut st = self.inner.state.lock().unwrap();
            st.queue.toggle_shuffle();
            st.queue.smart_shuffle()
        };
        self.emit_both();
        self.sync_navigation().await;
        if smart {
            self.maybe_fill_smart_shuffle();
        }
        self.maybe_prefetch_next();
        Ok(())
    }

    pub async fn reshuffle(&self) -> Result<(), String> {
        let changed = {
            let mut st = self.inner.state.lock().unwrap();
            let seed = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x5EED_CAFE);
            st.queue.reshuffle_with_seed(seed)
        };
        if changed {
            self.emit_both();
            self.sync_navigation().await;
            self.maybe_prefetch_next();
        }
        Ok(())
    }

    pub fn set_smart_shuffle_enabled(&self, enabled: bool) {
        let changed = {
            let mut st = self.inner.state.lock().unwrap();
            let was_smart = st.queue.smart_shuffle();
            st.queue.set_smart_shuffle_enabled(enabled);
            was_smart != st.queue.smart_shuffle()
        };
        if changed {
            self.emit_both();
        }
    }

    pub fn set_smart_shuffle_interval(&self, interval: usize) {
        self.inner
            .state
            .lock()
            .unwrap()
            .queue
            .set_smart_interval(interval);
    }

    pub async fn cycle_repeat(&self) -> Result<(), String> {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.queue.cycle_repeat();
        }
        self.emit_both();
        self.sync_navigation().await;
        self.maybe_fill_autoplay();
        self.maybe_prefetch_next();
        Ok(())
    }

    pub async fn set_autoplay(&self, enabled: bool) -> Result<(), String> {
        {
            let mut st = self.inner.state.lock().unwrap();
            st.autoplay = enabled;
            if !enabled {
                st.queue_gen += 1;
                st.autoplay_fetching = false;
                st.queue.clear_autoplay();
            }
        }
        self.emit_both();
        self.sync_navigation().await;
        if enabled {
            self.maybe_fill_autoplay();
        }
        Ok(())
    }

    pub fn set_crossfade(&self, ms: i64) {
        self.inner.state.lock().unwrap().crossfade_ms = ms.clamp(0, 12_000);
    }

    pub fn set_shuffle_mode(&self, mode: spotibai_core::queue::shuffle::ShuffleMode) {
        self.inner.state.lock().unwrap().queue.set_shuffle_mode(mode);
    }

    pub fn set_keep_queued(&self, keep: bool) {
        self.inner.state.lock().unwrap().queue.set_keep_queued(keep);
    }

    pub fn set_play_next_in_order(&self, enabled: bool) {
        self.inner
            .state
            .lock()
            .unwrap()
            .queue
            .set_play_next_in_order(enabled);
    }

    pub fn set_volume(
        &self,
        volume: f64,
        muted: Option<bool>,
        persist: bool,
    ) -> Result<(), String> {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (snap, vol, is_muted) = {
            let mut st = self.inner.state.lock().unwrap();
            st.volume = clamped;
            if let Some(m) = muted {
                st.muted = m;
            }
            (st.snapshot(), st.volume, st.muted)
        };
        #[cfg(desktop)]
        let _ = self.inner.app.player().set_volume(vol, is_muted);
        self.emit_state(snap);
        if persist {
            self.inner
                .library
                .set_volume(vol, is_muted)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn toggle_mute(&self) -> Result<(), String> {
        let (snap, vol, is_muted) = {
            let mut st = self.inner.state.lock().unwrap();
            if st.muted {
                st.muted = false;
                if st.volume <= 0.0 {
                    st.volume = 0.5;
                }
            } else {
                st.muted = true;
            }
            (st.snapshot(), st.volume, st.muted)
        };
        #[cfg(desktop)]
        let _ = self.inner.app.player().set_volume(vol, is_muted);
        self.emit_state(snap);
        self.inner
            .library
            .set_volume(vol, is_muted)
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
