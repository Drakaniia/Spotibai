use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use spotibai_core::downloads::{extension_for_download, sniff_audio_container};
use spotibai_core::library::{DownloadEntry, DownloadState};

use super::helpers::mime_for_path;
use super::tagger::finalize_track_file;
use super::{DownloadService, MAX_CONCURRENCY, MIN_CONCURRENCY};

impl DownloadService {
    pub(super) fn spawn_scheduler(&self) {
        let svc = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                if svc.inner.paused.load(Ordering::Relaxed) {
                    svc.inner.notify.notified().await;
                    continue;
                }
                let limit = svc
                    .inner
                    .max_concurrency
                    .load(Ordering::Relaxed)
                    .clamp(MIN_CONCURRENCY, MAX_CONCURRENCY);

                let mut started_any = false;
                loop {
                    if svc.inner.paused.load(Ordering::Relaxed) {
                        break;
                    }
                    let active = svc.inner.in_flight.lock().map(|s| s.len()).unwrap_or(0);
                    if active >= limit {
                        break;
                    }
                    let next = svc.pick_next_queued();
                    let Some(entry) = next else {
                        break;
                    };
                    started_any = true;
                    let worker = svc.clone();
                    tauri::async_runtime::spawn(async move {
                        let vid = entry.video_id.clone();
                        worker.process_one(entry).await;
                        if let Ok(mut set) = worker.inner.in_flight.lock() {
                            set.remove(&vid);
                        }
                        if let Ok(mut c) = worker.inner.cancelled.lock() {
                            c.remove(&vid);
                        }
                        worker.inner.notify.notify_one();
                    });
                }

                if !started_any {
                    svc.inner.notify.notified().await;
                } else {
                    tokio::time::sleep(Duration::from_millis(80)).await;
                }
            }
        });
    }

    fn pick_next_queued(&self) -> Option<DownloadEntry> {
        let entries = self.inner.library.list_downloads().ok()?;
        let mut inflight = self.inner.in_flight.lock().ok()?;
        let mut queued: Vec<DownloadEntry> = entries
            .into_iter()
            .filter(|e| e.state == DownloadState::Queued && !inflight.contains(&e.video_id))
            .collect();
        queued.sort_by_key(|e| e.added_at);
        let first = queued.into_iter().next()?;
        inflight.insert(first.video_id.clone());
        Some(first)
    }

    async fn process_one(&self, entry: DownloadEntry) {
        let video_id = entry.video_id.clone();
        if self.is_cancelled(&video_id) {
            return;
        }
        let settings = self
            .inner
            .library
            .get_download_settings()
            .unwrap_or_default();

        let _ = self.inner.library.set_download_state(
            &video_id,
            DownloadState::Downloading,
            0,
            None,
            None,
        );
        self.emit_snapshot();

        let quality = settings.quality.to_stream_quality(false);
        let stream = match self
            .inner
            .innertube
            .resolve_stream_with(&video_id, None, quality)
            .await
        {
            Ok(s) => s,
            Err(e) => {
                if !self.is_cancelled(&video_id) {
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some(&e.to_string()),
                    );
                    self.emit_snapshot();
                }
                return;
            }
        };

        let downloads_dir = self.current_downloads_dir();
        let part_path = downloads_dir.join(format!("{video_id}.part"));
        let mut last_emit = Instant::now();
        let svc_ref = self;
        let vid_ref = &video_id;

        let res = self
            .inner
            .http
            .download_to_file(
                &stream.url,
                &stream.headers,
                &part_path,
                || svc_ref.is_cancelled(vid_ref),
                |bytes, total| {
                    if last_emit.elapsed() >= Duration::from_millis(250) {
                        last_emit = Instant::now();
                        let _ = svc_ref.inner.library.set_download_state(
                            vid_ref,
                            DownloadState::Downloading,
                            bytes,
                            total,
                            None,
                        );
                        svc_ref.emit_snapshot();
                    }
                },
            )
            .await;

        match res {
            Ok((_bytes, mime, magic, magic_len)) => {
                if sniff_audio_container(&magic[..magic_len]).is_none() {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some("Downloaded file was not valid audio"),
                    );
                    self.emit_snapshot();
                    return;
                }
                let ext = extension_for_download(
                    mime.as_deref(),
                    &magic[..magic_len],
                    settings.save_opus_as_ogg,
                );
                let raw_mime = mime_for_path(Path::new(&format!("a.{ext}")), mime.as_deref());
                let raw_path = downloads_dir.join(format!(".raw_{video_id}.{ext}"));
                if let Err(e) = tokio::fs::rename(&part_path, &raw_path).await {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some(&format!("Save failed: {e}")),
                    );
                    self.emit_snapshot();
                    return;
                }
                let finalized = match finalize_track_file(
                    &self.inner.web_http,
                    &downloads_dir,
                    &raw_path,
                    ext,
                    raw_mime,
                    &entry.track,
                    None,
                )
                .await
                {
                    Ok(f) => f,
                    Err(err) => {
                        let _ = tokio::fs::remove_file(&raw_path).await;
                        let _ = self.inner.library.set_download_state(
                            &video_id,
                            DownloadState::Failed,
                            0,
                            None,
                            Some(&err),
                        );
                        self.emit_snapshot();
                        return;
                    }
                };
                let _ = self.inner.library.mark_download_done(
                    &video_id,
                    &finalized.path.to_string_lossy(),
                    None,
                    finalized.bytes,
                    Some(finalized.mime),
                );
                self.emit_snapshot();
            }
            Err(err) => {
                let _ = tokio::fs::remove_file(&part_path).await;
                if err != "cancelled" && !self.is_cancelled(&video_id) {
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some(&err),
                    );
                    self.emit_snapshot();
                }
            }
        }
    }

    fn is_cancelled(&self, video_id: &str) -> bool {
        self.inner
            .cancelled
            .lock()
            .map(|c| c.contains(video_id))
            .unwrap_or(false)
    }
}
