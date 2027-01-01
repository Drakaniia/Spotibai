use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use spotibai_core::catalog::types::Track;
use spotibai_core::downloads::{extension_for_download, sniff_audio_container, DownloadClient};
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
mod tagger;
mod types;

pub use helpers::{parse_local_audio_id, AudioSlice};
use helpers::*;
use tagger::finalize_track_file;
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
    downloads_dir: Mutex<PathBuf>,
    default_downloads_dir: PathBuf,
    config_path: PathBuf,
    notify: Arc<Notify>,
    max_concurrency: AtomicUsize,
    paused: AtomicBool,
    matching_count: AtomicUsize,
    in_flight: Mutex<HashSet<String>>,
    cancelled: Mutex<HashSet<String>>,
    updater: UpdateService,
}

impl DownloadService {
    pub fn init(app_data_dir: &Path, window: WebviewWindow) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir).map_err(|e| format!("create app data dir: {e}"))?;
        let default_downloads_dir = app_data_dir.join("downloads");
        fs::create_dir_all(&default_downloads_dir)
            .map_err(|e| format!("create downloads dir: {e}"))?;
        let db_path = app_data_dir.join("spotibai_downloads.db");
        let config_path = app_data_dir.join("spotibai_config.json");
        let legacy_config_path = default_downloads_dir.join("spotibai_config.json");

        let library = Arc::new(LibraryStore::open(&db_path).map_err(|e| e.to_string())?);
        let _ = library.requeue_interrupted_downloads();

        let cfg = if config_path.is_file() {
            load_config(&config_path)
        } else {
            load_config(&legacy_config_path)
        };
        let active_downloads_dir = cfg
            .custom_downloads_dir
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .filter(|p| p.is_dir() || fs::create_dir_all(p).is_ok())
            .unwrap_or_else(|| default_downloads_dir.clone());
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
                downloads_dir: Mutex::new(active_downloads_dir),
                default_downloads_dir,
                config_path,
                notify: Arc::new(Notify::new()),
                max_concurrency: AtomicUsize::new(cfg.concurrency.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY)),
                paused: AtomicBool::new(cfg.paused),
                matching_count: AtomicUsize::new(0),
                in_flight: Mutex::new(HashSet::new()),
                cancelled: Mutex::new(HashSet::new()),
                updater: UpdateService::new(),
            }),
        };

        service.spawn_scheduler();
        service.spawn_backfill();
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

    fn current_downloads_dir(&self) -> PathBuf {
        self.inner
            .downloads_dir
            .lock()
            .map(|p| p.clone())
            .unwrap_or_else(|_| self.inner.default_downloads_dir.clone())
    }

    fn persist_config(&self) {
        let current = self.current_downloads_dir();
        let custom_downloads_dir = (current != self.inner.default_downloads_dir)
            .then(|| current.to_string_lossy().to_string());
        save_config(
            &self.inner.config_path,
            &SpotibaiConfig {
                concurrency: self.inner.max_concurrency.load(Ordering::Relaxed),
                paused: self.inner.paused.load(Ordering::Relaxed),
                custom_downloads_dir,
            },
        );
    }

    fn is_inside_downloads_dir(&self, candidate: &Path) -> bool {
        let Ok(target) = fs::canonicalize(candidate) else {
            return false;
        };
        let active = self.current_downloads_dir();
        if let Ok(base) = fs::canonicalize(&active) {
            if target.starts_with(&base) {
                return true;
            }
        }
        if active != self.inner.default_downloads_dir {
            if let Ok(default_base) = fs::canonicalize(&self.inner.default_downloads_dir) {
                if target.starts_with(&default_base) {
                    return true;
                }
            }
        }
        false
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
            paused: self.inner.paused.load(Ordering::Relaxed),
            downloads_dir: self.current_downloads_dir().to_string_lossy().to_string(),
            default_downloads_dir: self.inner.default_downloads_dir.to_string_lossy().to_string(),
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
                        let playlist_thumb = list_meta.as_ref().and_then(|m| m.thumbnail.clone());
                        let is_playlist = list_meta.as_ref().is_some_and(|m| m.kind == "playlist");
                        for mut sq in spotify_tracks {
                            if is_playlist
                                && sq.thumbnail.as_deref().is_some_and(|u| {
                                    is_playlist_mosaic_url(u)
                                        || playlist_thumb.as_deref() == Some(u)
                                })
                            {
                                sq.thumbnail = None;
                            }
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
            Command::RemoveMany { video_ids } => {
                let mut removed = 0usize;
                for video_id in video_ids {
                    if self.remove_track_quiet(&video_id).is_ok() {
                        removed += 1;
                    }
                }
                self.emit_snapshot();
                Ok(json!({ "removed": removed, "snapshot": self.snapshot()? }))
            }
            Command::CancelAll => {
                let entries = self.inner.library.list_downloads().map_err(|e| e.to_string())?;
                let mut cancelled = 0usize;
                for entry in entries {
                    if matches!(entry.state, DownloadState::Queued | DownloadState::Downloading)
                        && self.remove_track_quiet(&entry.video_id).is_ok()
                    {
                        cancelled += 1;
                    }
                }
                self.emit_snapshot();
                Ok(json!({ "cancelled": cancelled }))
            }
            Command::ClearFailed => {
                let entries = self.inner.library.list_downloads().map_err(|e| e.to_string())?;
                let mut removed = 0usize;
                for entry in entries {
                    if entry.state == DownloadState::Failed
                        && self.remove_track_quiet(&entry.video_id).is_ok()
                    {
                        removed += 1;
                    }
                }
                self.emit_snapshot();
                Ok(json!({ "removed": removed }))
            }
            Command::SetPaused { paused } => {
                self.inner.paused.store(paused, Ordering::Relaxed);
                if paused {
                    let entries = self.inner.library.list_downloads().map_err(|e| e.to_string())?;
                    let active_ids: Vec<String> = entries
                        .into_iter()
                        .filter(|e| e.state == DownloadState::Downloading)
                        .map(|e| e.video_id)
                        .collect();
                    if let Ok(mut c) = self.inner.cancelled.lock() {
                        for id in &active_ids {
                            c.insert(id.clone());
                        }
                    }
                    for id in active_ids {
                        let _ = self.inner.library.set_download_state(
                            &id,
                            DownloadState::Queued,
                            0,
                            None,
                            None,
                        );
                    }
                } else {
                    if let Ok(mut c) = self.inner.cancelled.lock() {
                        let inflight = self.inner.in_flight.lock().ok();
                        c.retain(|id| inflight.as_ref().is_some_and(|s| s.contains(id)));
                    }
                    self.inner.notify.notify_one();
                }
                self.persist_config();
                self.emit_snapshot();
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::Retry { video_id } => {
                self.retry_track(&video_id)?;
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::RetryMany { video_ids } => {
                let mut retried = 0usize;
                for video_id in video_ids {
                    if let Ok(Some(entry)) = self.inner.library.get_download(&video_id) {
                        if entry.state == DownloadState::Failed {
                            if let Ok(mut c) = self.inner.cancelled.lock() {
                                c.remove(&video_id);
                            }
                            if self.inner.library.enqueue_download(&entry.track, false).is_ok() {
                                retried += 1;
                            }
                        }
                    }
                }
                self.emit_snapshot();
                if retried > 0 {
                    self.inner.notify.notify_one();
                }
                Ok(json!({ "retried": retried, "snapshot": self.snapshot()? }))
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
            Command::ClearCache => {
                let removed = self
                    .inner
                    .library
                    .clear_audio_cache()
                    .map_err(|e| e.to_string())?;
                for entry in &removed {
                    let p = Path::new(&entry.file_path);
                    if self.is_inside_downloads_dir(p) {
                        let _ = fs::remove_file(p);
                    }
                }
                self.emit_snapshot();
                Ok(json!({ "cleared": removed.len(), "snapshot": self.snapshot()? }))
            }
            Command::SetDownloadsDir { path } => {
                #[cfg(target_os = "android")]
                {
                    let _ = path;
                    return Err("Custom downloads folder is only supported on desktop".into());
                }
                #[cfg(not(target_os = "android"))]
                {
                    let next_dir = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                        Some(raw) => {
                            let p = PathBuf::from(raw);
                            if !p.is_absolute() {
                                return Err("Please enter an absolute folder path".into());
                            }
                            fs::create_dir_all(&p)
                                .map_err(|e| format!("Could not create folder: {e}"))?;
                            p
                        }
                        None => self.inner.default_downloads_dir.clone(),
                    };
                    if let Ok(mut guard) = self.inner.downloads_dir.lock() {
                        *guard = next_dir;
                    }
                    self.persist_config();
                    self.emit_snapshot();
                    serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
                }
            }
            Command::RemoveList { id } => {
                self.remove_list(&id)?;
                serde_json::to_value(self.snapshot()?).map_err(|e| e.to_string())
            }
            Command::UpdateSettings {
                quality,
                save_opus_as_ogg,
                wifi_only,
                smart_downloads,
                smart_download_limit,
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
                if let Some(w) = wifi_only {
                    settings.wifi_only = w;
                }
                if let Some(s) = smart_downloads {
                    settings.smart_downloads = s;
                }
                if let Some(lim) = smart_download_limit {
                    settings.smart_download_limit = lim.clamp(10, 500);
                }
                self.inner
                    .library
                    .set_download_settings(&settings)
                    .map_err(|e| e.to_string())?;
                if let Some(c) = concurrency {
                    let clamped = c.clamp(MIN_CONCURRENCY, MAX_CONCURRENCY);
                    self.inner.max_concurrency.store(clamped, Ordering::Relaxed);
                    self.persist_config();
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

    fn remove_track_quiet(&self, video_id: &str) -> Result<(), String> {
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
        let part = self.current_downloads_dir().join(format!("{video_id}.part"));
        let _ = fs::remove_file(part);
        Ok(())
    }

    fn remove_track(&self, video_id: &str) -> Result<(), String> {
        self.remove_track_quiet(video_id)?;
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
        let dir = self.current_downloads_dir();
        #[cfg(target_os = "windows")]
        {
            if let Some(file) = file_path {
                std::process::Command::new("explorer")
                    .arg(format!("/select,{}", file.to_string_lossy()))
                    .spawn()
                    .map_err(|e| format!("failed to open Explorer: {e}"))?;
            } else {
                std::process::Command::new("explorer")
                    .arg(&dir)
                    .spawn()
                    .map_err(|e| format!("failed to open Explorer: {e}"))?;
            }
            return Ok(json!({ "opened": true, "path": dir.to_string_lossy() }));
        }
        #[cfg(target_os = "macos")]
        {
            let mut cmd = std::process::Command::new("open");
            if let Some(file) = file_path {
                cmd.arg("-R").arg(file);
            } else {
                cmd.arg(&dir);
            }
            cmd.spawn().map_err(|e| format!("failed to open Finder: {e}"))?;
            return Ok(json!({ "opened": true, "path": dir.to_string_lossy() }));
        }
        #[cfg(all(unix, not(target_os = "macos"), not(target_os = "android")))]
        {
            let target = file_path.and_then(|p| p.parent()).unwrap_or(&dir);
            std::process::Command::new("xdg-open")
                .arg(target)
                .spawn()
                .map_err(|e| format!("failed to open folder: {e}"))?;
            return Ok(json!({ "opened": true, "path": dir.to_string_lossy() }));
        }
        #[cfg(target_os = "android")]
        {
            let _ = file_path;
            return Ok(json!({ "opened": false, "path": dir.to_string_lossy() }));
        }
    }

    fn spawn_scheduler(&self) {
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

    fn spawn_backfill(&self) {
        let svc = self.clone();
        tauri::async_runtime::spawn(async move {
            // Let the UI finish initial paint before running background metadata/file migration.
            tokio::time::sleep(Duration::from_secs(2)).await;

            let mut updated_thumbs: HashMap<String, String> = HashMap::new();
            let mut fixed_any = false;

            // 1) Fix existing playlist tracks that inherited the playlist cover image.
            let bad_playlist_thumbs: HashSet<String> = svc
                .inner
                .library
                .list_downloaded_lists()
                .unwrap_or_default()
                .into_iter()
                .filter(|l| l.kind == "playlist")
                .filter_map(|l| l.thumbnail)
                .collect();

            if let Ok(lists) = svc.inner.library.list_downloaded_lists() {
                for mut list in lists {
                    if list.kind != "playlist" {
                        continue;
                    }
                    let list_thumb = list.thumbnail.clone();
                    let mut list_changed = false;
                    for track in &mut list.tracks {
                        let needs_thumb = match track.thumbnail.as_deref() {
                            None => true,
                            Some(u) => {
                                u.trim().is_empty()
                                    || is_playlist_mosaic_url(u)
                                    || list_thumb.as_deref() == Some(u)
                                    || bad_playlist_thumbs.contains(u)
                            }
                        };
                        if !needs_thumb {
                            continue;
                        }
                        let vid = track.video_id.clone();
                        let real = if let Some(cached) = updated_thumbs.get(&vid) {
                            Some(cached.clone())
                        } else {
                            let from_entry = svc
                                .inner
                                .library
                                .get_download(&vid)
                                .ok()
                                .flatten()
                                .and_then(|e| e.track.thumbnail)
                                .filter(|u| {
                                    !u.trim().is_empty()
                                        && !is_playlist_mosaic_url(u)
                                        && !bad_playlist_thumbs.contains(u)
                                });
                            let resolved = match from_entry {
                                Some(u) => Some(u),
                                None => svc.resolve_real_yt_thumbnail(&vid).await,
                            };
                            if let Some(ref u) = resolved {
                                updated_thumbs.insert(vid.clone(), u.clone());
                            }
                            resolved
                        };
                        if let Some(new_thumb) = real {
                            track.thumbnail = Some(new_thumb);
                            list_changed = true;
                            if let Ok(Some(entry)) = svc.inner.library.get_download(&vid) {
                                let mut updated_track = entry.track;
                                updated_track.thumbnail = track.thumbnail.clone();
                                let _ = svc.inner.library.enqueue_download(&updated_track, false);
                            }
                        }
                    }
                    if list_changed {
                        let _ = svc.inner.library.upsert_downloaded_list(&list);
                        fixed_any = true;
                    }
                }
            }

            if fixed_any {
                svc.emit_snapshot();
            }

            // 2) Convert/rename/tag existing Done files to `Artist - Title.m4a`.
            let downloads_dir = svc.current_downloads_dir();
            let entries = svc.inner.library.list_downloads().unwrap_or_default();
            let mut migrated = 0usize;
            for entry in entries {
                if entry.state != DownloadState::Done {
                    continue;
                }
                let Some(ref file_path_str) = entry.file_path else {
                    continue;
                };
                let current_path = PathBuf::from(file_path_str);
                if !current_path.is_file() || !svc.is_inside_downloads_dir(&current_path) {
                    continue;
                }
                let is_m4a = current_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("m4a"));
                let thumb_updated = updated_thumbs.contains_key(&entry.video_id);
                let artist = join_artists(&entry.track);
                let expected_name =
                    format_track_filename(&artist, &entry.track.title, "m4a", &entry.video_id);
                let is_raw_id_name = current_path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s == entry.video_id);
                let matches_expected = current_path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .is_some_and(|n| n.starts_with(expected_name.trim_end_matches(".m4a")));
                if is_m4a && !is_raw_id_name && matches_expected && !thumb_updated {
                    continue;
                }

                let mut track = entry.track.clone();
                if let Some(new_thumb) = updated_thumbs.get(&entry.video_id) {
                    track.thumbnail = Some(new_thumb.clone());
                } else if track
                    .thumbnail
                    .as_deref()
                    .is_some_and(|u| is_playlist_mosaic_url(u) || bad_playlist_thumbs.contains(u))
                {
                    if let Some(real) = svc.resolve_real_yt_thumbnail(&entry.video_id).await {
                        track.thumbnail = Some(real.clone());
                        updated_thumbs.insert(entry.video_id.clone(), real);
                        let _ = svc.inner.library.enqueue_download(&track, false);
                    }
                }

                let fallback_ext = current_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("webm")
                    .to_string();
                let fallback_mime = mime_for_path(&current_path, entry.mime_type.as_deref());
                if let Ok(finalized) = finalize_track_file(
                    &svc.inner.web_http,
                    &downloads_dir,
                    &current_path,
                    &fallback_ext,
                    fallback_mime,
                    &track,
                    Some(&current_path),
                )
                .await
                {
                    let _ = svc.inner.library.mark_download_done(
                        &entry.video_id,
                        &finalized.path.to_string_lossy(),
                        None,
                        finalized.bytes,
                        Some(finalized.mime),
                    );
                    migrated += 1;
                    if migrated % 3 == 0 {
                        svc.emit_snapshot();
                    }
                }
            }

            if migrated > 0 {
                svc.emit_snapshot();
                svc.emit_toast(
                    &format!("Updated {migrated} downloaded track{}", if migrated == 1 { "" } else { "s" }),
                    "ok",
                );
            }
        });
    }

    async fn resolve_real_yt_thumbnail(&self, video_id: &str) -> Option<String> {
        let next_resp = self.inner.innertube.next(video_id).await.ok()?;
        let queue = parser::parse_watch_queue(&next_resp);
        queue
            .into_iter()
            .find(|t| t.video_id == video_id)
            .and_then(|t| t.thumbnail)
            .filter(|u| !u.trim().is_empty())
            .or_else(|| Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")))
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
        assert_eq!(preview.tracks[0].thumbnail, None);
    }

    #[test]
    fn formats_track_filenames_and_parses_spotify_ids() {
        assert_eq!(
            format_track_filename("Soapdish", "Tensionado", "m4a", "abc123"),
            "Soapdish - Tensionado.m4a"
        );
        assert_eq!(
            format_track_filename("A/B:C", "Song?*", "m4a", "abc123"),
            "A_B_C - Song__.m4a"
        );
        assert_eq!(
            format_track_filename("", "Solo Song", "m4a", "abc123"),
            "Solo Song.m4a"
        );
        assert_eq!(
            parse_spotify_track_id("sp:4iV5W9uYEdYUVa79Axb7Rh"),
            Some("4iV5W9uYEdYUVa79Axb7Rh".into())
        );
        assert_eq!(
            parse_spotify_track_id("spotify:track:4iV5W9uYEdYUVa79Axb7Rh"),
            Some("4iV5W9uYEdYUVa79Axb7Rh".into())
        );
        assert_eq!(parse_spotify_track_id("invalid"), None);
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

