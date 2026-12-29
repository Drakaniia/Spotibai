use rusqlite::{OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

use super::{LibraryError, LibraryStore, now_millis};
use crate::catalog::types::Track;
use crate::innertube::StreamQuality;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadState {
    Queued,
    Downloading,
    Done,
    Failed,
}

impl DownloadState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "downloading" => Self::Downloading,
            "done" => Self::Done,
            "failed" => Self::Failed,
            _ => Self::Queued,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum DownloadQuality {
    Low,
    Medium,
    #[default]
    High,
    Highest,
}

impl DownloadQuality {
    pub fn to_stream_quality(self, require_mp4: bool) -> StreamQuality {
        let max_kbps = match self {
            Self::Low => Some(96),
            Self::Medium => Some(160),
            Self::High => Some(256),
            Self::Highest => None,
        };
        StreamQuality {
            max_kbps,
            require_mp4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadSettings {
    #[serde(default)]
    pub quality: DownloadQuality,
    #[serde(default = "default_stream_quality_wifi")]
    pub stream_quality_wifi: DownloadQuality,
    #[serde(default = "default_stream_quality_cellular")]
    pub stream_quality_cellular: DownloadQuality,
    #[serde(default)]
    pub wifi_only: bool,
    #[serde(default)]
    pub smart_downloads: bool,
    #[serde(default = "default_smart_limit")]
    pub smart_download_limit: u32,
    #[serde(default = "default_smart_battery")]
    pub smart_download_min_battery: u8,
    #[serde(default)]
    pub smart_download_mixes: bool,
    #[serde(default)]
    pub stream_downloads_when_online: bool,
    #[serde(default)]
    pub export_compatible_downloads: bool,
    #[serde(default)]
    pub save_opus_as_ogg: bool,
    #[serde(default = "default_cache_limit_mb")]
    pub song_cache_limit_mb: u64,
}

fn default_stream_quality_wifi() -> DownloadQuality {
    DownloadQuality::Highest
}

fn default_stream_quality_cellular() -> DownloadQuality {
    DownloadQuality::Medium
}

fn default_smart_limit() -> u32 {
    50
}

fn default_smart_battery() -> u8 {
    20
}

fn default_cache_limit_mb() -> u64 {
    256
}

impl Default for DownloadSettings {
    fn default() -> Self {
        Self {
            quality: DownloadQuality::High,
            stream_quality_wifi: default_stream_quality_wifi(),
            stream_quality_cellular: default_stream_quality_cellular(),
            wifi_only: false,
            smart_downloads: false,
            smart_download_limit: default_smart_limit(),
            smart_download_min_battery: default_smart_battery(),
            smart_download_mixes: false,
            stream_downloads_when_online: false,
            export_compatible_downloads: false,
            save_opus_as_ogg: false,
            song_cache_limit_mb: default_cache_limit_mb(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEntry {
    pub video_id: String,
    pub state: DownloadState,
    pub bytes_downloaded: u64,
    pub total_bytes: Option<u64>,
    pub file_path: Option<String>,
    pub exported_path: Option<String>,
    pub mime_type: Option<String>,
    pub error: Option<String>,
    pub smart_download: bool,
    pub added_at: i64,
    pub updated_at: i64,
    pub track: Track,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedList {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
    pub meta: String,
    pub tracks: Vec<Track>,
    pub added_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioCacheEntry {
    pub video_id: String,
    pub file_path: String,
    pub bytes: u64,
    pub mime_type: Option<String>,
    pub last_accessed_at: i64,
    pub created_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub downloads_bytes: u64,
    pub downloads_count: usize,
    pub cache_bytes: u64,
    pub cache_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineBackupTrack {
    pub track: Track,
    /// One of `"download"`, `"smart"`, `"cache"`, `"local"`.
    pub origin: String,
    pub bytes: u64,
    pub added_at: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineBackup {
    pub tracks: Vec<OfflineBackupTrack>,
    pub total_bytes: u64,
    pub downloaded_count: usize,
    pub cached_count: usize,
    pub local_count: usize,
    pub artists: Vec<String>,
}

impl LibraryStore {
    pub fn get_download_settings(&self) -> Result<DownloadSettings, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT settings_json FROM download_settings WHERE id = 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(serde_json::from_str(&json).unwrap_or_default()),
            None => Ok(DownloadSettings::default()),
        }
    }

    pub fn set_download_settings(
        &self,
        settings: &DownloadSettings,
    ) -> Result<DownloadSettings, LibraryError> {
        let mut normalized = settings.clone();
        normalized.smart_download_limit = normalized.smart_download_limit.clamp(10, 500);
        normalized.smart_download_min_battery = normalized.smart_download_min_battery.clamp(5, 80);
        let json = serde_json::to_string(&normalized)?;
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO download_settings (id, settings_json) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET settings_json = excluded.settings_json",
            params![json],
        )?;
        Ok(normalized)
    }

    pub fn enqueue_download(&self, track: &Track, smart_download: bool) -> Result<DownloadEntry, LibraryError> {
        if track.video_id.trim().is_empty() {
            return Err(LibraryError::InvalidInput("videoId cannot be empty".into()));
        }
        let now = now_millis();
        let track_json = serde_json::to_string(track)?;
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let existing: Option<(String, i64, Option<String>, Option<String>, Option<String>, i64)> = conn
            .query_row(
                "SELECT state, bytes_downloaded, file_path, exported_path, mime_type, added_at
                 FROM downloads WHERE video_id = ?1",
                params![&track.video_id],
                |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                },
            )
            .optional()?;

        if let Some((state, bytes, file_path, exported_path, mime_type, added_at)) = existing {
            let parsed = DownloadState::parse(&state);
            if parsed == DownloadState::Done && file_path.is_some() {
                // Manual download promotes a smart download so trimming won't delete it.
                if !smart_download {
                    conn.execute(
                        "UPDATE downloads SET smart_download = 0, track_json = ?2, updated_at = ?3 WHERE video_id = ?1",
                        params![&track.video_id, &track_json, now],
                    )?;
                }
                return Ok(DownloadEntry {
                    video_id: track.video_id.clone(),
                    state: parsed,
                    bytes_downloaded: bytes.max(0) as u64,
                    total_bytes: Some(bytes.max(0) as u64),
                    file_path,
                    exported_path,
                    mime_type,
                    error: None,
                    smart_download: if !smart_download { false } else { true },
                    added_at,
                    updated_at: now,
                    track: track.clone(),
                });
            }
            conn.execute(
                "UPDATE downloads
                 SET state = 'queued', bytes_downloaded = 0, total_bytes = NULL, error = NULL,
                     smart_download = CASE WHEN ?2 = 0 THEN 0 ELSE smart_download END,
                     updated_at = ?3, track_json = ?4
                 WHERE video_id = ?1",
                params![&track.video_id, if smart_download { 1 } else { 0 }, now, &track_json],
            )?;
            return Ok(DownloadEntry {
                video_id: track.video_id.clone(),
                state: DownloadState::Queued,
                bytes_downloaded: 0,
                total_bytes: None,
                file_path,
                exported_path,
                mime_type,
                error: None,
                smart_download,
                added_at,
                updated_at: now,
                track: track.clone(),
            });
        }

        conn.execute(
            "INSERT INTO downloads
             (video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json)
             VALUES (?1, 'queued', 0, NULL, NULL, NULL, NULL, NULL, ?2, ?3, ?3, ?4)",
            params![&track.video_id, if smart_download { 1 } else { 0 }, now, &track_json],
        )?;
        Ok(DownloadEntry {
            video_id: track.video_id.clone(),
            state: DownloadState::Queued,
            bytes_downloaded: 0,
            total_bytes: None,
            file_path: None,
            exported_path: None,
            mime_type: None,
            error: None,
            smart_download,
            added_at: now,
            updated_at: now,
            track: track.clone(),
        })
    }

    pub fn set_download_state(
        &self,
        video_id: &str,
        state: DownloadState,
        bytes_downloaded: u64,
        total_bytes: Option<u64>,
        error: Option<&str>,
    ) -> Result<(), LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads
             SET state = ?2, bytes_downloaded = ?3, total_bytes = ?4, error = ?5, updated_at = ?6
             WHERE video_id = ?1",
            params![
                video_id,
                state.as_str(),
                bytes_downloaded as i64,
                total_bytes.map(|v| v as i64),
                error,
                now_millis()
            ],
        )?;
        Ok(())
    }

    pub fn mark_download_done(
        &self,
        video_id: &str,
        file_path: &str,
        exported_path: Option<&str>,
        bytes: u64,
        mime_type: Option<&str>,
    ) -> Result<(), LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "UPDATE downloads
             SET state = 'done', file_path = ?2, exported_path = ?3,
                 bytes_downloaded = ?4, total_bytes = ?4, mime_type = ?5, error = NULL, updated_at = ?6
             WHERE video_id = ?1",
            params![
                video_id,
                file_path,
                exported_path,
                bytes as i64,
                mime_type,
                now_millis()
            ],
        )?;
        Ok(())
    }

    pub fn requeue_interrupted_downloads(&self) -> Result<usize, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let count = conn.execute(
            "UPDATE downloads SET state = 'queued', updated_at = ?1 WHERE state = 'downloading'",
            params![now_millis()],
        )?;
        Ok(count)
    }

    pub fn next_queued_download(&self) -> Result<Option<DownloadEntry>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json
                 FROM downloads WHERE state = 'queued' ORDER BY smart_download ASC, added_at ASC LIMIT 1",
                [],
                row_to_download_entry,
            )
            .optional()?;
        Ok(row)
    }

    pub fn get_download(&self, video_id: &str) -> Result<Option<DownloadEntry>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json
                 FROM downloads WHERE video_id = ?1",
                params![video_id],
                row_to_download_entry,
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_downloads(&self) -> Result<Vec<DownloadEntry>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json
             FROM downloads ORDER BY added_at DESC",
        )?;
        let rows = stmt
            .query_map([], row_to_download_entry)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn remove_download(&self, video_id: &str) -> Result<Option<DownloadEntry>, LibraryError> {
        let mut conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing = tx
            .query_row(
                "SELECT video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json
                 FROM downloads WHERE video_id = ?1",
                params![video_id],
                row_to_download_entry,
            )
            .optional()?;
        tx.execute("DELETE FROM downloads WHERE video_id = ?1", params![video_id])?;
        tx.commit()?;
        Ok(existing)
    }

    pub fn upsert_downloaded_list(&self, list: &DownloadedList) -> Result<(), LibraryError> {
        let tracks_json = serde_json::to_string(&list.tracks)?;
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO downloaded_lists (id, kind, title, subtitle, thumbnail, meta, tracks_json, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
               kind = excluded.kind,
               title = excluded.title,
               subtitle = excluded.subtitle,
               thumbnail = excluded.thumbnail,
               meta = excluded.meta,
               tracks_json = excluded.tracks_json",
            params![
                &list.id,
                &list.kind,
                &list.title,
                &list.subtitle,
                &list.thumbnail,
                &list.meta,
                tracks_json,
                list.added_at
            ],
        )?;
        Ok(())
    }

    pub fn get_downloaded_list(&self, id: &str) -> Result<Option<DownloadedList>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT id, kind, title, subtitle, thumbnail, meta, tracks_json, added_at
                 FROM downloaded_lists WHERE id = ?1",
                params![id],
                row_to_downloaded_list,
            )
            .optional()?;
        Ok(row)
    }

    pub fn list_downloaded_lists(&self) -> Result<Vec<DownloadedList>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, kind, title, subtitle, thumbnail, meta, tracks_json, added_at
             FROM downloaded_lists ORDER BY added_at DESC",
        )?;
        let rows = stmt
            .query_map([], row_to_downloaded_list)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn remove_downloaded_list(&self, id: &str) -> Result<Option<DownloadedList>, LibraryError> {
        let mut conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let existing = tx
            .query_row(
                "SELECT id, kind, title, subtitle, thumbnail, meta, tracks_json, added_at
                 FROM downloaded_lists WHERE id = ?1",
                params![id],
                row_to_downloaded_list,
            )
            .optional()?;
        tx.execute("DELETE FROM downloaded_lists WHERE id = ?1", params![id])?;
        tx.commit()?;
        Ok(existing)
    }

    pub fn upsert_audio_cache(
        &self,
        video_id: &str,
        file_path: &str,
        bytes: u64,
        mime_type: Option<&str>,
    ) -> Result<(), LibraryError> {
        let now = now_millis();
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO audio_cache (video_id, file_path, bytes, mime_type, last_accessed_at, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)
             ON CONFLICT(video_id) DO UPDATE SET
               file_path = excluded.file_path,
               bytes = excluded.bytes,
               mime_type = excluded.mime_type,
               last_accessed_at = excluded.last_accessed_at",
            params![video_id, file_path, bytes as i64, mime_type, now],
        )?;
        Ok(())
    }

    pub fn get_audio_cache(&self, video_id: &str) -> Result<Option<AudioCacheEntry>, LibraryError> {
        let now = now_millis();
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let entry = conn
            .query_row(
                "SELECT video_id, file_path, bytes, mime_type, last_accessed_at, created_at
                 FROM audio_cache WHERE video_id = ?1",
                params![video_id],
                |r| {
                    Ok(AudioCacheEntry {
                        video_id: r.get(0)?,
                        file_path: r.get(1)?,
                        bytes: r.get::<_, i64>(2)?.max(0) as u64,
                        mime_type: r.get(3)?,
                        last_accessed_at: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                },
            )
            .optional()?;
        if entry.is_some() {
            conn.execute(
                "UPDATE audio_cache SET last_accessed_at = ?2 WHERE video_id = ?1",
                params![video_id, now],
            )?;
        }
        Ok(entry)
    }

    /// Evicts oldest cache rows until total bytes <= `limit_bytes`, returning deleted entries.
    pub fn evict_audio_cache_to_limit(
        &self,
        limit_bytes: u64,
    ) -> Result<Vec<AudioCacheEntry>, LibraryError> {
        let mut conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut entries = {
            let mut stmt = tx.prepare(
                "SELECT video_id, file_path, bytes, mime_type, last_accessed_at, created_at
                 FROM audio_cache ORDER BY last_accessed_at ASC",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(AudioCacheEntry {
                        video_id: r.get(0)?,
                        file_path: r.get(1)?,
                        bytes: r.get::<_, i64>(2)?.max(0) as u64,
                        mime_type: r.get(3)?,
                        last_accessed_at: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };

        let mut total: u64 = entries.iter().map(|e| e.bytes).sum();
        let mut evicted = Vec::new();
        for entry in entries.drain(..) {
            if total <= limit_bytes {
                break;
            }
            tx.execute(
                "DELETE FROM audio_cache WHERE video_id = ?1",
                params![&entry.video_id],
            )?;
            total = total.saturating_sub(entry.bytes);
            evicted.push(entry);
        }
        tx.commit()?;
        Ok(evicted)
    }

    pub fn clear_audio_cache(&self) -> Result<Vec<AudioCacheEntry>, LibraryError> {
        let mut conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let entries = {
            let mut stmt = tx.prepare(
                "SELECT video_id, file_path, bytes, mime_type, last_accessed_at, created_at
                 FROM audio_cache",
            )?;
            let rows = stmt
                .query_map([], |r| {
                    Ok(AudioCacheEntry {
                        video_id: r.get(0)?,
                        file_path: r.get(1)?,
                        bytes: r.get::<_, i64>(2)?.max(0) as u64,
                        mime_type: r.get(3)?,
                        last_accessed_at: r.get(4)?,
                        created_at: r.get(5)?,
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            rows
        };
        tx.execute("DELETE FROM audio_cache", [])?;
        tx.commit()?;
        Ok(entries)
    }

    pub fn storage_stats(&self) -> Result<StorageStats, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let (downloads_bytes, downloads_count): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(bytes_downloaded), 0), COUNT(*) FROM downloads WHERE state = 'done'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let (cache_bytes, cache_count): (i64, i64) = conn.query_row(
            "SELECT COALESCE(SUM(bytes), 0), COUNT(*) FROM audio_cache",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(StorageStats {
            downloads_bytes: downloads_bytes.max(0) as u64,
            downloads_count: downloads_count.max(0) as usize,
            cache_bytes: cache_bytes.max(0) as u64,
            cache_count: cache_count.max(0) as usize,
        })
    }

    /// Returns liked songs followed by recent play history, deduplicated, for Smart Downloads.
    pub fn smart_download_candidates(&self, limit: usize) -> Result<Vec<Track>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let mut seen = std::collections::HashSet::new();
        let mut out = Vec::new();

        for sql in [
            "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
             FROM liked_tracks ORDER BY liked_at DESC LIMIT ?1",
            "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
             FROM play_history ORDER BY played_at DESC LIMIT ?1",
        ] {
            let mut stmt = conn.prepare(sql)?;
            let rows = stmt.query_map(params![limit as i64 * 2], row_to_basic_track)?;
            for row in rows {
                let track = row?;
                if seen.insert(track.video_id.clone()) {
                    out.push(track);
                    if out.len() >= limit {
                        return Ok(out);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Builds an automatic Offline Backup playlist from tracks already stored on disk
    /// (completed downloads, cached streams with known metadata, and imported local files).
    pub fn offline_backup(&self, verify_files: bool) -> Result<OfflineBackup, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let mut seen = std::collections::HashSet::new();
        let mut tracks = Vec::new();
        let mut total_bytes = 0u64;
        let mut downloaded_count = 0usize;
        let mut cached_count = 0usize;
        let mut local_count = 0usize;

        // 1. Completed downloads (manual + smart).
        {
            let mut stmt = conn.prepare(
                "SELECT video_id, state, bytes_downloaded, total_bytes, file_path, exported_path, mime_type, error, smart_download, added_at, updated_at, track_json
                 FROM downloads WHERE state = 'done' ORDER BY updated_at DESC",
            )?;
            let rows = stmt.query_map([], row_to_download_entry)?;
            for row in rows {
                let entry = row?;
                let ok_on_disk = !verify_files
                    || entry
                        .file_path
                        .as_deref()
                        .is_some_and(|p| std::path::Path::new(p).is_file());
                if !ok_on_disk || !seen.insert(entry.video_id.clone()) {
                    continue;
                }
                total_bytes = total_bytes.saturating_add(entry.bytes_downloaded);
                downloaded_count += 1;
                tracks.push(OfflineBackupTrack {
                    track: entry.track,
                    origin: if entry.smart_download {
                        "smart".into()
                    } else {
                        "download".into()
                    },
                    bytes: entry.bytes_downloaded,
                    added_at: entry.updated_at,
                });
            }
        }

        // 2. Cached streams matched against liked_tracks or play_history metadata.
        {
            let mut meta_by_id = std::collections::HashMap::<String, Track>::new();
            for sql in [
                "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
                 FROM liked_tracks",
                "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
                 FROM play_history ORDER BY played_at DESC",
            ] {
                let mut stmt = conn.prepare(sql)?;
                let rows = stmt.query_map([], row_to_basic_track)?;
                for row in rows {
                    let track = row?;
                    meta_by_id.entry(track.video_id.clone()).or_insert(track);
                }
            }

            let mut stmt = conn.prepare(
                "SELECT video_id, file_path, bytes, last_accessed_at
                 FROM audio_cache ORDER BY last_accessed_at DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?.max(0) as u64,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for row in rows {
                let (video_id, file_path, bytes, last_accessed_at) = row?;
                if verify_files && !std::path::Path::new(&file_path).is_file() {
                    continue;
                }
                let Some(track) = meta_by_id.get(&video_id) else {
                    continue;
                };
                if !seen.insert(video_id) {
                    continue;
                }
                total_bytes = total_bytes.saturating_add(bytes);
                cached_count += 1;
                tracks.push(OfflineBackupTrack {
                    track: track.clone(),
                    origin: "cache".into(),
                    bytes,
                    added_at: last_accessed_at,
                });
            }
        }

        // 3. Imported local audio files (FLAC, WAV, etc.).
        {
            let mut stmt = conn.prepare(
                "SELECT video_id, file_path, track_json, added_at
                 FROM local_audio_tracks ORDER BY added_at DESC",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, i64>(3)?,
                ))
            })?;
            for row in rows {
                let (video_id, file_path, track_json, added_at) = row?;
                if verify_files && !std::path::Path::new(&file_path).is_file() {
                    continue;
                }
                let Ok(track) = serde_json::from_str::<Track>(&track_json) else {
                    continue;
                };
                if !seen.insert(video_id) {
                    continue;
                }
                let bytes = std::fs::metadata(&file_path).map(|m| m.len()).unwrap_or(0);
                total_bytes = total_bytes.saturating_add(bytes);
                local_count += 1;
                tracks.push(OfflineBackupTrack {
                    track,
                    origin: "local".into(),
                    bytes,
                    added_at,
                });
            }
        }

        let mut artist_counts = std::collections::HashMap::<String, usize>::new();
        for item in &tracks {
            if let Some(name) = item
                .track
                .artists
                .first()
                .map(|a| a.name.trim())
                .filter(|s| !s.is_empty())
            {
                *artist_counts.entry(name.to_string()).or_default() += 1;
            }
        }
        let mut artists: Vec<(String, usize)> = artist_counts.into_iter().collect();
        artists.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

        Ok(OfflineBackup {
            tracks,
            total_bytes,
            downloaded_count,
            cached_count,
            local_count,
            artists: artists.into_iter().take(16).map(|(n, _)| n).collect(),
        })
    }
}

fn row_to_basic_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let artists_json: String = row.get(2)?;
    let artists: Vec<crate::catalog::types::ArtistRef> =
        serde_json::from_str(&artists_json).unwrap_or_default();
    let album_id: Option<String> = row.get(3)?;
    let album_name: Option<String> = row.get(4)?;
    let duration_sec: Option<i64> = row.get(5)?;
    let explicit: i64 = row.get(6)?;
    Ok(Track {
        video_id: row.get(0)?,
        title: row.get(1)?,
        artists,
        album: album_name.map(|name| crate::catalog::types::AlbumRef { name, id: album_id }),
        duration_sec: duration_sec.and_then(|d| u32::try_from(d).ok()),
        explicit: explicit != 0,
        thumbnail: row.get(7)?,
        index: None,
        plays: None,
        set_video_id: None,
        source: None,
    })
}

fn row_to_download_entry(r: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadEntry> {
    let state_raw: String = r.get(1)?;
    let track_raw: String = r.get(11)?;
    let track: Track = serde_json::from_str(&track_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(11, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(DownloadEntry {
        video_id: r.get(0)?,
        state: DownloadState::parse(&state_raw),
        bytes_downloaded: r.get::<_, i64>(2)?.max(0) as u64,
        total_bytes: r.get::<_, Option<i64>>(3)?.map(|v| v.max(0) as u64),
        file_path: r.get(4)?,
        exported_path: r.get(5)?,
        mime_type: r.get(6)?,
        error: r.get(7)?,
        smart_download: r.get::<_, i64>(8)? != 0,
        added_at: r.get(9)?,
        updated_at: r.get(10)?,
        track,
    })
}

fn row_to_downloaded_list(r: &rusqlite::Row<'_>) -> rusqlite::Result<DownloadedList> {
    let tracks_raw: String = r.get(6)?;
    let tracks: Vec<Track> = serde_json::from_str(&tracks_raw).map_err(|e| {
        rusqlite::Error::FromSqlConversionFailure(6, rusqlite::types::Type::Text, Box::new(e))
    })?;
    Ok(DownloadedList {
        id: r.get(0)?,
        kind: r.get(1)?,
        title: r.get(2)?,
        subtitle: r.get(3)?,
        thumbnail: r.get(4)?,
        meta: r.get(5)?,
        tracks,
        added_at: r.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::types::ArtistRef;

    fn sample_track(id: &str) -> Track {
        Track {
            video_id: id.into(),
            title: format!("Track {id}"),
            artists: vec![ArtistRef {
                name: "Artist".into(),
                id: None,
            }],
            album: None,
            duration_sec: Some(180),
            explicit: false,
            thumbnail: None,
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn download_lifecycle_and_manual_promotion() {
        let store = LibraryStore::open_in_memory().unwrap();
        let t = sample_track("vid1");
        let entry = store.enqueue_download(&t, true).unwrap();
        assert_eq!(entry.state, DownloadState::Queued);
        assert!(entry.smart_download);

        store
            .mark_download_done("vid1", "/tmp/vid1.m4a", None, 1024, Some("audio/mp4"))
            .unwrap();
        // Manual download promotes smart download to manual.
        let promoted = store.enqueue_download(&t, false).unwrap();
        assert_eq!(promoted.state, DownloadState::Done);
        assert!(!promoted.smart_download);
        assert_eq!(store.storage_stats().unwrap().downloads_bytes, 1024);
    }

    #[test]
    fn audio_cache_lru_eviction() {
        let store = LibraryStore::open_in_memory().unwrap();
        store
            .upsert_audio_cache("a", "/tmp/a.m4a", 600, Some("audio/mp4"))
            .unwrap();
        store
            .upsert_audio_cache("b", "/tmp/b.m4a", 600, Some("audio/mp4"))
            .unwrap();
        // Touch 'a' so 'b' becomes oldest? Wait: 'b' was inserted after 'a' with higher now_millis.
        // Calling get_audio_cache("a") updates last_accessed_at of 'a' to newer than 'b'.
        assert!(store.get_audio_cache("a").unwrap().is_some());

        let evicted = store.evict_audio_cache_to_limit(700).unwrap();
        assert_eq!(evicted.len(), 1);
        assert_eq!(evicted[0].video_id, "b");
        assert!(store.get_audio_cache("a").unwrap().is_some());
    }

    #[test]
    fn downloaded_list_roundtrip() {
        let store = LibraryStore::open_in_memory().unwrap();
        let list = DownloadedList {
            id: "MPREb_123".into(),
            kind: "album".into(),
            title: "Test Album".into(),
            subtitle: "Artist".into(),
            thumbnail: None,
            meta: "2026".into(),
            tracks: vec![sample_track("t1"), sample_track("t2")],
            added_at: 100,
        };
        store.upsert_downloaded_list(&list).unwrap();
        let got = store.get_downloaded_list("MPREb_123").unwrap().unwrap();
        assert_eq!(got.tracks.len(), 2);
        assert_eq!(store.list_downloaded_lists().unwrap().len(), 1);
    }

    #[test]
    fn offline_backup_combines_downloads_and_cached_history() {
        let store = LibraryStore::open_in_memory().unwrap();
        let dl_track = sample_track("dl1");
        let cached_track = sample_track("cache1");

        store.enqueue_download(&dl_track, false).unwrap();
        store
            .mark_download_done("dl1", "/tmp/dl1.m4a", None, 2000, Some("audio/mp4"))
            .unwrap();
        store.toggle_like(&cached_track).unwrap();
        store
            .upsert_audio_cache("cache1", "/tmp/cache1.webm", 1500, Some("audio/webm"))
            .unwrap();

        let candidates = store.smart_download_candidates(10).unwrap();
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].video_id, "cache1");

        let backup = store.offline_backup(false).unwrap();
        assert_eq!(backup.downloaded_count, 1);
        assert_eq!(backup.cached_count, 1);
        assert_eq!(backup.total_bytes, 3500);
        assert_eq!(backup.tracks.len(), 2);
        assert_eq!(backup.artists, vec!["Artist".to_string()]);
    }
}
