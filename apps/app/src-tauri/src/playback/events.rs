//! Queue advance, stream resolution, failure recovery and native player events.

use super::*;

impl PlaybackController {
    pub(super) async fn advance_queue(&self, auto_advance: bool) -> Result<(), String> {
        let action = {
            let mut st = self.inner.state.lock().unwrap();
            match st.queue.next(auto_advance) {
                QueueStep::RestartCurrent => Ok(None),
                QueueStep::Play { track, .. } => {
                    st.needs_initial_load = false;
                    st.playback_gen += 1;
                    st.ended_gen = None;
                    if !auto_advance {
                        st.crossfade_gen = None;
                    }
                    st.retried_this_track = false;
                    st.playing = false;
                    st.buffering = true;
                    st.position_ms = 0;
                    st.duration_ms = track.duration_sec.map(|s| s as i64 * 1000).unwrap_or(0);
                    st.error = None;
                    Ok(Some((track, st.playback_gen)))
                }
                QueueStep::Stop => {
                    st.playing = false;
                    st.buffering = false;
                    Err(())
                }
            }
        };

        match action {
            Ok(Some((track, gen_id))) => {
                self.emit_both();
                if !auto_advance {
                    // Stop the old track immediately so a manual Next never feels ignored while resolving.
                    let has_fast = self
                        .inner
                        .downloads
                        .resolve_local_audio_with_origin(&track.video_id)
                        .is_some()
                        || self
                            .inner
                            .state
                            .lock()
                            .unwrap()
                            .has_fresh_prefetch(&track.video_id);
                    if !has_fast {
                        let _ = self.inner.app.player().pause().await;
                    }
                }
                self.spawn_resolve_and_play(gen_id, track, None, false);
                self.maybe_fill_autoplay();
            }
            Ok(None) => {
                self.seek(0).await?;
                let _ = self.resume().await;
            }
            Err(()) => {
                self.emit_both();
                let _ = self.inner.app.player().stop().await;
            }
        }
        Ok(())
    }

