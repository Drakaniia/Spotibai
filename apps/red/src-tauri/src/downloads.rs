use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use spotibai_core::catalog::types::Track;
use spotibai_core::downloads::{DownloadClient, extension_for_download, sanitize_filename, sniff_audio_container};
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::innertube::potoken::PoTokenPair;
use spotibai_core::library::{
    DownloadEntry, DownloadSettings, DownloadState, DownloadedList, LibraryStore, StorageStats,
};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::Notify;

#[derive(Debug, Clone, Copy)]
struct DeviceConditions {
    on_wifi: bool,
    battery_pct: u8,
    charging: bool,
}

impl Default for DeviceConditions {
    fn default() -> Self {
        Self {
            on_wifi: true,
            battery_pct: 100,
            charging: true,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadsSnapshot {
    pub entries: Vec<DownloadEntry>,
    pub lists: Vec<DownloadedList>,
    pub settings: DownloadSettings,
    pub stats: StorageStats,
}

#[derive(Clone)]
pub struct DownloadManager {
    inner: Arc<Inner>,
}

struct Inner {
    app: AppHandle,
    library: Arc<LibraryStore>,
    innertube: InnertubeClient,
    http: DownloadClient,
    downloads_dir: PathBuf,
    cache_dir: PathBuf,
    export_dir: Option<PathBuf>,
    notify: Arc<Notify>,
    po_token: Mutex<Option<PoTokenPair>>,
    cancelled: Mutex<HashSet<String>>,
    caching_in_flight: Mutex<HashSet<String>>,
    conditions: Mutex<DeviceConditions>,
}

impl DownloadManager {
    pub fn new(app: AppHandle, innertube: InnertubeClient, library: Arc<LibraryStore>) -> Self {
        let downloads_dir = app
            .path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("downloads");
        let cache_dir = app
            .path()
            .app_cache_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("audio_cache");
        let export_dir = app.path().audio_dir().ok().map(|p| p.join("Spotibai"));

        let _ = library.requeue_interrupted_downloads();

        let mgr = Self {
            inner: Arc::new(Inner {
                app,
                library,
                innertube,
                http: DownloadClient::new(),
                downloads_dir,
                cache_dir,
                export_dir,
                notify: Arc::new(Notify::new()),
                po_token: Mutex::new(None),
                cancelled: Mutex::new(HashSet::new()),
                caching_in_flight: Mutex::new(HashSet::new()),
                conditions: Mutex::new(DeviceConditions::default()),
            }),
        };

        mgr.spawn_workers();
        mgr
    }

    fn spawn_workers(&self) {
        let mgr = self.clone();
        tauri::async_runtime::spawn(async move {
            mgr.worker_loop().await;
        });

        let smart_mgr = self.clone();
        tauri::async_runtime::spawn(async move {
            // Initial startup delay so app boot and auth restore settle first.
            tokio::time::sleep(Duration::from_secs(12)).await;
            loop {
                let _ = smart_mgr.run_smart_downloads().await;
                tokio::time::sleep(Duration::from_secs(15 * 60)).await;
            }
        });
    }

    pub fn set_po_token(&self, pair: Option<PoTokenPair>) {
        if let Ok(mut guard) = self.inner.po_token.lock() {
            *guard = pair;
        }
    }

    pub fn set_device_conditions(&self, on_wifi: bool, battery_pct: u8, charging: bool) {
        if let Ok(mut guard) = self.inner.conditions.lock() {
            *guard = DeviceConditions {
                on_wifi,
                battery_pct,
                charging,
            };
        }
        self.inner.notify.notify_one();
    }

    pub fn snapshot(&self) -> Result<DownloadsSnapshot, String> {
        Ok(DownloadsSnapshot {
            entries: self.inner.library.list_downloads().map_err(|e| e.to_string())?,
            lists: self
                .inner
                .library
                .list_downloaded_lists()
                .map_err(|e| e.to_string())?,
            settings: self
                .inner
                .library
                .get_download_settings()
                .map_err(|e| e.to_string())?,
            stats: self.inner.library.storage_stats().map_err(|e| e.to_string())?,
        })
    }

    pub fn emit_changed(&self) {
        if let Ok(snap) = self.snapshot() {
            let _ = self.inner.app.emit("downloads://changed", &snap);
        }
    }

    pub fn enqueue_track(&self, track: Track) -> Result<DownloadEntry, String> {
        if let Ok(mut c) = self.inner.cancelled.lock() {
            c.remove(&track.video_id);
        }
        let entry = self
            .inner
            .library
            .enqueue_download(&track, false)
            .map_err(|e| e.to_string())?;
        self.emit_changed();
        self.inner.notify.notify_one();
        Ok(entry)
    }

    pub fn enqueue_list(&self, list: DownloadedList) -> Result<(), String> {
        let tracks = list.tracks.clone();
        self.inner
            .library
            .upsert_downloaded_list(&list)
            .map_err(|e| e.to_string())?;
        for track in tracks {
            if track.video_id.trim().is_empty() {
                continue;
            }
            if let Ok(mut c) = self.inner.cancelled.lock() {
                c.remove(&track.video_id);
            }
            let _ = self.inner.library.enqueue_download(&track, false);
        }
        self.emit_changed();
        self.inner.notify.notify_one();
        Ok(())
    }

    pub fn retry_track(&self, video_id: &str) -> Result<(), String> {
        let Some(entry) = self
            .inner
            .library
            .get_download(video_id)
            .map_err(|e| e.to_string())?
        else {
            return Err("download not found".into());
        };
        if let Ok(mut c) = self.inner.cancelled.lock() {
            c.remove(video_id);
        }
        self.inner
            .library
            .enqueue_download(&entry.track, entry.smart_download)
            .map_err(|e| e.to_string())?;
        self.emit_changed();
        self.inner.notify.notify_one();
        Ok(())
    }

    pub fn remove_track(&self, video_id: &str) -> Result<(), String> {
        if let Ok(mut c) = self.inner.cancelled.lock() {
            c.insert(video_id.to_string());
        }
        if let Some(removed) = self
            .inner
            .library
            .remove_download(video_id)
            .map_err(|e| e.to_string())?
        {
            if let Some(path) = removed.file_path {
                let _ = std::fs::remove_file(path);
            }
            if let Some(exported) = removed.exported_path {
                let _ = std::fs::remove_file(exported);
            }
        }
        let part = self.inner.downloads_dir.join(format!("{video_id}.part"));
        let _ = std::fs::remove_file(part);
        self.emit_changed();
        Ok(())
    }

    pub fn remove_list(&self, id: &str) -> Result<(), String> {
        if let Some(list) = self
            .inner
            .library
            .remove_downloaded_list(id)
            .map_err(|e| e.to_string())?
        {
            let remaining_lists = self
                .inner
                .library
                .list_downloaded_lists()
                .map_err(|e| e.to_string())?;
            let still_referenced: HashSet<String> = remaining_lists
                .into_iter()
                .flat_map(|l| l.tracks.into_iter().map(|t| t.video_id))
                .collect();
            for track in list.tracks {
                if !still_referenced.contains(&track.video_id) {
                    let _ = self.remove_track(&track.video_id);
                }
            }
        }
        self.emit_changed();
        Ok(())
    }

    pub async fn update_settings(&self, settings: DownloadSettings) -> Result<DownloadSettings, String> {
        let saved = self
            .inner
            .library
            .set_download_settings(&settings)
            .map_err(|e| e.to_string())?;

        // Enforce cache limit immediately if lowered.
        let limit_bytes = saved.song_cache_limit_mb.saturating_mul(1024 * 1024);
        if let Ok(evicted) = self.inner.library.evict_audio_cache_to_limit(limit_bytes) {
            for e in evicted {
                let _ = std::fs::remove_file(&e.file_path);
            }
        }

        // Trim smart downloads if disabled or limit lowered, without touching manual downloads.
        self.trim_smart_downloads(&saved);
        self.emit_changed();
        self.inner.notify.notify_one();

        if saved.smart_downloads {
            let mgr = self.clone();
            tauri::async_runtime::spawn(async move {
                let _ = mgr.run_smart_downloads().await;
            });
        }
        Ok(saved)
    }

    fn trim_smart_downloads(&self, settings: &DownloadSettings) {
        let Ok(entries) = self.inner.library.list_downloads() else {
            return;
        };
        let mut smart: Vec<DownloadEntry> =
            entries.into_iter().filter(|e| e.smart_download).collect();
        smart.sort_by(|a, b| b.added_at.cmp(&a.added_at));

        if !settings.smart_downloads {
            // Cancel pending smart downloads when turned off; keep already finished tracks.
            for entry in smart {
                if entry.state != DownloadState::Done {
                    let _ = self.remove_track(&entry.video_id);
                }
            }
            return;
        }

        let keep = settings.smart_download_limit.clamp(10, 500) as usize;
        for entry in smart.into_iter().skip(keep) {
            let _ = self.remove_track(&entry.video_id);
        }
    }

    pub async fn run_smart_downloads(&self) -> Result<usize, String> {
        let settings = self
            .inner
            .library
            .get_download_settings()
            .map_err(|e| e.to_string())?;
        if !settings.smart_downloads {
            return Ok(0);
        }
        let cond = self
            .inner
            .conditions
            .lock()
            .map(|g| *g)
            .unwrap_or_default();
        if settings.wifi_only && !cond.on_wifi {
            return Ok(0);
        }
        if !cond.charging && cond.battery_pct < settings.smart_download_min_battery {
            return Ok(0);
        }

        let limit = settings.smart_download_limit.clamp(10, 500) as usize;
        let candidates = self
            .inner
            .library
            .smart_download_candidates(limit)
            .map_err(|e| e.to_string())?;

        let existing = self
            .inner
            .library
            .list_downloads()
            .map_err(|e| e.to_string())?;
        let existing_ids: HashSet<String> = existing.iter().map(|e| e.video_id.clone()).collect();
        let current_smart = existing.iter().filter(|e| e.smart_download).count();
        let mut budget = limit.saturating_sub(current_smart);
        let mut added = 0usize;

        for track in candidates {
            if budget == 0 {
                break;
            }
            if track.video_id.trim().is_empty() || existing_ids.contains(&track.video_id) {
                continue;
            }
            if self.inner.library.enqueue_download(&track, true).is_ok() {
                budget -= 1;
                added += 1;
            }
        }

        if added > 0 {
            self.emit_changed();
            self.inner.notify.notify_one();
        }
        Ok(added)
    }

    pub fn clear_audio_cache(&self) -> Result<StorageStats, String> {
        let evicted = self
            .inner
            .library
            .clear_audio_cache()
            .map_err(|e| e.to_string())?;
        for e in evicted {
            let _ = std::fs::remove_file(&e.file_path);
        }
        self.emit_changed();
        self.inner.library.storage_stats().map_err(|e| e.to_string())
    }

    /// Active streaming quality ceiling based on current Wi-Fi vs cellular conditions.
    pub fn active_stream_quality(&self) -> spotibai_core::innertube::StreamQuality {
        let settings = self
            .inner
            .library
            .get_download_settings()
            .unwrap_or_default();
        let on_wifi = self
            .inner
            .conditions
            .lock()
            .map(|c| c.on_wifi)
            .unwrap_or(true);
        let q = if on_wifi {
            settings.stream_quality_wifi
        } else {
            settings.stream_quality_cellular
        };
        q.to_stream_quality(false)
    }

    /// Returns a `file://` URL if the track is available locally (download first, then audio cache).
    pub fn resolve_local_audio(&self, video_id: &str) -> Option<String> {
        self.resolve_local_audio_with_origin(video_id).map(|(u, _, _)| u)
    }

    /// Returns `(file:// URL, filesystem path, origin label)` when available locally and allowed online.
    pub fn resolve_local_audio_with_origin(&self, video_id: &str) -> Option<(String, String, &'static str)> {
        let settings = self.inner.library.get_download_settings().ok()?;
        if settings.stream_downloads_when_online {
            return None;
        }
        self.resolve_local_audio_unchecked_with_origin(video_id)
    }

    /// Fallback local resolution even if `stream_downloads_when_online` is enabled (used when offline).
    pub fn resolve_local_audio_unchecked_with_origin(
        &self,
        video_id: &str,
    ) -> Option<(String, String, &'static str)> {
        if let Ok(Some(dl)) = self.inner.library.get_download(video_id) {
            if dl.state == DownloadState::Done {
                if let Some(path) = dl.file_path {
                    if Path::new(&path).is_file() {
                        if let Ok(u) = url::Url::from_file_path(&path) {
                            return Some((u.to_string(), path, "Downloaded"));
                        }
                    }
                }
            }
        }
        if let Ok(Some(cached)) = self.inner.library.get_audio_cache(video_id) {
            if Path::new(&cached.file_path).is_file() {
                if let Ok(u) = url::Url::from_file_path(&cached.file_path) {
                    return Some((u.to_string(), cached.file_path, "Cached"));
                }
            }
        }
        None
    }

    pub fn cache_stream_background(
        &self,
        video_id: String,
        url: String,
        headers: BTreeMap<String, String>,
    ) {
        let mgr = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(settings) = mgr.inner.library.get_download_settings() else {
                return;
            };
            if settings.song_cache_limit_mb == 0 {
                return;
            }
            if let Ok(Some(dl)) = mgr.inner.library.get_download(&video_id) {
                if dl.state == DownloadState::Done {
                    return;
                }
            }
            if let Ok(Some(cached)) = mgr.inner.library.get_audio_cache(&video_id) {
                if Path::new(&cached.file_path).is_file() {
                    return;
                }
            }
            {
                let Ok(mut inflight) = mgr.inner.caching_in_flight.lock() else {
                    return;
                };
                if !inflight.insert(video_id.clone()) {
                    return;
                }
            }

            let part_path = mgr.inner.cache_dir.join(format!("{video_id}.part"));
            let res = mgr
                .inner
                .http
                .download_to_file(&url, &headers, &part_path, || false, |_, _| {})
                .await;

            if let Ok((bytes, mime, magic, magic_len)) = res {
                if sniff_audio_container(&magic[..magic_len]).is_some() {
                    let ext = extension_for_download(
                    mime.as_deref(),
                    &magic[..magic_len],
                    settings.save_opus_as_ogg,
                );
                    let final_path = mgr.inner.cache_dir.join(format!("{video_id}.{ext}"));
                    if tokio::fs::rename(&part_path, &final_path).await.is_ok() {
                        let path_str = final_path.to_string_lossy().to_string();
                        let _ = mgr.inner.library.upsert_audio_cache(
                            &video_id,
                            &path_str,
                            bytes,
                            mime.as_deref(),
                        );
                        let limit = settings.song_cache_limit_mb.saturating_mul(1024 * 1024);
                        if let Ok(evicted) = mgr.inner.library.evict_audio_cache_to_limit(limit) {
                            for e in evicted {
                                let _ = std::fs::remove_file(&e.file_path);
                            }
                        }
                        mgr.emit_changed();
                    }
                } else {
                    let _ = tokio::fs::remove_file(&part_path).await;
                }
            } else {
                let _ = tokio::fs::remove_file(&part_path).await;
            }

            if let Ok(mut inflight) = mgr.inner.caching_in_flight.lock() {
                inflight.remove(&video_id);
            }
        });
    }

    async fn worker_loop(&self) {
        loop {
            let next = self.inner.library.next_queued_download().ok().flatten();
            let Some(entry) = next else {
                self.inner.notify.notified().await;
                continue;
            };

            let settings = self
                .inner
                .library
                .get_download_settings()
                .unwrap_or_default();
            let cond = self
                .inner
                .conditions
                .lock()
                .map(|g| *g)
                .unwrap_or_default();
            if settings.wifi_only && !cond.on_wifi {
                self.inner.notify.notified().await;
                continue;
            }
            if entry.smart_download
                && !cond.charging
                && cond.battery_pct < settings.smart_download_min_battery
            {
                self.inner.notify.notified().await;
                continue;
            }

            self.process_one(entry, &settings).await;
        }
    }

    async fn process_one(&self, entry: DownloadEntry, settings: &DownloadSettings) {
        let video_id = entry.video_id.clone();
        let _ = self.inner.library.set_download_state(
            &video_id,
            DownloadState::Downloading,
            0,
            None,
            None,
        );
        self.emit_changed();

        let po_token = self
            .inner
            .po_token
            .lock()
            .ok()
            .and_then(|g| g.clone());
        let quality = settings
            .quality
            .to_stream_quality(settings.export_compatible_downloads);
        let stream = match self
            .inner
            .innertube
            .resolve_stream_with(&video_id, po_token.as_ref(), quality)
            .await
        {
            Ok(s) => s,
            Err(e) => {
                let _ = self.inner.library.set_download_state(
                    &video_id,
                    DownloadState::Failed,
                    0,
                    None,
                    Some(&e.to_string()),
                );
                self.emit_changed();
                return;
            }
        };

        let part_path = self.inner.downloads_dir.join(format!("{video_id}.part"));
        let mut last_emit = Instant::now();
        let mgr_ref = self;
        let vid_ref = &video_id;

        let res = self
            .inner
            .http
            .download_to_file(
                &stream.url,
                &stream.headers,
                &part_path,
                || {
                    mgr_ref
                        .inner
                        .cancelled
                        .lock()
                        .map(|c| c.contains(vid_ref))
                        .unwrap_or(false)
                },
                |bytes, total| {
                    if last_emit.elapsed() >= Duration::from_millis(250) {
                        last_emit = Instant::now();
                        let _ = mgr_ref.inner.library.set_download_state(
                            vid_ref,
                            DownloadState::Downloading,
                            bytes,
                            total,
                            None,
                        );
                        mgr_ref.emit_changed();
                    }
                },
            )
            .await;

        match res {
            Ok((bytes, mime, magic, magic_len)) => {
                if sniff_audio_container(&magic[..magic_len]).is_none() {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some("Downloaded file was not valid audio"),
                    );
                    self.emit_changed();
                    return;
                }

                let ext = extension_for_download(
                    mime.as_deref(),
                    &magic[..magic_len],
                    settings.save_opus_as_ogg,
                );
                let final_path = self.inner.downloads_dir.join(format!("{video_id}.{ext}"));
                if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
                    let _ = tokio::fs::remove_file(&part_path).await;
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some(&format!("save failed: {e}")),
                    );
                    self.emit_changed();
                    return;
                }

                let exported_path = if settings.export_compatible_downloads && ext == "m4a" {
                    self.export_m4a(&entry.track, &final_path).await
                } else {
                    None
                };

                let _ = self.inner.library.mark_download_done(
                    &video_id,
                    &final_path.to_string_lossy(),
                    exported_path.as_deref(),
                    bytes,
                    mime.as_deref(),
                );
                self.emit_changed();
            }
            Err(err) => {
                if err != "cancelled" {
                    let _ = self.inner.library.set_download_state(
                        &video_id,
                        DownloadState::Failed,
                        0,
                        None,
                        Some(&err),
                    );
                }
                self.emit_changed();
            }
        }
    }

    async fn export_m4a(&self, track: &Track, source: &Path) -> Option<String> {
        let dir = self.inner.export_dir.as_ref()?;
        if tokio::fs::create_dir_all(dir).await.is_err() {
            return None;
        }
        let artist = track
            .artists
            .iter()
            .map(|a| a.name.as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        let base = if artist.is_empty() {
            sanitize_filename(&track.title)
        } else {
            sanitize_filename(&format!("{artist} - {}", track.title))
        };
        let dest = dir.join(format!("{base} ({}).m4a", track.video_id));
        tokio::fs::copy(source, &dest).await.ok()?;
        Some(dest.to_string_lossy().to_string())
    }
}
