use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use spotibai_core::catalog::types::Track;
use spotibai_core::downloads::{
    extension_for_download, sanitize_filename, sniff_audio_container, DownloadClient,
};
use spotibai_core::innertube::{parser, InnertubeClient};
use spotibai_core::library::{DownloadEntry, DownloadState, DownloadedList, LibraryStore};
use tauri::{Manager, WebviewWindow};
use tokio::sync::Notify;

use crate::updater::{self, UpdateService};

pub const LOCAL_AUDIO_PREFIX: &str = "https://open.spotify.com/__spotibai_audio/";
const DEFAULT_CONCURRENCY: usize = 2;
const MIN_CONCURRENCY: usize = 1;
const MAX_CONCURRENCY: usize = 6;
const MAX_RANGE_CHUNK_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PLAYLIST_PAGES: usize = 5;

mod helpers;
mod resolver;
mod types;

pub use helpers::{parse_local_audio_id, AudioSlice};
use helpers::*;
use types::*;

#[derive(Clone)]
pub struct DownloadService {
    inner: Arc<Inner>,
}

struct Inner {
    window: WebviewWindow,
    library: Arc<LibraryStore>,
    innertube: InnertubeClient,
    http: DownloadClient,
    web_http: reqwest::Client,
    downloads_dir: PathBuf,
    config_path: PathBuf,
    notify: Arc<Notify>,
    max_concurrency: AtomicUsize,
    matching_count: AtomicUsize,
    in_flight: Mutex<HashSet<String>>,
    cancelled: Mutex<HashSet<String>>,
    updater: UpdateService,
}