    pub(super) fn spawn_resolve_and_play(
        &self,
        gen_id: u64,
        track: Track,
        resume_ms: Option<i64>,
        is_retry: bool,
    ) {
        let ctrl = self.clone();
        tauri::async_runtime::spawn(async move {
            if !is_retry {
                let flushed = {
                    let mut st = ctrl.inner.state.lock().unwrap();
                    let ctx = Some(st.queue.source_title().to_string());
                    st.recorder
                        .on_track_change(Some(track.clone()), ctx, false, now_millis())
                };
                ctrl.persist_listen(flushed);
                if let Some(route) = ctrl.current_route() {
                    route.on_track(&track, resume_ms.unwrap_or(0), true);
                }
            }

            let direct_source: Option<(
                String,
                std::collections::BTreeMap<String, String>,
                bool,
                AudioInfo,
            )> = match &track.source {
                Some(TrackSource::Url { url, headers, live }) => Some((
                    url.clone(),
                    headers.clone(),
                    *live,
                    if *live {
                        AudioInfo::radio()
                    } else {
                        AudioInfo {
                            codec: None,
                            kbps: None,
                            sample_rate: None,
                            bit_depth: None,
                            lossless: false,
                            source_label: "Stream".into(),
                        }
                    },
                )),
                Some(TrackSource::File { path }) => {
                    let is_uri = path.starts_with("content://") || path.starts_with("file://");
                    if !is_uri && !std::path::Path::new(path).is_file() {
                        return ctrl
                            .handle_track_failure(
                                gen_id,
                                &track.video_id,
                                format!("local file not found: {path}"),
                            )
                            .await;
                    }
                    let info = probe_audio_file(std::path::Path::new(path), "Local file");
                    let url = if is_uri {
                        Some(path.clone())
                    } else {
                        url::Url::from_file_path(path).ok().map(|u| u.to_string())
                    };
                    match url {
                        Some(u) => Some((u, Default::default(), false, info)),
                        None => {
                            return ctrl
                                .handle_track_failure(
                                    gen_id,
                                    &track.video_id,
                                    format!("invalid local file path: {path}"),
                                )
                                .await;
                        }
                    }
                }
                _ if is_radio_id(&track.video_id) => ctrl
                    .inner
                    .library
                    .find_radio_station(&track.video_id)
                    .ok()
                    .flatten()
                    .map(|s| (s.stream_url, Default::default(), true, AudioInfo::radio())),
                _ => None,
            };

            let stream_quality = ctrl.inner.downloads.active_stream_quality();
            let resolved = if let Some((url, headers, is_live, info)) = direct_source {
                Ok((url, headers, is_live, info))
            } else if !is_retry {
                if let Some((local_url, local_path, origin)) =
                    ctrl.inner.downloads.resolve_local_audio_with_origin(&track.video_id)
                {
                    let info = probe_audio_file(std::path::Path::new(&local_path), origin);
                    Ok((local_url, Default::default(), false, info))
                } else if let Some(s) = ctrl
                    .inner
                    .state
                    .lock()
                    .unwrap()
                    .take_prefetched_stream(&track.video_id)
                {
                    let info = AudioInfo::from_stream(&s, "Stream");
                    ctrl.inner.downloads.cache_stream_background(
                        track.video_id.clone(),
                        s.url.clone(),
                        s.headers.clone(),
                    );
                    Ok((s.url, s.headers, false, info))
                } else {
                    let po_token = ctrl.inner.state.lock().unwrap().po_token.clone();
                    match ctrl
                        .inner
                        .innertube
                        .resolve_stream_with(&track.video_id, po_token.as_ref(), stream_quality)
                        .await
                    {
                        Ok(s) => {
                            let info = AudioInfo::from_stream(&s, "Stream");
                            ctrl.inner.downloads.cache_stream_background(
                                track.video_id.clone(),
                                s.url.clone(),
                                s.headers.clone(),
                            );
                            Ok((s.url, s.headers, false, info))
                        }
                        Err(err) => {
                            if let Some((fallback_url, fallback_path, origin)) = ctrl
                                .inner
                                .downloads
                                .resolve_local_audio_unchecked_with_origin(&track.video_id)
                            {
                                let info =
                                    probe_audio_file(std::path::Path::new(&fallback_path), origin);
                                Ok((fallback_url, Default::default(), false, info))
                            } else {
                                Err(err)
                            }
                        }
                    }
                }
            } else {
                let po_token = {
                    let mut st = ctrl.inner.state.lock().unwrap();
                    st.prefetched_streams.remove(&track.video_id);
                    st.po_token.clone()
                };
                ctrl.inner
                    .innertube
                    .resolve_stream_with(&track.video_id, po_token.as_ref(), stream_quality)
                    .await
                    .map(|s| {
                        let info = AudioInfo::from_stream(&s, "Stream");
                        (s.url, s.headers, false, info)
                    })
            };

            let (nav, still_current, crossfade_ms) = {
                let mut st = ctrl.inner.state.lock().unwrap();
                let crossfade_ms = if st.crossfade_gen == Some(gen_id) {
                    st.crossfade_gen = None;
                    Some(st.crossfade_ms)
                } else {
                    None
                };
                (st.nav(), st.playback_gen == gen_id, crossfade_ms)
            };
            if !still_current {
                return;
            }

            match resolved {
                Ok((url, headers, is_direct, audio_info)) => {
                    let snap = {
                        let mut st = ctrl.inner.state.lock().unwrap();
                        st.audio_info = Some(audio_info);
                        st.snapshot()
                    };
                    ctrl.emit_state(snap);
                    let artist = track
                        .artists
                        .iter()
                        .map(|a| a.name.as_str())
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let req = LoadAndPlayRequest {
                        url,
                        video_id: Some(track.video_id.clone()),
                        title: Some(track.title.clone()),
                        artist: (!artist.is_empty()).then_some(artist),
                        album: track.album.as_ref().map(|a| a.name.clone()),
                        artwork_url: track.thumbnail.clone(),
                        duration_ms: if is_direct {
                            None
                        } else {
                            track.duration_sec.map(|s| s as i64 * 1000)
                        },
                        start_position_ms: if is_direct { None } else { resume_ms },
                        headers,
                        has_next: nav.has_next,
                        has_previous: nav.has_previous,
                        evict_cache: is_retry || is_direct,
                        crossfade_ms,
                    };
                    if let Err(err) = ctrl.inner.app.player().load_and_play(req).await {
                        ctrl.handle_track_failure(
                            gen_id,
                            &track.video_id,
                            format!("player error: {err}"),
                        )
                        .await;
                    } else {
                        ctrl.maybe_prefetch_next();
                    }
                }
                Err(err) => {
                    ctrl.handle_track_failure(
                        gen_id,
                        &track.video_id,
                        format!("stream resolve failed: {err}"),
                    )
                    .await;
                }
            }
        });
    }

