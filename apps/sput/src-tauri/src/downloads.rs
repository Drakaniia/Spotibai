use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use spotibai_core::catalog::types::{AlbumRef, ArtistRef, ItemKind, MusicItem, Track};
use spotibai_core::downloads::{
    extension_for_download, sanitize_filename, sniff_audio_container, DownloadClient,
};
use spotibai_core::innertube::{parser, InnertubeClient};
use spotibai_core::library::{
    DownloadEntry, DownloadQuality, DownloadSettings, DownloadState, DownloadedList, LibraryStore,
    StorageStats,
};
use spotibai_core::recs::matching::best_match_with_duration;
use tauri::WebviewWindow;
use tokio::sync::Notify;

pub const LOCAL_AUDIO_PREFIX: &str = "https://open.spotify.com/__sput_audio/";
const DEFAULT_CONCURRENCY: usize = 2;
const MIN_CONCURRENCY: usize = 1;
const MAX_CONCURRENCY: usize = 6;
const MAX_RANGE_CHUNK_BYTES: u64 = 4 * 1024 * 1024;
const MAX_PLAYLIST_PAGES: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SputConfig {
    concurrency: usize,
}

impl Default for SputConfig {
    fn default() -> Self {
        Self {
            concurrency: DEFAULT_CONCURRENCY,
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
    pub concurrency: usize,
    pub downloads_dir: String,
    pub platform: &'static str,
    pub matching_count: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpotifyTrackQuery {
    title: String,
    artist: String,
    #[serde(default)]
    album: Option<String>,
    #[serde(default)]
    duration_sec: Option<u32>,
    #[serde(default)]
    thumbnail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct PreviewTrack {
    key: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_sec: Option<u32>,
    thumbnail: Option<String>,
    /// Present when resolved directly from YouTube Music.
    track: Option<Track>,
    /// Present when resolved from a public Spotify URL and awaiting match-on-enqueue.
    source: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolvedPreview {
    kind: String,
    id: String,
    title: String,
    subtitle: String,
    thumbnail: Option<String>,
    source: &'static str,
    tracks: Vec<PreviewTrack>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct SearchResponse {
    songs: Vec<MusicItem>,
    albums: Vec<MusicItem>,
    playlists: Vec<MusicItem>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BatchListMeta {
    id: String,
    kind: String,
    title: String,
    subtitle: String,
    #[serde(default)]
    thumbnail: Option<String>,
    #[serde(default)]
    meta: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum Command {
    Snapshot,
    Search {
        query: String,
    },
    ResolveUrl {
        url: String,
    },
    EnqueueTrack {
        track: Track,
    },
    EnqueueSpotifyTrack {
        #[serde(flatten)]
        query: SpotifyTrackQuery,
    },
    EnqueueBatch {
        #[serde(default)]
        list: Option<BatchListMeta>,
        #[serde(default)]
        tracks: Vec<Track>,
        #[serde(default)]
        spotify_tracks: Vec<SpotifyTrackQuery>,
    },
    CancelOrRemove {
        #[serde(rename = "videoId")]
        video_id: String,
    },
    Retry {
        #[serde(rename = "videoId")]
        video_id: String,
    },
    RetryFailed,
    ClearCompleted,
    RemoveList {
        id: String,
    },
    UpdateSettings {
        #[serde(default)]
        quality: Option<DownloadQuality>,
        #[serde(default, rename = "saveOpusAsOgg")]
        save_opus_as_ogg: Option<bool>,
        #[serde(default)]
        concurrency: Option<usize>,
    },
    OpenFolder {
        #[serde(default, rename = "videoId")]
        video_id: Option<String>,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BridgeEnvelope {
    id: String,
    #[serde(flatten)]
    command: Command,
}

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
}

impl DownloadService {
    pub fn init(app_data_dir: &Path, window: WebviewWindow) -> Result<Self, String> {
        fs::create_dir_all(app_data_dir).map_err(|e| format!("create app data dir: {e}"))?;
        let downloads_dir = app_data_dir.join("downloads");
        fs::create_dir_all(&downloads_dir).map_err(|e| format!("create downloads dir: {e}"))?;
        let db_path = app_data_dir.join("sput_downloads.db");
        let config_path = downloads_dir.join("sput_config.json");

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
            }),
        };

        service.spawn_scheduler();
        Ok(service)
    }

    pub fn handle_raw_message(&self, raw: &str) {
        let env: BridgeEnvelope = match serde_json::from_str(raw) {
            Ok(v) => v,
            Err(err) => {
                eprintln!("sput downloads invalid command: {err}");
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
                "window.__sputDownloadsEvent && window.__sputDownloadsEvent({encoded});"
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
                    save_config(&self.inner.config_path, &SputConfig { concurrency: clamped });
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

    async fn match_spotify_track(&self, query: &SpotifyTrackQuery) -> Result<Track, String> {
        let search_text = format!("{} {}", query.title.trim(), query.artist.trim());
        let candidates = self
            .inner
            .innertube
            .spotify_import_song_search(&search_text)
            .await
            .map_err(|e| e.to_string())?;
        let album = query.album.as_deref().unwrap_or("");
        let picked = best_match_with_duration(
            &query.title,
            &query.artist,
            album,
            query.duration_sec,
            candidates.clone(),
        )
        .or_else(|| candidates.into_iter().find(|item| item.kind == ItemKind::Song && is_valid_video_id(&item.id)));

        let item = picked.ok_or_else(|| format!("No match found for {} — {}", query.title, query.artist))?;
        Ok(Track {
            video_id: item.id,
            title: if query.title.trim().is_empty() { item.title } else { query.title.clone() },
            artists: if query.artist.trim().is_empty() {
                item.artists
            } else {
                vec![ArtistRef {
                    name: query.artist.clone(),
                    id: None,
                }]
            },
            album: query
                .album
                .clone()
                .filter(|s| !s.is_empty())
                .map(|name| AlbumRef { name, id: None })
                .or(item.album),
            duration_sec: query.duration_sec.or(item.duration_sec),
            explicit: item.explicit,
            thumbnail: query.thumbnail.clone().or(item.thumbnail),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        })
    }

    async fn resolve_input_url(&self, raw: &str) -> Result<ResolvedPreview, String> {
        if raw.is_empty() {
            return Err("Enter a Spotify or YouTube Music link".into());
        }

        if let Some((kind, id)) = parse_spotify_link(raw) {
            return self.resolve_spotify_embed(&kind, &id).await;
        }

        if let Some(target) = parse_youtube_link(raw) {
            return match target {
                YoutubeTarget::Playlist(id) => self.resolve_yt_playlist(&id).await,
                YoutubeTarget::Album(id) => self.resolve_yt_album(&id).await,
                YoutubeTarget::Video(id) => self.resolve_yt_video(&id).await,
            };
        }

        Err("Paste a valid Spotify (track/album/playlist) or YouTube Music link".into())
    }

    async fn resolve_spotify_embed(
        &self,
        kind: &str,
        id: &str,
    ) -> Result<ResolvedPreview, String> {
        let embed_url = format!("https://open.spotify.com/embed/{kind}/{id}");
        let html = self
            .inner
            .web_http
            .get(&embed_url)
            .send()
            .await
            .map_err(|e| format!("Failed to reach Spotify: {e}"))?
            .error_for_status()
            .map_err(|e| format!("Spotify returned {e}"))?
            .text()
            .await
            .map_err(|e| format!("Failed to read Spotify page: {e}"))?;

        if let Some(preview) = parse_spotify_next_data(kind, id, &html) {
            return Ok(preview);
        }

        // Fallback to oEmbed for single-track metadata if embed JSON structure changed.
        if kind == "track" {
            let oembed_url = format!(
                "https://open.spotify.com/oembed?url=https://open.spotify.com/track/{id}"
            );
            let resp: Value = self
                .inner
                .web_http
                .get(&oembed_url)
                .send()
                .await
                .map_err(|e| format!("Spotify oEmbed error: {e}"))?
                .json()
                .await
                .map_err(|e| format!("Invalid Spotify oEmbed response: {e}"))?;
            let title = resp.get("title").and_then(Value::as_str).unwrap_or("Track").to_string();
            let thumbnail = resp
                .get("thumbnail_url")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            return Ok(ResolvedPreview {
                kind: "track".into(),
                id: id.into(),
                title: title.clone(),
                subtitle: "Spotify Track".into(),
                thumbnail: thumbnail.clone(),
                source: "spotify",
                tracks: vec![PreviewTrack {
                    key: format!("sp:{id}"),
                    title,
                    artist: String::new(),
                    album: None,
                    duration_sec: None,
                    thumbnail,
                    track: None,
                    source: "spotify",
                }],
            });
        }

        Err("Could not read track metadata from this Spotify link".into())
    }

    async fn resolve_yt_album(&self, id: &str) -> Result<ResolvedPreview, String> {
        let resp = self
            .inner
            .innertube
            .browse(id, None)
            .await
            .map_err(|e| e.to_string())?;
        let album = parser::parse_album(id, &resp);
        let fallback_thumb = album.header.thumbnail.clone();
        let tracks = album
            .tracks
            .into_iter()
            .filter(|t| is_valid_video_id(&t.video_id))
            .map(|mut t| {
                if t.thumbnail.is_none() {
                    t.thumbnail = fallback_thumb.clone();
                }
                let artist = join_artists(&t);
                PreviewTrack {
                    key: t.video_id.clone(),
                    title: t.title.clone(),
                    artist,
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    duration_sec: t.duration_sec,
                    thumbnail: t.thumbnail.clone(),
                    track: Some(t),
                    source: "youtube",
                }
            })
            .collect();
        Ok(ResolvedPreview {
            kind: "album".into(),
            id: album.id,
            title: album.header.title,
            subtitle: album.header.subtitle,
            thumbnail: fallback_thumb,
            source: "youtube",
            tracks,
        })
    }

    async fn resolve_yt_playlist(&self, raw_id: &str) -> Result<ResolvedPreview, String> {
        let browse_id = if raw_id.starts_with("VL") {
            raw_id.to_string()
        } else {
            format!("VL{raw_id}")
        };
        let resp = self
            .inner
            .innertube
            .browse(&browse_id, None)
            .await
            .map_err(|e| e.to_string())?;
        let mut page = parser::parse_playlist(raw_id, &resp);
        let mut next = page.continuation.take();
        let mut pages = 0usize;
        while let Some(token) = next {
            if pages >= MAX_PLAYLIST_PAGES {
                break;
            }
            pages += 1;
            let Ok(more_resp) = self.inner.innertube.browse_continuation(&token).await else {
                break;
            };
            let (more_tracks, following) = parser::parse_playlist_tracks_page(&more_resp);
            page.tracks.extend(more_tracks);
            next = following;
        }
        let fallback_thumb = page.header.thumbnail.clone();
        let tracks = page
            .tracks
            .into_iter()
            .filter(|t| is_valid_video_id(&t.video_id))
            .map(|t| {
                let artist = join_artists(&t);
                PreviewTrack {
                    key: t.video_id.clone(),
                    title: t.title.clone(),
                    artist,
                    album: t.album.as_ref().map(|a| a.name.clone()),
                    duration_sec: t.duration_sec,
                    thumbnail: t.thumbnail.clone().or_else(|| fallback_thumb.clone()),
                    track: Some(t),
                    source: "youtube",
                }
            })
            .collect();
        Ok(ResolvedPreview {
            kind: "playlist".into(),
            id: page.id,
            title: page.header.title,
            subtitle: page.header.subtitle,
            thumbnail: fallback_thumb,
            source: "youtube",
            tracks,
        })
    }

    async fn resolve_yt_video(&self, video_id: &str) -> Result<ResolvedPreview, String> {
        let next_resp = self
            .inner
            .innertube
            .next(video_id)
            .await
            .map_err(|e| e.to_string())?;
        let queue = parser::parse_watch_queue(&next_resp);
        let track = queue
            .into_iter()
            .find(|t| t.video_id == video_id)
            .unwrap_or_else(|| Track {
                video_id: video_id.to_string(),
                title: video_id.to_string(),
                artists: vec![],
                album: None,
                duration_sec: None,
                explicit: false,
                thumbnail: Some(format!("https://i.ytimg.com/vi/{video_id}/hqdefault.jpg")),
                index: None,
                plays: None,
                set_video_id: None,
                source: None,
            });
        let artist = join_artists(&track);
        let title = track.title.clone();
        let thumb = track.thumbnail.clone();
        Ok(ResolvedPreview {
            kind: "track".into(),
            id: video_id.into(),
            title: title.clone(),
            subtitle: artist.clone(),
            thumbnail: thumb.clone(),
            source: "youtube",
            tracks: vec![PreviewTrack {
                key: video_id.into(),
                title,
                artist,
                album: track.album.as_ref().map(|a| a.name.clone()),
                duration_sec: track.duration_sec,
                thumbnail: thumb,
                track: Some(track),
                source: "youtube",
            }],
        })
    }
}

pub struct AudioSlice {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
    pub start: u64,
    pub end: u64,
    pub total: u64,
    pub is_partial: bool,
}

pub fn parse_local_audio_id(raw_url: &str) -> Option<String> {
    let rest = raw_url.strip_prefix(LOCAL_AUDIO_PREFIX)?;
    let id = rest.split(['?', '#', '/']).next()?.trim();
    is_valid_video_id(id).then(|| id.to_string())
}

pub fn is_valid_video_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn join_artists(track: &Track) -> String {
    track
        .artists
        .iter()
        .map(|a| a.name.as_str())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ")
}

fn mime_for_path(path: &Path, stored: Option<&str>) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("m4a") | Some("mp4") => "audio/mp4",
        Some("webm") => "audio/webm",
        Some("ogg") | Some("opus") => "audio/ogg",
        Some("mp3") => "audio/mpeg",
        Some("flac") => "audio/flac",
        Some("wav") => "audio/wav",
        _ => {
            let s = stored.unwrap_or("").to_ascii_lowercase();
            if s.contains("webm") {
                "audio/webm"
            } else if s.contains("ogg") || s.contains("opus") {
                "audio/ogg"
            } else if s.contains("mpeg") || s.contains("mp3") {
                "audio/mpeg"
            } else {
                "audio/mp4"
            }
        }
    }
}

fn parse_range_u64(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?.split(',').next()?.trim();
    let (start_s, end_s) = spec.split_once('-')?;
    let last = total - 1;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        return Some((total.saturating_sub(suffix), last));
    }
    let start: u64 = start_s.parse().ok()?;
    if start > last {
        return None;
    }
    let end = if end_s.is_empty() {
        last
    } else {
        end_s.parse::<u64>().ok()?.min(last)
    };
    (start <= end).then_some((start, end))
}

fn parse_spotify_link(raw: &str) -> Option<(String, String)> {
    if let Some(rest) = raw.strip_prefix("spotify:") {
        let mut parts = rest.split(':');
        let kind = parts.next()?.to_ascii_lowercase();
        let id = parts.next()?.trim();
        if matches!(kind.as_str(), "track" | "album" | "playlist") && is_valid_video_id(id) {
            return Some((kind, id.to_string()));
        }
        return None;
    }
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    if host != "open.spotify.com" {
        return None;
    }
    let segments: Vec<&str> = parsed
        .path_segments()?
        .filter(|s| !s.is_empty() && !s.starts_with("intl-"))
        .collect();
    if segments.len() >= 2 {
        let kind = segments[0].to_ascii_lowercase();
        let id = segments[1].trim();
        if matches!(kind.as_str(), "track" | "album" | "playlist") && is_valid_video_id(id) {
            return Some((kind, id.to_string()));
        }
    }
    None
}

enum YoutubeTarget {
    Playlist(String),
    Album(String),
    Video(String),
}

fn parse_youtube_link(raw: &str) -> Option<YoutubeTarget> {
    if raw.starts_with("MPREb_") && is_valid_video_id(raw) {
        return Some(YoutubeTarget::Album(raw.to_string()));
    }
    let parsed = url::Url::parse(raw).ok()?;
    let host = parsed.host_str()?.to_ascii_lowercase();
    let is_yt = matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com" | "youtu.be"
    );
    if !is_yt {
        return None;
    }
    if host == "youtu.be" {
        let id = parsed.path_segments()?.next()?.trim();
        return is_valid_video_id(id).then(|| YoutubeTarget::Video(id.to_string()));
    }
    if let Some(vid) = parsed
        .query_pairs()
        .find(|(k, _)| k == "v")
        .map(|(_, v)| v.into_owned())
    {
        if is_valid_video_id(&vid) {
            return Some(YoutubeTarget::Video(vid));
        }
    }
    if let Some(list) = parsed
        .query_pairs()
        .find(|(k, _)| k == "list")
        .map(|(_, v)| v.into_owned())
    {
        if list.starts_with("OLAK5uy_") || is_valid_video_id(&list) {
            return Some(YoutubeTarget::Playlist(list));
        }
    }
    let path = parsed.path();
    if let Some(rest) = path.strip_prefix("/browse/") {
        let id = rest.split('/').next().unwrap_or("");
        if id.starts_with("MPREb_") && is_valid_video_id(id) {
            return Some(YoutubeTarget::Album(id.to_string()));
        }
        if id.starts_with("VL") && is_valid_video_id(id) {
            return Some(YoutubeTarget::Playlist(id.to_string()));
        }
    }
    None
}

fn parse_spotify_next_data(kind: &str, id: &str, html: &str) -> Option<ResolvedPreview> {
    let re = Regex::new(r#"(?s)<script[^>]*id="__NEXT_DATA__"[^>]*>(.*?)</script>"#).ok()?;
    let json_text = re.captures(html)?.get(1)?.as_str();
    let root: Value = serde_json::from_str(json_text).ok()?;
    let entity = root
        .pointer("/props/pageProps/state/data/entity")
        .or_else(|| root.pointer("/props/pageProps/state/data/defaultAudioFileObject"))?;

    let title = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify")
        .to_string();

    let thumb = entity
        .pointer("/coverArt/sources/0/url")
        .or_else(|| entity.pointer("/visualIdentity/image/0/url"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);

    let subtitle = entity
        .get("subtitle")
        .and_then(Value::as_str)
        .map(ToOwned::to_owned)
        .or_else(|| {
            entity.get("artists").and_then(Value::as_array).map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
        })
        .unwrap_or_else(|| format!("Spotify {kind}"));

    if kind == "track" {
        let artist = entity
            .get("artists")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let duration_sec = entity
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| (ms / 1000) as u32);
        return Some(ResolvedPreview {
            kind: "track".into(),
            id: id.into(),
            title: title.clone(),
            subtitle: artist.clone(),
            thumbnail: thumb.clone(),
            source: "spotify",
            tracks: vec![PreviewTrack {
                key: format!("sp:{id}"),
                title,
                artist,
                album: None,
                duration_sec,
                thumbnail: thumb,
                track: None,
                source: "spotify",
            }],
        });
    }

    let list_items = entity.get("trackList").and_then(Value::as_array)?;
    let album_name = (kind == "album").then(|| title.clone());
    let mut tracks = Vec::with_capacity(list_items.len());
    for (idx, item) in list_items.iter().enumerate() {
        let t_title = item.get("title").and_then(Value::as_str).unwrap_or("").trim();
        if t_title.is_empty() {
            continue;
        }
        let artist = item
            .get("subtitle")
            .and_then(Value::as_str)
            .unwrap_or("")
            .replace('\u{00A0}', " ");
        let duration_sec = item
            .get("duration")
            .and_then(Value::as_u64)
            .map(|ms| (ms / 1000) as u32);
        let uri = item.get("uri").and_then(Value::as_str).unwrap_or("");
        let key = if !uri.is_empty() {
            uri.to_string()
        } else {
            format!("sp:{id}:{idx}")
        };
        tracks.push(PreviewTrack {
            key,
            title: t_title.to_string(),
            artist,
            album: album_name.clone(),
            duration_sec,
            thumbnail: thumb.clone(),
            track: None,
            source: "spotify",
        });
    }

    Some(ResolvedPreview {
        kind: kind.into(),
        id: id.into(),
        title,
        subtitle,
        thumbnail: thumb,
        source: "spotify",
        tracks,
    })
}

fn load_config(path: &Path) -> SputConfig {
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(path: &Path, cfg: &SputConfig) {
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = fs::write(path, json);
    }
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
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
            parse_local_audio_id("https://open.spotify.com/__sput_audio/abc_123-XYZ?t=1"),
            Some("abc_123-XYZ".into())
        );
        assert!(parse_local_audio_id("https://open.spotify.com/__sput_audio/..").is_none());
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
}