impl DownloadService {
    pub fn init(app_data_dir: &Path, window: WebviewWindow) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir).map_err(|e| format!("create app data dir: {e}"))?;
        let downloads_dir = app_data_dir.join("downloads");
        fs::create_dir_all(&downloads_dir).map_err(|e| format!("create downloads dir: {e}"))?;
        let db_path = app_data_dir.join("spotibai_downloads.db");
        let config_path = downloads_dir.join("spotibai_config.json");

        let library = Arc::new(LibraryStore::open(&db_path).map_err(|e| e.to_string())?);
        let _ = library.requeue_interrupted_downloads();

        let cfg = load_config(&config_path);
        let web_http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(12))
            .timeout(Duration::from_secs(20))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .unwrap_or_default();

        let service = Self {
            inner: Arc::new(Inner {
                window,
                library,
                innertube: InnertubeClient::new(),
                http: DownloadClient::new(),
                web_http,
                downloads_dir,
                config_path,
                notify: Arc::new(Notify::new()),
                max_concurrency: AtomicUsize::new(cfg.concurrency.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY)),
                matching_count: AtomicUsize::new(0),
                in_flight: Mutex::new(HashSet::new()),
                cancelled: Mutex::new(HashSet::new()),
                updater: UpdateService::new(),
            }),
        };

        service.spawn_scheduler();
        Ok(service)
    }

    pub fn handle_raw_message(&self, raw: &str) {
        let env: BridgeEnvelope = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(err) => {
                eprintln!("spotibai downloads invalid command: {err}");
                return;
            }
        };
        let svc = self.clone();
        tauri::async_runtime::spawn(async move {
            let id = env.id;
            match svc.dispatch(env.command).await {
                Ok(data) => svc.emit_event(&json!({
                    "type": "reply",
                    "id": id,
                    "ok": true,
                    "data": data,
                })),
                Err(err) => svc.emit_event(&json!({
                    "type": "reply",
                    "id": id,
                    "ok": false,
                    "error": err,
                })),
            }
        });
    }

    pub fn resolve_audio_file(&self, video_id: &str) -> Option<(PathBuf, &'static str)> {
        if !is_valid_video_id(video_id) {
            return None;
        }
        let entry = self.inner.library.get_download(video_id).ok().flatten()?;
        if entry.state != DownloadState::Done {
            return None;
        }
        let path = PathBuf::from(entry.file_path?);
        if !path.is_file() || !self.is_inside_downloads_dir(&path) {
            return None;
        }
        let mime = mime_for_path(&path, entry.mime_type.as_deref());
        Some((path, mime))
    }

    pub fn read_audio_range(
        &self,
        video_id: &str,
        range_header: Option<&str>,
    ) -> Option<AudioSlice> {
        let (path, mime) = self.resolve_audio_file(video_id)?;
        let mut file = File::open(&path).ok()?;
        let total = file.metadata().ok()?.len();
        if total == 0 {
            return None;
        }

        let (start, end, is_partial) = match range_header.and_then(|h| parse_range_u64(h, total)) {
            Some((s, requested_end)) => {
                let capped_end = requested_end.min(s.saturating_add(MAX_RANGE_CHUNK_BYTES - 1));
                (s, capped_end.min(total - 1), true)
            }
            None => (0, total - 1, false),
        };

        let len = (end - start + 1) as usize;
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = vec![0u8; len];
        file.read_exact(&mut bytes).ok()?;

        Some(AudioSlice {
            mime,
            bytes,
            start,
            end,
            total,
            is_partial,
        })
    }

    fn is_inside_downloads_dir(&self, candidate: &Path) -> bool {
        let Ok(base) = fs::canonicalize(&self.inner.downloads_dir) else {
            return false;
        };
        let Ok(target) = fs::canonicalize(candidate) else {
            return false;
        };
        target.starts_with(&base)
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
            concurrency: self.inner.max_concurrency.load(Ordering::Relaxed),
            downloads_dir: self.inner.downloads_dir.to_string_lossy().to_string(),
            platform: if cfg!(target_os = "android") {
                "android"
            } else {
                "desktop"
            },
            matching_count: self.inner.matching_count.load(Ordering::Relaxed),
        })
    }

    fn emit_snapshot(&self) {
        if let Ok(snap) = self.snapshot() {
            self.emit_event(&json!({ "type": "snapshot", "data": snap }));
        }
    }

    fn emit_toast(&self, message: &str, level: &str) {
        self.emit_event(&json!({
            "type": "toast",
            "message": message,
            "level": level,
        }));
    }

    fn emit_event(&self, payload: &Value) {
        if let Ok(encoded) = serde_json::to_string(payload) {
            let script = format!(
                "window.__spotibaiDownloadsEvent && window.__spotibaiDownloadsEvent({encoded});"
            );
            let _ = self.inner.window.eval(script);
        }
    }

    async fn dispatch(&self, cmd: Command) -> Result<Value, String> {
        match cmd {
            Command::Snapshot => serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string()),
            Command::Search { query } => {
                let q = query.trim();
                if q.is_empty() {
                    return Ok(json!({ "songs": [], "albums": [], "playlists": [] }));
                }
                let raw = self
                    .inner
                    .innertube
                    .search_raw(q, None)
                    .await
                    .map_err(|e| e.to_string())?;
                let parsed = parser::parse_search(&raw);
                let resp = SearchResponse {
                    songs: parsed.songs,
                    albums: parsed.albums,
                    playlists: parsed.playlists,
                };
                serde_json::to_value(resp).map_err(|e| e.to_string())
            }
            Command::ResolveUrl { url } => {
                let preview = self.resolve_input_url(url.trim()).await?;
                serde_json::to_value(preview).map_err(|e| e.to_string())
            }
            Command::EnqueueTrack { track } => {
                let entry = self.enqueue_track(track)?;
                serde_json::to_value(entry).map_err(|e| e.to_string())
            }
            Command::EnqueueSpotifyTrack { query } => {
                let track = self.match_spotify_track(&query).await?;
                let entry = self.enqueue_track(track)?;
                serde_json::to_value(entry).map_err(|e| e.to_string())
            }
            Command::EnqueueBatch {
                list,
                tracks,
                spotify_tracks,
            } => {
                let mut added = 0usize;
                let mut all_tracks = Vec::with_capacity(tracks.len());
                for track in tracks {
                    if is_valid_video_id(&track.video_id) {
                        all_tracks.push(track.clone());
                        if self.enqueue_track_quiet(track).is_ok() {
                            added += 1;
                        }
                    }
                }
                if let Some(ref meta) = list {
                    if !all_tracks.is_empty() {
                        let _ = self.inner.library.upsert_downloaded_list(&DownloadedList {
                            id: meta.id.clone(),
                            kind: meta.kind.clone(),
                            title: meta.title.clone(),
                            subtitle: meta.subtitle.clone(),
                            thumbnail: meta.thumbnail.clone(),
                            meta: meta.meta.clone(),
                            tracks: all_tracks.clone(),
                            added_at: now_millis(),
                        });
                    }
                }
                if added > 0 {
                    self.emit_snapshot();
                    self.inner.notify.notify_one();
                }

                let pending_spotify = spotify_tracks.len();
                if pending_spotify > 0 {
                    let svc = self.clone();
                    let list_meta = list;
                    tauri::async_runtime::spawn(async move {
                        let mut matched_tracks = all_tracks;
                        let mut unmatched = 0usize;
                        svc.inner
                            .matching_count
                            .fetch_add(pending_spotify, Ordering::Relaxed);
                        svc.emit_snapshot();
                        for sq in spotify_tracks {
                            match svc.match_spotify_track(&sq).await {
                                Ok(t) => {
                                    matched_tracks.push(t.clone());
                                    if svc.enqueue_track_quiet(t).is_ok() {
                                        svc.inner.notify.notify_one();
                                    }
                                }
                                Err(_) => {
                                    unmatched += 1;
                                }
                            }
                            svc.inner.matching_count.fetch_sub(1, Ordering::Relaxed);
                            svc.emit_snapshot();
                        }
                        if let Some(meta) = list_meta {
                            if !matched_tracks.is_empty() {
                                let _ = svc.inner.library.upsert_downloaded_list(&DownloadedList {
                                    id: meta.id,
                                    kind: meta.kind,
                                    title: meta.title,
                                    subtitle: meta.subtitle,
                                    thumbnail: meta.thumbnail,
                                    meta: format!("{} tracks", matched_tracks.len()),
                                    tracks: matched_tracks,
                                    added_at: now_millis(),
                                });
                            }
                        }
                        if unmatched > 0 {
                            svc.emit_toast(
                                &format!("Queued matched tracks ({unmatched} unmatched)"),
                                "warn",
                            );
                        } else {
                            svc.emit_toast("All tracks matched and queued", "ok");
                        }
                        svc.emit_snapshot();
                    });
                }
                Ok(json!({ "added": added, "matching": pending_spotify }))
            }
            Command::CancelOrRemove { video_id } => {
                self.remove_track(&video_id)?;
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::Retry { video_id } => {
                self.retry_track(&video_id)?;
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::RetryFailed => {
                let entries = self.inner.library.list_downloads().map_err(|e| e.to_string())?;
                let mut count = 0usize;
                for entry in entries {
                    if entry.state == DownloadState::Failed {
                        if let Ok(mut c) = self.inner.cancelled.lock() {
                            c.remove(&entry.video_id);
                        }
                        if self.inner.library.enqueue_download(&entry.track, false).is_ok() {
                            count += 1;
                        }
                    }
                }
                self.emit_snapshot();
                if count > 0 {
                    self.inner.notify.notify_one();
                }
                Ok(json!({ "retried": count }))
            }
            Command::ClearCompleted => {
                let entries = self.inner.library.list_downloads().map_err(|e| e.to_string())?;
                let mut removed = 0usize;
                for entry in entries {
                    if entry.state == DownloadState::Done {
                        let _ = self.inner.library.remove_download(&entry.video_id);
                        removed += 1;
                    }
                }
                self.emit_snapshot();
                Ok(json!({ "removed": removed }))
            }
            Command::RemoveList { id } => {
                self.remove_list(&id)?;
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::UpdateSettings {
                quality,
                save_opus_as_ogg,
                concurrency,
            } => {
                let mut settings = self
                    .inner
                    .library
                    .get_download_settings()
                    .map_err(|e| e.to_string())?;
                if let Some(q) = quality {
                    settings.quality = q;
                }
                if let Some(ogg) = save_opus_as_ogg {
                    settings.save_opus_as_ogg = ogg;
                }
                self.inner
                    .library
                    .set_download_settings(&settings)
                    .map_err(|e| e.to_string())?;
                if let Some(c) = concurrency {
                    let clamped = c.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY);
                    self.inner.max_concurrency.store(clamped, Ordering::Relaxed);
                    save_config(&self.inner.config_path, &SpotibaiConfig { concurrency: clamped });
                    self.inner.notify.notify_one();
                }
                self.emit_snapshot();
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::OpenFolder { video_id } => {
                let target = video_id
                    .as_deref()
                    .and_then(|id| self.resolve_audio_file(id).map(|(p, _)| p));
                self.open_folder(target.as_deref())
            }
            Command::CheckUpdate => {
                let app = self.inner.window.app_handle().clone();
                let res = self.inner.updater.check(&app).await?;
                serde_json::to_value(res).map_err(|e| e.to_string())
            }
            Command::InstallUpdate => {
                let app = self.inner.window.app_handle().clone();
                let outcome = self.inner.updater.install(&app, &self.inner.window).await?;
                Ok(json!({ "status": outcome }))
            }
            Command::OpenReleaseUrl { url } => {
                updater::open_release_url(url.trim())?;
                Ok(json!({ "opened": true }))
            }
        }
    }

    fn enqueue_track_quiet(&self, track: Track) -> Result<DownloadEntry, String> {
        if !is_valid_video_id(&track.video_id) {
            return Err("invalid track id".into());
        }
        if let Ok(mut c) = self.inner.cancelled.lock() {
            c.remove(&track.video_id);
        }
        self.inner
            .library
            .enqueue_download(&track, false)
            .map_err(|e| e.to_string())
    }

    fn enqueue_track(&self, track: Track) -> Result<DownloadEntry, String> {
        let entry = self.enqueue_track_quiet(track)?;
        self.emit_snapshot();
        self.inner.notify.notify_one();
        Ok(entry)
    }

    fn retry_track(&self, video_id: &str) -> Result<(), String> {
        let entry = self
            .inner
            .library
            .get_download(video_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "download not found".to_string())?;
        if let Ok(mut c) = self.inner.cancelled.lock() {
            c.remove(video_id);
        }
        self.inner
            .library
            .enqueue_download(&entry.track, false)
            .map_err(|e| e.to_string())?;
        self.emit_snapshot();
        self.inner.notify.notify_one();
        Ok(())
    }

    fn remove_track(&self, video_id: &str) -> Result<(), String> {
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
                if self.is_inside_downloads_dir(Path::new(&path)) {
                    let _ = fs::remove_file(path);
                }
            }
        }
        let part = self.inner.downloads_dir.join(format!("{video_id}.part"));
        let _ = fs::remove_file(part);
        self.emit_snapshot();
        Ok(())
    }

    fn remove_list(&self, id: &str) -> Result<(), String> {
        if let Some(list) = self
            .inner
            .library
            .remove_downloaded_list(id)
            .map_err(|e| e.to_string())?
        {
            let remaining = self
                .inner
                .library
                .list_downloaded_lists()
                .map_err(|e| e.to_string())?;
            let still_used: HashSet<String> = remaining
                .into_iter()
                .flat_map(|l| l.tracks.into_iter().map(|t| t.video_id))
                .collect();
            for track in list.tracks {
                if !still_used.contains(&track.video_id) {
                    let _ = self.remove_track(&track.video_id);
                }
            }
        }
        self.emit_snapshot();
        Ok(())
    }

    fn open_folder(&self, file_path: Option<&Path>) -> Result<Value, String> {
        #[cfg(target_os = "windows")]
        {
            if let Some(file) = file_path {
                std::process::Command::new("explorer")
                    .arg(format!("/select,{}", file.to_string_lossy()))
                    .spawn()
                    .map_err(|e| format!("failed to open Explorer: {e}"))?;
            } else {
                std::process::Command::new("explorer")
                    .arg(&self.inner.downloads_dir)
                    .spawn()
                    .map_err(|e| format!("failed to open Explorer: {e}"))?;
            }
            return Ok(json!({ "opened": true, "path": self.inner.downloads_dir.to_string_lossy() }));
        }
        #[cfg(target_os = "macos")]
        {
            let mut cmd = std::process::Command::new("open");
            if let Some(file) = file_path {
                cmd.arg("-R").arg(file);
            } else {
                cmd.arg(&self.inner.downloads_dir);
            }
            cmd.spawn().map_err(|e| format!("failed to open Finder: {e}"))?;
            return Ok(json!({ "opened": true, "path": self.inner.downloads_dir.to_string_lossy() }));
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        {
            let target = file_path.and_then(|p| p.parent()).unwrap_or(&self.inner.downloads_dir);
            std::process::Command::new("xdg-open")
                .arg(target)
                .spawn()
                .map_err(|e| format!("failed to open folder: {e}"))?;
            return Ok(json!({ "opened": true, "path": self.inner.downloads_dir.to_string_lossy() }));
        }
        #[cfg(target_os = "android")]
        {
            let _ = file_path;
            return Ok(json!({ "opened": false, "path": self.inner.downloads_dir.to_string_lossy() }));
        }
    }

    fn spawn_scheduler(&self) {
        let svc = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                let limit = svc
                    .inner
                    .max_concurrency
                    .load(Ordering::Relaxed)
                    .clamp(MIN_CONCURRENCY, MAX_CONCURRENCY);

                let mut started_any = false;
                loop {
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

        let part_path = self.inner.downloads_dir.join(format!("{video_id}.part"));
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
                    self.emit_snapshot();
                    return;
                }
                let ext = extension_for_download(
                    mime.as_deref(),
                    &magic[..magic_len],
                    settings.save_opus_as_ogg,
                );
                let safe_base = sanitize_filename(&video_id);
                let final_path = self.inner.downloads_dir.join(format!("{safe_base}.{ext}"));
                if let Err(e) = tokio::fs::rename(&part_path, &final_path).await {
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
                let _ = self.inner.library.mark_download_done(
                    &video_id,
                    &final_path.to_string_lossy(),
                    None,
                    bytes,
                    mime.as_deref(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_spotify_and_youtube_links() {
        let (kind, id) = parse_spotify_link("https://open.spotify.com/intl-en/playlist/37i9dQZF1DXcBWIGoYBM5M?si=abc").unwrap();
        assert_eq!(kind, "playlist");
        assert_eq!(id, "37i9dQZF1DXcBWIGoYBM5M");
        assert_eq!(
            parse_spotify_link("spotify:track:4uLU6hMCjMI75M1A2tKUQC"),
            Some(("track".into(), "4uLU6hMCjMI75M1A2tKUQC".into()))
        );
        assert!(parse_spotify_link("https://evil.com/track/123").is_none());

        assert!(matches!(
            parse_youtube_link("https://music.youtube.com/watch?v=dQw4w9WgXcQ"),
            Some(YoutubeTarget::Video(id)) if id == "dQw4w9WgXcQ"
        ));
        assert!(matches!(
            parse_youtube_link("https://music.youtube.com/playlist?list=PL123456"),
            Some(YoutubeTarget::Playlist(id)) if id == "PL123456"
        ));
    }

    #[test]
    fn validates_audio_ids_and_ranges() {
        assert_eq!(
            parse_local_audio_id("https://open.spotify.com/__spotibai_audio/abc_123-XYZ?t=1"),
            Some("abc_123-XYZ".into())
        );
        assert!(parse_local_audio_id("https://open.spotify.com/__spotibai_audio/..").is_none());
        assert_eq!(parse_range_u64("bytes=10-19", 100), Some((10, 19)));
        assert_eq!(parse_range_u64("bytes=90-", 100), Some((90, 99)));
        assert_eq!(parse_range_u64("bytes=-10", 100), Some((90, 99)));
        assert_eq!(parse_range_u64("bytes=100-120", 100), None);
    }

    #[test]
    fn parses_spotify_embed_next_data() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"My List","subtitle":"Owner","coverArt":{"sources":[{"url":"https://i.scdn.co/image/abc"}]},"trackList":[{"title":"Song A","subtitle":"Artist A","duration":185000,"uri":"spotify:track:111"}]}}}}}}</script></html>"#;
        let preview = parse_spotify_next_data("playlist", "pl1", html).unwrap();
        assert_eq!(preview.title, "My List");
        assert_eq!(preview.tracks.len(), 1);
        assert_eq!(preview.tracks[0].title, "Song A");
        assert_eq!(preview.tracks[0].duration_sec, Some(185));
    }

    #[test]
    fn deserializes_enqueue_batch_camel_case_spotify_tracks() {
        let json = r#"{"id":"dl_1","action":"enqueue_batch","tracks":[],"spotifyTracks":[{"title":"Song A","artist":"Artist A","durationSec":185}]}"#;
        let env: BridgeEnvelope = serde_json::from_str(json).unwrap();
        match env.command {
            Command::EnqueueBatch { spotify_tracks, .. } => {
                assert_eq!(spotify_tracks.len(), 1);
                assert_eq!(spotify_tracks[0].title, "Song A");
                assert_eq!(spotify_tracks[0].duration_sec, Some(185));
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn deserializes_playlist_enqueue_batch_with_multiple_tracks() {
        let json = r#"{
            "id": "dl_batch",
            "action": "enqueue_batch",
            "list": {
                "id": "youtube:playlist:PL123456",
                "kind": "playlist",
                "title": "Test Mix",
                "subtitle": "Owner",
                "thumbnail": null,
                "meta": "3 tracks"
            },
            "tracks": [
                {"videoId": "vid_0000001", "title": "Track 1", "artists": [{"name": "Artist 1"}], "explicit": false},
                {"videoId": "vid_0000002", "title": "Track 2", "artists": [{"name": "Artist 2"}], "explicit": false}
            ],
            "spotifyTracks": [
                {"title": "Track 3", "artist": "Artist 3", "album": null, "durationSec": 210, "thumbnail": null},
                {"title": "Track 4", "artist": "Artist 4", "durationSec": 190}
            ]
        }"#;
        let env: BridgeEnvelope = serde_json::from_str(json).unwrap();
        match env.command {
            Command::EnqueueBatch {
                list,
                tracks,
                spotify_tracks,
            } => {
                let list = list.expect("expected list metadata");
                assert_eq!(list.id, "youtube:playlist:PL123456");
                assert_eq!(list.kind, "playlist");
                assert_eq!(tracks.len(), 2);
                assert_eq!(tracks[0].video_id, "vid_0000001");
                assert_eq!(tracks[1].video_id, "vid_0000002");
                assert_eq!(spotify_tracks.len(), 2);
                assert_eq!(spotify_tracks[0].title, "Track 3");
                assert_eq!(spotify_tracks[1].duration_sec, Some(190));
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn parses_spotify_embed_next_data_multiple_tracks() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":{"name":"Multi List","subtitle":"Owner","coverArt":{"sources":[{"url":"https://i.scdn.co/image/abc"}]},"trackList":[{"title":"Song 1","subtitle":"Artist 1","duration":180000,"uri":"spotify:track:111"},{"title":"Song 2","subtitle":"Artist 2","duration":200000,"uri":"spotify:track:222"},{"title":"Song 3","subtitle":"Artist 3","duration":220000,"uri":"spotify:track:333"}]}}}}}}</script></html>"#;
        let preview = parse_spotify_next_data("playlist", "pl_multi", html).unwrap();
        assert_eq!(preview.title, "Multi List");
        assert_eq!(preview.tracks.len(), 3);
        let titles: Vec<&str> = preview.tracks.iter().map(|t| t.title.as_str()).collect();
        assert_eq!(titles, vec!["Song 1", "Song 2", "Song 3"]);
        assert_eq!(preview.tracks[2].duration_sec, Some(220));
    }

    #[test]
    fn library_queues_multiple_tracks_and_persists_playlist() {
        let tmp_dir = std::env::temp_dir().join(format!("spotibai_dl_test_{}", now_millis()));
        fs::create_dir_all(&tmp_dir).unwrap();
        let db_path = tmp_dir.join("test_downloads.db");
        let store = LibraryStore::open(&db_path).unwrap();

        let tracks: Vec<Track> = (1..=4)
            .map(|i| Track {
                video_id: format!("vid_test_{i:02}"),
                title: format!("Song {i}"),
                artists: vec![],
                album: None,
                duration_sec: Some(180 + i as u32),
                thumbnail: None,
                explicit: false,
                index: None,
                plays: None,
                set_video_id: None,
                source: None,
            })
            .collect();

        for track in &tracks {
            store.enqueue_download(track, false).unwrap();
        }
        // Re-enqueueing an existing track should not duplicate it.
        store.enqueue_download(&tracks[0], false).unwrap();

        let entries = store.list_downloads().unwrap();
        assert_eq!(entries.len(), 4);
        assert!(entries.iter().all(|e| e.state == DownloadState::Queued));

        let list = DownloadedList {
            id: "youtube:playlist:PL_multi".into(),
            kind: "playlist".into(),
            title: "Multi Playlist".into(),
            subtitle: "Tester".into(),
            thumbnail: None,
            meta: "4 tracks".into(),
            tracks: tracks.clone(),
            added_at: now_millis(),
        };
        store.upsert_downloaded_list(&list).unwrap();

        let lists = store.list_downloaded_lists().unwrap();
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].tracks.len(), 4);

        let removed = store.remove_downloaded_list(&list.id).unwrap().unwrap();
        assert_eq!(removed.tracks.len(), 4);
        assert!(store.list_downloaded_lists().unwrap().is_empty());

        drop(store);
        let _ = fs::remove_dir_all(&tmp_dir);
    }
}