    pub(super) fn maybe_prefetch_next(&self) {
        let (video_id, po_token) = {
            let mut st = self.inner.state.lock().unwrap();
            let Some(next) = st.queue.peek_next() else {
                return;
            };
            if next.source.is_some() || is_radio_id(&next.video_id) {
                return;
            }
            let id = next.video_id.clone();
            if st.has_fresh_prefetch(&id) || st.prefetching_ids.contains(&id) {
                return;
            }
            if self
                .inner
                .downloads
                .resolve_local_audio_with_origin(&id)
                .is_some()
            {
                return;
            }
            st.prefetching_ids.insert(id.clone());
            (id, st.po_token.clone())
        };

        let ctrl = self.clone();
        let quality = self.inner.downloads.active_stream_quality();
        tauri::async_runtime::spawn(async move {
            let res = ctrl
                .inner
                .innertube
                .resolve_stream_with(&video_id, po_token.as_ref(), quality)
                .await;
            let mut st = ctrl.inner.state.lock().unwrap();
            st.prefetching_ids.remove(&video_id);
            if let Ok(stream) = res {
                let url = stream.url.clone();
                let headers = stream.headers.clone();
                st.store_prefetched_stream(video_id.clone(), stream);
                drop(st);
                ctrl.inner
                    .downloads
                    .cache_stream_background(video_id, url, headers);
            }
        });
    }

    /// Re-resolves once on stream expiry (HTTP 403) or playback error before skipping (SPEC §7).
    pub(super) async fn handle_track_failure(&self, gen_id: u64, video_id: &str, reason: String) {
        let recovery = self
            .inner
            .state
            .lock()
            .unwrap()
            .plan_failure_recovery(gen_id, video_id, reason);

        match recovery {
            FailureRecovery::Ignore => {}
            FailureRecovery::Retry {
                track,
                new_gen,
                resume_ms,
            } => {
                self.emit_both();
                self.spawn_resolve_and_play(new_gen, track, resume_ms, true);
            }
            FailureRecovery::Skip { track, new_gen } => {
                self.emit_both();
                self.spawn_resolve_and_play(new_gen, track, None, false);
            }
            FailureRecovery::Stop => {
                self.emit_both();
                let _ = self.inner.app.player().stop().await;
            }
        }
    }

    pub(super) async fn on_native_event(&self, event: PlayerEvent) {
        match event {
            PlayerEvent::State {
                is_playing,
                playback_state,
                position_ms,
                duration_ms,
                video_id,
            } => {
                let casting = self.current_route().is_some();
                let (snap, save_progress, save_session, listen_hit, crossfade) = {
                    let mut st = self.inner.state.lock().unwrap();
                    if let (Some(ev_id), Some(cur)) =
                        (video_id.as_deref(), st.queue.current_track())
                    {
                        if ev_id != cur.video_id {
                            return;
                        }
                    }
                    let was_playing = st.playing;
                    st.playing = is_playing;
                    st.buffering = playback_state == "BUFFERING";
                    st.position_ms = position_ms.max(0);
                    if duration_ms > 0 {
                        st.duration_ms = duration_ms;
                    }
                    if playback_state == "READY" && is_playing {
                        st.error = None;
                        if position_ms >= 10_000 {
                            st.retried_this_track = false;
                        }
                    }
                    let paused_now = was_playing && !is_playing;
                    let save_session =
                        paused_now || (st.position_ms - st.last_saved_session_ms).abs() >= 5_000;
                    if save_session {
                        st.last_saved_session_ms = st.position_ms;
                    }
                    let save_progress = st
                        .active_episode
                        .as_ref()
                        .zip(st.queue.current_track())
                        .filter(|(ep, cur)| ep.video_id == cur.video_id)
                        .and_then(|(ep, _)| {
                            let delta = (st.position_ms - st.last_saved_progress_ms).abs();
                            if delta >= 5_000 || paused_now {
                                Some((ep.clone(), st.position_ms, st.duration_ms))
                            } else {
                                None
                            }
                        });
                    if save_progress.is_some() {
                        st.last_saved_progress_ms = st.position_ms;
                    }
                    let listen_hit = st.recorder.on_play_state(is_playing, now_millis());
                    // Advance early so the next song fades in; the old track's Ended is then ignored.
                    let crossfade = !casting && st.crossfade_due();
                    if crossfade {
                        st.ended_gen = Some(st.playback_gen);
                        st.crossfade_gen = Some(st.playback_gen + 1);
                    }
                    let ended_listen = crossfade.then(|| st.recorder.on_ended(now_millis())).flatten();
                    (
                        st.snapshot(),
                        save_progress,
                        save_session,
                        listen_hit,
                        crossfade.then_some(ended_listen),
                    )
                };
                self.persist_listen(listen_hit);
                if let Some((ep, pos, dur)) = save_progress {
                    let _ = self.inner.library.save_episode_progress(&ep, pos, dur, None);
                }
                if save_session {
                    self.persist_session_now();
                }
                self.emit_state(snap);
                if let Some(ended_listen) = crossfade {
                    self.persist_listen(ended_listen);
                    let _ = self.advance_queue(true).await;
                }
            }
            PlayerEvent::Ended { video_id } => {
                let (should_advance, ended_listen) = {
                    let mut st = self.inner.state.lock().unwrap();
                    let advance = if st.ended_gen == Some(st.playback_gen) {
                        false
                    } else if let (Some(ev_id), Some(cur)) =
                        (video_id.as_deref(), st.queue.current_track())
                    {
                        if ev_id == cur.video_id {
                            st.ended_gen = Some(st.playback_gen);
                            true
                        } else {
                            false
                        }
                    } else {
                        st.ended_gen = Some(st.playback_gen);
                        true
                    };
                    let flushed = advance.then(|| st.recorder.on_ended(now_millis())).flatten();
                    (advance, flushed)
                };
                self.persist_listen(ended_listen);
                if should_advance {
                    self.flush_podcast_progress(true);
                    let _ = self.advance_queue(true).await;
                }
            }
            PlayerEvent::Error {
                video_id,
                http_status,
                code,
                message,
            } => {
                let (gen_id, active_id) = {
                    let st = self.inner.state.lock().unwrap();
                    (
                        st.playback_gen,
                        st.queue.current_track().map(|t| t.video_id.clone()),
                    )
                };
                let Some(active_id) = active_id else {
                    return;
                };
                if let Some(ref ev_id) = video_id {
                    if ev_id != &active_id {
                        return;
                    }
                }
                let reason = match http_status {
                    Some(status) => format!("HTTP {status} ({code}): {message}"),
                    None => format!("{code}: {message}"),
                };
                self.handle_track_failure(gen_id, &active_id, reason).await;
            }
            PlayerEvent::RemoteCommand { command } => match command.as_str() {
                "next" => {
                    let _ = self.skip_next().await;
                }
                "previous" => {
                    let _ = self.skip_previous().await;
                }
                "play" => {
                    let _ = self.resume().await;
                }
                "pause" => {
                    let _ = self.pause().await;
                }
                "stop" => {
                    let _ = self.stop().await;
                }
                _ => {}
            },
        }
    }
}
