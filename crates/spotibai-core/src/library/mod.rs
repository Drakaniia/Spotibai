// Local SQLite library store (SPEC §5.4).
// Forward-only versioned migrations run inside a transaction on startup.

use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::types::{AlbumRef, ArtistRef, HeaderInfo, PlaylistPage, Track};

mod downloads;
mod spotify_import;
pub use downloads::*;
use crate::podcasts::{EpisodeProgress, MAX_PROGRESS, PodcastEpisode, PodcastShow, is_finished};
use crate::radio::{MAX_RECENT_STATIONS, RADIO_PREFIX, RadioStation};
use crate::recognize::RecognizedTrack;
use crate::stats::{PlayRecord, RecordedListen};

#[derive(Debug, Error)]
pub enum LibraryError {
    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("library lock poisoned")]
    LockPoisoned,
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedItem {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub thumbnail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalPlaylistSummary {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub track_count: usize,
    pub thumbnail: Option<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySnapshot {
    #[serde(default)]
    pub is_remote: bool,
    pub liked_songs: Vec<Track>,
    pub saved_albums: Vec<SavedItem>,
    pub saved_artists: Vec<SavedItem>,
    pub saved_playlists: Vec<SavedItem>,
    pub local_playlists: Vec<LocalPlaylistSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Onboarding {
    pub pending: bool,
    pub artists: Vec<SavedItem>,
}

const ONBOARDING_MIGRATION: i64 = 2;
const MIGRATIONS: &[(i64, &str)] = &[(
    1,
    r#"
    CREATE TABLE liked_tracks (
        video_id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        artists_json TEXT NOT NULL,
        album_id TEXT,
        album_name TEXT,
        duration_sec INTEGER,
        explicit INTEGER NOT NULL DEFAULT 0,
        thumbnail_url TEXT,
        liked_at INTEGER NOT NULL
    );

    CREATE TABLE saved_items (
        kind TEXT NOT NULL,
        id TEXT NOT NULL,
        title TEXT NOT NULL,
        subtitle TEXT NOT NULL,
        thumbnail_url TEXT,
        saved_at INTEGER NOT NULL,
        PRIMARY KEY (kind, id)
    );

    CREATE TABLE playlists (
        id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        description TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );

    CREATE TABLE playlist_tracks (
        playlist_id TEXT NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
        video_id TEXT NOT NULL,
        position INTEGER NOT NULL,
        title TEXT NOT NULL,
        artists_json TEXT NOT NULL,
        album_id TEXT,
        album_name TEXT,
        duration_sec INTEGER,
        explicit INTEGER NOT NULL DEFAULT 0,
        thumbnail_url TEXT,
        added_at INTEGER NOT NULL,
        PRIMARY KEY (playlist_id, video_id)
    );
    CREATE INDEX idx_playlist_tracks_pos ON playlist_tracks(playlist_id, position);

    CREATE TABLE recent_searches (
        query TEXT PRIMARY KEY COLLATE NOCASE,
        searched_at INTEGER NOT NULL
    );

    CREATE TABLE play_history (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        video_id TEXT NOT NULL,
        title TEXT NOT NULL,
        artists_json TEXT NOT NULL,
        album_id TEXT,
        album_name TEXT,
        duration_sec INTEGER,
        explicit INTEGER NOT NULL DEFAULT 0,
        thumbnail_url TEXT,
        played_at INTEGER NOT NULL
    );
    CREATE INDEX idx_play_history_at ON play_history(played_at DESC);

    CREATE TABLE metadata_cache (
        cache_key TEXT PRIMARY KEY,
        payload_json TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );
    "#,
), (
    ONBOARDING_MIGRATION,
    "CREATE TABLE onboarding (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        pending INTEGER NOT NULL,
        artist_ids_json TEXT NOT NULL DEFAULT '[]'
    );",
), (
    3,
    r#"
    CREATE TABLE podcast_subscriptions (
        browse_id TEXT PRIMARY KEY,
        title TEXT NOT NULL,
        author TEXT NOT NULL DEFAULT '',
        thumbnail_url TEXT,
        description TEXT,
        subscribed_at INTEGER NOT NULL
    );

    CREATE TABLE podcast_progress (
        video_id TEXT PRIMARY KEY,
        episode_json TEXT NOT NULL,
        position_ms INTEGER NOT NULL,
        duration_ms INTEGER NOT NULL,
        finished INTEGER NOT NULL DEFAULT 0,
        updated_at INTEGER NOT NULL
    );
    CREATE INDEX idx_podcast_progress_updated ON podcast_progress(updated_at DESC);
    "#,
), (
    4,
    "CREATE TABLE spotify_imports (
        playlist_id TEXT PRIMARY KEY,
        source_title TEXT NOT NULL
    );
    CREATE TRIGGER delete_local_spotify_import AFTER DELETE ON playlists
        BEGIN DELETE FROM spotify_imports WHERE playlist_id = OLD.id; END;",
), (
    5,
    r#"
    CREATE TABLE radio_favorites (
        uuid TEXT PRIMARY KEY,
        station_json TEXT NOT NULL,
        saved_at INTEGER NOT NULL
    );

    CREATE TABLE radio_recents (
        uuid TEXT PRIMARY KEY,
        station_json TEXT NOT NULL,
        played_at INTEGER NOT NULL
    );
    CREATE INDEX idx_radio_recents_played ON radio_recents(played_at DESC);
    "#,
), (
    6,
    r#"
    CREATE TABLE downloads (
        video_id TEXT PRIMARY KEY,
        state TEXT NOT NULL,
        bytes_downloaded INTEGER NOT NULL DEFAULT 0,
        total_bytes INTEGER,
        file_path TEXT,
        exported_path TEXT,
        mime_type TEXT,
        error TEXT,
        smart_download INTEGER NOT NULL DEFAULT 0,
        added_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        track_json TEXT NOT NULL
    );
    CREATE INDEX idx_downloads_state_added ON downloads(state, added_at DESC);

    CREATE TABLE downloaded_lists (
        id TEXT PRIMARY KEY,
        kind TEXT NOT NULL,
        title TEXT NOT NULL,
        subtitle TEXT NOT NULL DEFAULT '',
        thumbnail TEXT,
        meta TEXT NOT NULL DEFAULT '',
        tracks_json TEXT NOT NULL,
        added_at INTEGER NOT NULL
    );
    CREATE INDEX idx_downloaded_lists_added ON downloaded_lists(added_at DESC);

    CREATE TABLE audio_cache (
        video_id TEXT PRIMARY KEY,
        file_path TEXT NOT NULL,
        bytes INTEGER NOT NULL DEFAULT 0,
        mime_type TEXT,
        last_accessed_at INTEGER NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX idx_audio_cache_lru ON audio_cache(last_accessed_at ASC);

    CREATE TABLE download_settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        settings_json TEXT NOT NULL
    );
    "#,
),
(
    7,
    r#"
    CREATE TABLE player_settings (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        volume REAL NOT NULL DEFAULT 1.0,
        muted INTEGER NOT NULL DEFAULT 0
    );
    "#,
),
(
    8,
    r#"
    ALTER TABLE play_history ADD COLUMN listened_ms INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE play_history ADD COLUMN completed INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE play_history ADD COLUMN context TEXT;

    CREATE TABLE recognized_tracks (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        artist TEXT NOT NULL,
        album TEXT,
        cover_url TEXT,
        shazam_url TEXT,
        video_id TEXT,
        found_at INTEGER NOT NULL
    );
    CREATE INDEX idx_recognized_tracks_found ON recognized_tracks(found_at DESC);
    "#,
), (
    9,
    r#"
    CREATE TABLE local_audio_tracks (
        video_id TEXT PRIMARY KEY,
        file_path TEXT NOT NULL UNIQUE,
        track_json TEXT NOT NULL,
        added_at INTEGER NOT NULL
    );
    CREATE INDEX idx_local_audio_tracks_added ON local_audio_tracks(added_at DESC);
    "#,
), (
    10,
    r#"
    CREATE TABLE spotify_track_matches (
        spotify_id TEXT PRIMARY KEY,
        track_json TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );
    "#,
),
(
    11,
    r#"
    CREATE TABLE playback_session (
        id INTEGER PRIMARY KEY CHECK (id = 1),
        session_json TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    );
    "#,
),
];

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn now_millis() -> i64 {
    static LAST: AtomicI64 = AtomicI64::new(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    let mut prev = LAST.load(Ordering::Relaxed);
    loop {
        let next = now.max(prev + 1);
        match LAST.compare_exchange_weak(prev, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next,
            Err(actual) => prev = actual,
        }
    }
}

pub struct LibraryStore {
    conn: Mutex<Connection>,
}

impl LibraryStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, LibraryError> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        let mut conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        run_migrations(&mut conn, MIGRATIONS)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    pub fn open_in_memory() -> Result<Self, LibraryError> {
        let mut conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        run_migrations(&mut conn, MIGRATIONS)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, LibraryError> {
        self.conn.lock().map_err(|_| LibraryError::LockPoisoned)
    }

    pub fn snapshot(&self) -> Result<LibrarySnapshot, LibraryError> {
        let conn = self.lock()?;
        let liked_songs = query_liked_tracks(&conn)?;
        let saved_albums = query_saved_items(&conn, "album")?;
        let saved_artists = query_saved_items(&conn, "artist")?;
        let saved_playlists = query_saved_items(&conn, "playlist")?;
        let local_playlists = query_local_playlists(&conn, false)?;
        Ok(LibrarySnapshot {
            is_remote: false,
            liked_songs,
            saved_albums,
            saved_artists,
            saved_playlists,
            local_playlists,
        })
    }

    pub fn onboarding(&self) -> Result<Onboarding, LibraryError> {
        let conn = self.lock()?;
        let (pending, ids_json): (bool, String) = conn.query_row(
            "SELECT pending, artist_ids_json FROM onboarding WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let ids: Vec<String> = serde_json::from_str(&ids_json)?;
        let mut artists = Vec::with_capacity(ids.len());
        if !ids.is_empty() {
            let mut saved = query_saved_items(&conn, "artist")?;
            for id in ids {
                if let Some(index) = saved.iter().position(|artist| artist.id == id) {
                    artists.push(saved.swap_remove(index));
                }
            }
        }
        Ok(Onboarding { pending, artists })
    }

    pub fn finish_onboarding(&self, artists: &[SavedItem]) -> Result<(), LibraryError> {
        if artists.len() > 6
            || artists.iter().any(|artist| {
                artist.kind != "artist"
                    || artist.id.trim().is_empty()
                    || artist.title.trim().is_empty()
            })
        {
            return Err(LibraryError::InvalidInput(
                "choose up to six valid artists".into(),
            ));
        }

        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let mut ids = Vec::with_capacity(artists.len());
        for artist in artists {
            if !ids.contains(&artist.id.as_str()) {
                insert_saved_item(&tx, artist)?;
                ids.push(artist.id.as_str());
            }
        }
        if ids.is_empty() {
            tx.execute("UPDATE onboarding SET pending = 0 WHERE id = 1", [])?;
        } else {
            tx.execute(
                "UPDATE onboarding SET pending = 0, artist_ids_json = ?1 WHERE id = 1",
                [serde_json::to_string(&ids)?],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn is_liked(&self, video_id: &str) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM liked_tracks WHERE video_id = ?1",
                params![video_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    pub fn toggle_like(&self, track: &Track) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let removed = conn.execute(
            "DELETE FROM liked_tracks WHERE video_id = ?1",
            params![track.video_id],
        )?;
        if removed > 0 {
            return Ok(false);
        }
        let artists_json = serde_json::to_string(&track.artists)?;
        conn.execute(
            "INSERT INTO liked_tracks
             (video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, liked_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                track.video_id,
                track.title,
                artists_json,
                track.album.as_ref().and_then(|a| a.id.as_deref()),
                track.album.as_ref().map(|a| a.name.as_str()),
                track.duration_sec.map(i64::from),
                i64::from(track.explicit),
                track.thumbnail.as_deref(),
                now_millis(),
            ],
        )?;
        Ok(true)
    }

    pub fn is_saved_item(&self, kind: &str, id: &str) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM saved_items WHERE kind = ?1 AND id = ?2",
                params![kind, id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    pub fn toggle_save_item(&self, item: &SavedItem) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let removed = conn.execute(
            "DELETE FROM saved_items WHERE kind = ?1 AND id = ?2",
            params![item.kind, item.id],
        )?;
        if removed > 0 {
            return Ok(false);
        }
        insert_saved_item(&conn, item)?;
        Ok(true)
    }

    pub fn create_playlist(
        &self,
        title: &str,
        description: Option<&str>,
    ) -> Result<LocalPlaylistSummary, LibraryError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(LibraryError::InvalidInput("playlist title cannot be empty".into()));
        }
        let now = now_millis();
        let id = format!("local_{now}");
        let desc = description.map(str::trim).filter(|s| !s.is_empty());
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO playlists (id, title, description, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, title, desc, now],
        )?;
        Ok(LocalPlaylistSummary {
            id,
            title: title.to_string(),
            description: desc.map(ToOwned::to_owned),
            track_count: 0,
            thumbnail: None,
            updated_at: now,
        })
    }

    pub fn rename_playlist(&self, id: &str, title: &str) -> Result<(), LibraryError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(LibraryError::InvalidInput("playlist title cannot be empty".into()));
        }
        let conn = self.lock()?;
        let updated = conn.execute(
            "UPDATE playlists SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![title, now_millis(), id],
        )?;
        if updated == 0 {
            return Err(LibraryError::NotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn delete_playlist(&self, id: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM playlists WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn add_track_to_playlist(
        &self,
        playlist_id: &str,
        track: &Track,
    ) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        let next_pos: i64 = conn.query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
            |row| row.get(0),
        )?;
        let now = now_millis();
        put_playlist_track(&conn, playlist_id, next_pos, track, now)?;
        conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now, playlist_id],
        )?;
        Ok(())
    }

    pub fn remove_track_from_playlist(
        &self,
        playlist_id: &str,
        video_id: &str,
    ) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            params![playlist_id, video_id],
        )?;
        conn.execute(
            "UPDATE playlists SET updated_at = ?1 WHERE id = ?2",
            params![now_millis(), playlist_id],
        )?;
        Ok(())
    }

    pub fn get_local_playlist(&self, id: &str) -> Result<Option<PlaylistPage>, LibraryError> {
        let conn = self.lock()?;
        let row: Option<(String, Option<String>)> = conn
            .query_row(
                "SELECT title, description FROM playlists WHERE id = ?1",
                params![id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((title, description)) = row else {
            return Ok(None);
        };
        let mut stmt = conn.prepare(
            "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
             FROM playlist_tracks
             WHERE playlist_id = ?1
             ORDER BY position ASC",
        )?;
        let tracks: Vec<Track> = stmt
            .query_map(params![id], row_to_track)?
            .collect::<Result<_, _>>()?;
        let thumbnail = tracks.first().and_then(|t| t.thumbnail.clone());
        let count = tracks.len();
        Ok(Some(PlaylistPage {
            id: id.to_string(),
            header: HeaderInfo {
                title,
                subtitle: "Local playlist".into(),
                meta: format!("{count} {}", if count == 1 { "song" } else { "songs" }),
                description,
                thumbnail,
                artists: Vec::new(),
                explicit: false,
                library: None,
            },
            tracks,
            continuation: None,
            is_local: true,
        }))
    }

    pub fn recent_searches(&self, limit: usize) -> Result<Vec<String>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT query FROM recent_searches ORDER BY searched_at DESC LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn add_recent_search(&self, query: &str) -> Result<Vec<String>, LibraryError> {
        let trimmed = query.trim();
        if !trimmed.is_empty() {
            let conn = self.lock()?;
            conn.execute(
                "INSERT INTO recent_searches (query, searched_at) VALUES (?1, ?2)
                 ON CONFLICT(query) DO UPDATE SET query = excluded.query, searched_at = excluded.searched_at",
                params![trimmed, now_millis()],
            )?;
            // Keep the latest 20 searches.
            conn.execute(
                "DELETE FROM recent_searches WHERE query NOT IN (
                    SELECT query FROM recent_searches ORDER BY searched_at DESC LIMIT 20
                )",
                [],
            )?;
        }
        self.recent_searches(20)
    }

    pub fn remove_recent_search(&self, query: &str) -> Result<Vec<String>, LibraryError> {
        {
            let conn = self.lock()?;
            conn.execute(
                "DELETE FROM recent_searches WHERE query = ?1",
                params![query.trim()],
            )?;
        }
        self.recent_searches(20)
    }

    pub fn clear_recent_searches(&self) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM recent_searches", [])?;
        Ok(())
    }

    pub fn record_play(&self, track: &Track) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        let artists_json = serde_json::to_string(&track.artists)?;
        conn.execute(
            "INSERT INTO play_history
             (video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, played_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                track.video_id,
                track.title,
                artists_json,
                track.album.as_ref().and_then(|a| a.id.as_deref()),
                track.album.as_ref().map(|a| a.name.as_str()),
                track.duration_sec.map(i64::from),
                i64::from(track.explicit),
                track.thumbnail.as_deref(),
                now_millis(),
            ],
        )?;
        Ok(())
    }

    pub fn recent_history(&self, limit: usize) -> Result<Vec<Track>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
             FROM play_history
             ORDER BY played_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], row_to_track)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn clear_play_history(&self) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM play_history", [])?;
        Ok(())
    }

    /// Inserts or updates a measured listen from `ListenRecorder` and returns its row id.
    pub fn record_listen(&self, listen: &RecordedListen) -> Result<i64, LibraryError> {
        let conn = self.lock()?;
        if let Some(id) = listen.record_id {
            conn.execute(
                "UPDATE play_history
                 SET listened_ms = MAX(listened_ms, ?1), completed = MAX(completed, ?2)
                 WHERE id = ?3",
                params![listen.listened_ms, i64::from(listen.completed), id],
            )?;
            return Ok(id);
        }
        let artists_json = serde_json::to_string(&listen.track.artists)?;
        conn.execute(
            "INSERT INTO play_history
             (video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, played_at, listened_ms, completed, context)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                listen.track.video_id,
                listen.track.title,
                artists_json,
                listen.track.album.as_ref().and_then(|a| a.id.as_deref()),
                listen.track.album.as_ref().map(|a| a.name.as_str()),
                listen.track.duration_sec.map(i64::from),
                i64::from(listen.track.explicit),
                listen.track.thumbnail.as_deref(),
                listen.played_at,
                listen.listened_ms,
                i64::from(listen.completed),
                listen.context.as_deref(),
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn list_play_records(&self) -> Result<Vec<PlayRecord>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, played_at, listened_ms, completed, context
             FROM play_history
             ORDER BY played_at ASC",
        )?;
        let rows = stmt
            .query_map([], |row| {
                let id: i64 = row.get(0)?;
                let video_id: String = row.get(1)?;
                let title: String = row.get(2)?;
                let artists_json: String = row.get(3)?;
                let album_id: Option<String> = row.get(4)?;
                let album_name: Option<String> = row.get(5)?;
                let duration_sec: Option<i64> = row.get(6)?;
                let explicit: i64 = row.get(7)?;
                let thumbnail_url: Option<String> = row.get(8)?;
                let played_at: i64 = row.get(9)?;
                let listened_ms: i64 = row.get(10)?;
                let completed: i64 = row.get(11)?;
                let context: Option<String> = row.get(12)?;
                let artists: Vec<ArtistRef> =
                    serde_json::from_str(&artists_json).unwrap_or_default();
                let album = album_name.map(|name| AlbumRef { name, id: album_id });
                Ok(PlayRecord {
                    id,
                    track: Track {
                        video_id,
                        title,
                        artists,
                        album,
                        duration_sec: duration_sec.and_then(|d| u32::try_from(d).ok()),
                        explicit: explicit != 0,
                        thumbnail: thumbnail_url,
                        index: None,
                        plays: None,
                        set_video_id: None,
                        source: None,
                    },
                    played_at,
                    listened_ms,
                    completed: completed != 0,
                    context,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn save_recognized(&self, item: &RecognizedTrack) -> Result<i64, LibraryError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM recognized_tracks WHERE LOWER(title) = LOWER(?1) AND LOWER(artist) = LOWER(?2)",
            params![item.title, item.artist],
        )?;
        conn.execute(
            "INSERT INTO recognized_tracks
             (title, artist, album, cover_url, shazam_url, video_id, found_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.title,
                item.artist,
                item.album.as_deref(),
                item.cover_url.as_deref(),
                item.shazam_url.as_deref(),
                item.video_id.as_deref(),
                item.found_at,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    }

    pub fn delete_recognized(&self, id: i64) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM recognized_tracks WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn list_recognized(&self, limit: usize) -> Result<Vec<RecognizedTrack>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, title, artist, album, cover_url, shazam_url, video_id, found_at
             FROM recognized_tracks
             ORDER BY found_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                Ok(RecognizedTrack {
                    id: Some(row.get(0)?),
                    title: row.get(1)?,
                    artist: row.get(2)?,
                    album: row.get(3)?,
                    cover_url: row.get(4)?,
                    shazam_url: row.get(5)?,
                    video_id: row.get(6)?,
                    found_at: row.get(7)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn clear_recognized(&self) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM recognized_tracks", [])?;
        Ok(())
    }

    pub fn cache_get(&self, key: &str, max_age_secs: i64) -> Result<Option<String>, LibraryError> {
        let conn = self.lock()?;
        let cutoff = now_secs() - max_age_secs;
        let payload: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM metadata_cache WHERE cache_key = ?1 AND updated_at >= ?2",
                params![key, cutoff],
                |r| r.get(0),
            )
            .optional()?;
        Ok(payload)
    }

    pub fn cache_set(&self, key: &str, payload: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO metadata_cache (cache_key, payload_json, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(cache_key) DO UPDATE SET payload_json = excluded.payload_json, updated_at = excluded.updated_at",
            params![key, payload, now_secs()],
        )?;
        Ok(())
    }

    pub fn clear_cache_prefix(&self, prefix: &str) -> Result<usize, LibraryError> {
        let conn = self.lock()?;
        let pattern = format!("{prefix}%");
        let deleted = conn.execute(
            "DELETE FROM metadata_cache WHERE cache_key LIKE ?1",
            params![pattern],
        )?;
        Ok(deleted)
    }

    // --- Podcasts ---

    pub fn list_podcast_shows(&self) -> Result<Vec<PodcastShow>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT browse_id, title, author, thumbnail_url, description
             FROM podcast_subscriptions
             ORDER BY subscribed_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(PodcastShow {
                    browse_id: r.get(0)?,
                    title: r.get(1)?,
                    author: r.get(2)?,
                    thumbnail_url: r.get(3)?,
                    description: r.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    pub fn is_podcast_subscribed(&self, browse_id: &str) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM podcast_subscriptions WHERE browse_id = ?1",
                params![browse_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    /// Toggles subscription for a podcast show. Returns `true` if now subscribed.
    pub fn toggle_podcast_show(&self, show: &PodcastShow) -> Result<bool, LibraryError> {
        if show.browse_id.trim().is_empty() {
            return Err(LibraryError::InvalidInput("empty podcast browse_id".into()));
        }
        let conn = self.lock()?;
        let deleted = conn.execute(
            "DELETE FROM podcast_subscriptions WHERE browse_id = ?1",
            params![show.browse_id],
        )?;
        if deleted > 0 {
            return Ok(false);
        }
        conn.execute(
            "INSERT INTO podcast_subscriptions (browse_id, title, author, thumbnail_url, description, subscribed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                show.browse_id,
                show.title,
                show.author,
                show.thumbnail_url,
                show.description,
                now_millis(),
            ],
        )?;
        Ok(true)
    }

    pub fn save_episode_progress(
        &self,
        episode: &PodcastEpisode,
        position_ms: i64,
        duration_ms: i64,
        finished_override: Option<bool>,
    ) -> Result<EpisodeProgress, LibraryError> {
        if episode.video_id.trim().is_empty() {
            return Err(LibraryError::InvalidInput("empty episode video_id".into()));
        }
        let pos = position_ms.max(0);
        let dur = duration_ms.max(0);
        let finished = finished_override.unwrap_or_else(|| is_finished(pos, dur));
        let updated_at = now_millis();
        let episode_json = serde_json::to_string(episode)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO podcast_progress (video_id, episode_json, position_ms, duration_ms, finished, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(video_id) DO UPDATE SET
               episode_json = excluded.episode_json,
               position_ms = excluded.position_ms,
               duration_ms = excluded.duration_ms,
               finished = excluded.finished,
               updated_at = excluded.updated_at",
            params![
                episode.video_id,
                episode_json,
                pos,
                dur,
                if finished { 1i64 } else { 0i64 },
                updated_at,
            ],
        )?;
        conn.execute(
            "DELETE FROM podcast_progress WHERE video_id NOT IN (
                SELECT video_id FROM podcast_progress ORDER BY updated_at DESC LIMIT ?1
             )",
            params![MAX_PROGRESS as i64],
        )?;
        Ok(EpisodeProgress::new(
            episode.clone(),
            pos,
            dur,
            updated_at,
            finished,
        ))
    }

    pub fn get_episode_progress(&self, video_id: &str) -> Result<Option<EpisodeProgress>, LibraryError> {
        let conn = self.lock()?;
        let row: Option<(String, i64, i64, i64, i64)> = conn
            .query_row(
                "SELECT episode_json, position_ms, duration_ms, finished, updated_at
                 FROM podcast_progress
                 WHERE video_id = ?1",
                params![video_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?;
        let Some((episode_json, pos, dur, fin, updated_at)) = row else {
            return Ok(None);
        };
        let episode: PodcastEpisode = serde_json::from_str(&episode_json)?;
        Ok(Some(EpisodeProgress::new(
            episode,
            pos,
            dur,
            updated_at,
            fin != 0,
        )))
    }

    pub fn list_episode_progress(&self) -> Result<Vec<EpisodeProgress>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT episode_json, position_ms, duration_ms, finished, updated_at
             FROM podcast_progress
             ORDER BY updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let episode_json: String = r.get(0)?;
                let pos: i64 = r.get(1)?;
                let dur: i64 = r.get(2)?;
                let fin: i64 = r.get(3)?;
                let updated_at: i64 = r.get(4)?;
                Ok((episode_json, pos, dur, fin, updated_at))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::with_capacity(rows.len());
        for (episode_json, pos, dur, fin, updated_at) in rows {
            if let Ok(episode) = serde_json::from_str::<PodcastEpisode>(&episode_json) {
                out.push(EpisodeProgress::new(episode, pos, dur, updated_at, fin != 0));
            }
        }
        Ok(out)
    }

    // --- Internet Radio ---

    pub fn list_radio_favorites(&self) -> Result<Vec<RadioStation>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT station_json FROM radio_favorites ORDER BY saved_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|raw| serde_json::from_str::<RadioStation>(&raw).ok())
            .collect())
    }

    pub fn is_radio_favorite(&self, uuid: &str) -> Result<bool, LibraryError> {
        let conn = self.lock()?;
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM radio_favorites WHERE uuid = ?1",
                params![uuid],
                |r| r.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    /// Toggles favorite status for a radio station. Returns `true` if now favorited.
    pub fn toggle_radio_favorite(&self, station: &RadioStation) -> Result<bool, LibraryError> {
        if station.uuid.trim().is_empty() {
            return Err(LibraryError::InvalidInput("empty radio station uuid".into()));
        }
        let conn = self.lock()?;
        let deleted = conn.execute(
            "DELETE FROM radio_favorites WHERE uuid = ?1",
            params![station.uuid],
        )?;
        if deleted > 0 {
            return Ok(false);
        }
        let json = serde_json::to_string(station)?;
        conn.execute(
            "INSERT INTO radio_favorites (uuid, station_json, saved_at) VALUES (?1, ?2, ?3)",
            params![station.uuid, json, now_millis()],
        )?;
        Ok(true)
    }

    pub fn save_radio_favorite(&self, station: &RadioStation) -> Result<(), LibraryError> {
        let json = serde_json::to_string(station)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO radio_favorites (uuid, station_json, saved_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(uuid) DO UPDATE SET station_json = excluded.station_json, saved_at = excluded.saved_at",
            params![station.uuid, json, now_millis()],
        )?;
        Ok(())
    }

    pub fn remove_radio_favorite(&self, uuid: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM radio_favorites WHERE uuid = ?1", params![uuid])?;
        Ok(())
    }

    pub fn record_radio_play(&self, station: &RadioStation) -> Result<(), LibraryError> {
        if station.uuid.trim().is_empty() {
            return Ok(());
        }
        let json = serde_json::to_string(station)?;
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO radio_recents (uuid, station_json, played_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(uuid) DO UPDATE SET station_json = excluded.station_json, played_at = excluded.played_at",
            params![station.uuid, json, now_millis()],
        )?;
        conn.execute(
            "DELETE FROM radio_recents WHERE uuid NOT IN (
                SELECT uuid FROM radio_recents ORDER BY played_at DESC LIMIT ?1
             )",
            params![MAX_RECENT_STATIONS as i64],
        )?;
        Ok(())
    }

    pub fn list_radio_recents(&self) -> Result<Vec<RadioStation>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT station_json FROM radio_recents ORDER BY played_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|raw| serde_json::from_str::<RadioStation>(&raw).ok())
            .collect())
    }

    pub fn find_radio_station(&self, id_or_uuid: &str) -> Result<Option<RadioStation>, LibraryError> {
        let uuid = id_or_uuid.strip_prefix(RADIO_PREFIX).unwrap_or(id_or_uuid);
        let conn = self.lock()?;
        for table in ["radio_favorites", "radio_recents"] {
            let sql = format!("SELECT station_json FROM {table} WHERE uuid = ?1");
            if let Some(raw) = conn
                .query_row(&sql, params![uuid], |r| r.get::<_, String>(0))
                .optional()?
            {
                if let Ok(station) = serde_json::from_str::<RadioStation>(&raw) {
                    return Ok(Some(station));
                }
            }
        }
        Ok(None)
    }

    pub fn get_playback_session(&self) -> Result<Option<String>, LibraryError> {
        let conn = self.lock()?;
        conn.query_row(
            "SELECT session_json FROM playback_session WHERE id = 1",
            [],
            |r| r.get::<_, String>(0),
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn set_playback_session(&self, session_json: Option<&str>) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        match session_json {
            Some(json) => {
                conn.execute(
                    "INSERT INTO playback_session (id, session_json, updated_at) VALUES (1, ?1, ?2)
                     ON CONFLICT(id) DO UPDATE SET session_json = excluded.session_json, updated_at = excluded.updated_at",
                    params![json, now_millis()],
                )?;
            }
            None => {
                conn.execute("DELETE FROM playback_session WHERE id = 1", [])?;
            }
        }
        Ok(())
    }

    pub fn get_volume(&self) -> Result<(f64, bool), LibraryError> {
        let conn = self.lock()?;
        let row: Option<(f64, i64)> = conn
            .query_row(
                "SELECT volume, muted FROM player_settings WHERE id = 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match row {
            Some((v, m)) => {
                let vol = if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 };
                Ok((vol, m != 0))
            }
            None => Ok((1.0, false)),
        }
    }

    pub fn set_volume(&self, volume: f64, muted: bool) -> Result<(), LibraryError> {
        let clamped = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO player_settings (id, volume, muted) VALUES (1, ?1, ?2)
             ON CONFLICT(id) DO UPDATE SET volume = excluded.volume, muted = excluded.muted",
            params![clamped, i64::from(muted)],
        )?;
        Ok(())
    }

    pub fn upsert_local_audio_tracks(&self, tracks: &[Track]) -> Result<Vec<Track>, LibraryError> {
        let now = now_millis();
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for track in tracks {
            let Some(crate::catalog::types::TrackSource::File { ref path }) = track.source else {
                continue;
            };
            let json = serde_json::to_string(track)?;
            tx.execute(
                "INSERT INTO local_audio_tracks (video_id, file_path, track_json, added_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(video_id) DO UPDATE SET
                   file_path = excluded.file_path,
                   track_json = excluded.track_json,
                   added_at = excluded.added_at",
                params![&track.video_id, path, &json, now],
            )?;
        }
        tx.commit()?;
        drop(conn);
        self.list_local_audio_tracks()
    }

    pub fn list_local_audio_tracks(&self) -> Result<Vec<Track>, LibraryError> {
        let conn = self.lock()?;
        let mut stmt =
            conn.prepare("SELECT track_json FROM local_audio_tracks ORDER BY added_at DESC")?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows
            .into_iter()
            .filter_map(|raw| serde_json::from_str::<Track>(&raw).ok())
            .collect())
    }

    pub fn remove_local_audio_track(&self, video_id: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM local_audio_tracks WHERE video_id = ?1",
            params![video_id],
        )?;
        Ok(())
    }
}

fn run_migrations(conn: &mut Connection, migrations: &[(i64, &str)]) -> Result<(), LibraryError> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;
    let current: i64 = tx.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    for &(version, sql) in migrations {
        if version <= current {
            continue;
        }
        tx.execute_batch(sql)?;
        if version == ONBOARDING_MIGRATION {
            tx.execute(
                "INSERT INTO onboarding (id, pending) VALUES (1, ?1)",
                [current == 0],
            )?;
        }
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![version, now_secs()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn insert_saved_item(conn: &Connection, item: &SavedItem) -> Result<(), LibraryError> {
    conn.execute(
        "INSERT INTO saved_items (kind, id, title, subtitle, thumbnail_url, saved_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (kind, id) DO NOTHING",
        params![
            item.kind,
            item.id,
            item.title,
            item.subtitle,
            item.thumbnail,
            now_millis(),
        ],
    )?;
    Ok(())
}

fn row_to_track(row: &rusqlite::Row<'_>) -> rusqlite::Result<Track> {
    let artists_json: String = row.get(2)?;
    let artists: Vec<ArtistRef> = serde_json::from_str(&artists_json).unwrap_or_default();
    let album_id: Option<String> = row.get(3)?;
    let album_name: Option<String> = row.get(4)?;
    let album = album_name.map(|name| AlbumRef { name, id: album_id });
    let duration_sec: Option<i64> = row.get(5)?;
    let explicit: i64 = row.get(6)?;
    Ok(Track {
        video_id: row.get(0)?,
        title: row.get(1)?,
        artists,
        album,
        duration_sec: duration_sec.and_then(|d| u32::try_from(d).ok()),
        explicit: explicit != 0,
        thumbnail: row.get(7)?,
        index: None,
        plays: None,
        set_video_id: None,
        source: None,
    })
}

fn query_liked_tracks(conn: &Connection) -> Result<Vec<Track>, LibraryError> {
    let mut stmt = conn.prepare(
        "SELECT video_id, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url
         FROM liked_tracks
         ORDER BY liked_at DESC",
    )?;
    let rows = stmt
        .query_map([], row_to_track)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn query_saved_items(conn: &Connection, kind: &str) -> Result<Vec<SavedItem>, LibraryError> {
    let mut stmt = conn.prepare(
        "SELECT kind, id, title, subtitle, thumbnail_url
         FROM saved_items
         WHERE kind = ?1
         ORDER BY saved_at DESC",
    )?;
    let rows = stmt
        .query_map(params![kind], |r| {
            Ok(SavedItem {
                kind: r.get(0)?,
                id: r.get(1)?,
                title: r.get(2)?,
                subtitle: r.get(3)?,
                thumbnail: r.get(4)?,
                playlist_id: None,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

fn put_playlist_track(conn: &Connection, id: &str, position: i64, track: &Track, added_at: i64) -> Result<(), LibraryError> {
    conn.execute(
        "INSERT OR REPLACE INTO playlist_tracks
         (playlist_id, video_id, position, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, added_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            id, track.video_id, position, track.title, serde_json::to_string(&track.artists)?,
            track.album.as_ref().and_then(|album| album.id.as_deref()),
            track.album.as_ref().map(|album| album.name.as_str()),
            track.duration_sec.map(i64::from), i64::from(track.explicit), track.thumbnail.as_deref(), added_at,
        ],
    )?;
    Ok(())
}

fn query_local_playlists(conn: &Connection, imported_only: bool) -> Result<Vec<LocalPlaylistSummary>, LibraryError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.title, p.description, p.updated_at,
                (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS cnt,
                (SELECT pt.thumbnail_url FROM playlist_tracks pt WHERE pt.playlist_id = p.id ORDER BY pt.position ASC LIMIT 1) AS thumb
         FROM playlists p
         WHERE NOT ?1 OR EXISTS (SELECT 1 FROM spotify_imports WHERE playlist_id = p.id)
         ORDER BY p.updated_at DESC",
    )?;
    let rows = stmt
        .query_map([imported_only], |r| {
            Ok(LocalPlaylistSummary {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                updated_at: r.get(3)?,
                track_count: r.get::<_, i64>(4)? as usize,
                thumbnail: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(rows)
}

impl LibraryStore {
    pub fn get_spotify_match(&self, spotify_id: &str) -> Result<Option<Track>, LibraryError> {
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT track_json FROM spotify_track_matches WHERE spotify_id = ?1",
                params![spotify_id],
                |r| r.get(0),
            )
            .optional()?;
        match raw {
            Some(json) => Ok(Some(serde_json::from_str(&json)?)),
            None => Ok(None),
        }
    }

    pub fn put_spotify_match(&self, spotify_id: &str, track: &Track) -> Result<(), LibraryError> {
        let json = serde_json::to_string(track)?;
        let conn = self.conn.lock().map_err(|_| LibraryError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO spotify_track_matches (spotify_id, track_json, updated_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(spotify_id) DO UPDATE SET track_json = excluded.track_json, updated_at = excluded.updated_at",
            params![spotify_id, json, now_secs()],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_track(id: &str, title: &str) -> Track {
        Track {
            video_id: id.into(),
            title: title.into(),
            artists: vec![ArtistRef {
                name: "Daft Punk".into(),
                id: Some("UC_dp".into()),
            }],
            album: Some(AlbumRef {
                name: "Discovery".into(),
                id: Some("MPREb_disc".into()),
            }),
            duration_sec: Some(320),
            explicit: false,
            thumbnail: Some("https://img.example/cover.jpg".into()),
            index: None,
            plays: None,
            set_video_id: None,
            source: None,
        }
    }

    #[test]
    fn likes_saved_items_playlists_and_searches() {
        let store = LibraryStore::open_in_memory().unwrap();
        let t1 = sample_track("v1", "One More Time");
        let t2 = sample_track("v2", "Aerodynamic");

        assert!(!store.is_liked("v1").unwrap());
        assert!(store.toggle_like(&t1).unwrap());
        assert!(store.is_liked("v1").unwrap());
        assert!(!store.toggle_like(&t1).unwrap());
        assert!(!store.is_liked("v1").unwrap());
        assert!(store.toggle_like(&t1).unwrap());

        let alb = SavedItem {
            kind: "album".into(),
            id: "MPREb_disc".into(),
            title: "Discovery".into(),
            subtitle: "Daft Punk • 2001".into(),
            thumbnail: None,
            playlist_id: None,
        };
        assert!(store.toggle_save_item(&alb).unwrap());
        assert!(store.is_saved_item("album", "MPREb_disc").unwrap());

        let pl = store.create_playlist("Night Drive", Some("Synth")).unwrap();
        store.add_track_to_playlist(&pl.id, &t1).unwrap();
        store.add_track_to_playlist(&pl.id, &t2).unwrap();
        store.rename_playlist(&pl.id, "Late Night").unwrap();
        let loaded = store.get_local_playlist(&pl.id).unwrap().unwrap();
        assert_eq!(loaded.header.title, "Late Night");
        assert_eq!(loaded.tracks.len(), 2);

        store.remove_track_from_playlist(&pl.id, "v1").unwrap();
        let loaded = store.get_local_playlist(&pl.id).unwrap().unwrap();
        assert_eq!(loaded.tracks.len(), 1);
        assert_eq!(loaded.tracks[0].video_id, "v2");

        let searches = store.add_recent_search("Daft Punk").unwrap();
        assert_eq!(searches, vec!["Daft Punk"]);
        let searches = store.add_recent_search("Justice").unwrap();
        assert_eq!(searches, vec!["Justice", "Daft Punk"]);
        let searches = store.remove_recent_search("Justice").unwrap();
        assert_eq!(searches, vec!["Daft Punk"]);

        let snap = store.snapshot().unwrap();
        assert_eq!(snap.liked_songs.len(), 1);
        assert_eq!(snap.saved_albums.len(), 1);
        assert_eq!(snap.local_playlists.len(), 1);

        store.record_play(&t1).unwrap();
        assert_eq!(store.recent_history(10).unwrap().len(), 1);
        store.clear_play_history().unwrap();
        assert!(store.recent_history(10).unwrap().is_empty());

        store.cache_set("lyrics:v1:default", "{\"ok\":true}").unwrap();
        store.cache_set("other:k", "1").unwrap();
        assert_eq!(store.clear_cache_prefix("lyrics:").unwrap(), 1);
        assert!(store.cache_get("lyrics:v1:default", 60).unwrap().is_none());
        assert_eq!(store.cache_get("other:k", 60).unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn onboarding_is_pending_for_fresh_libraries_only() {
        let fresh = LibraryStore::open_in_memory().unwrap();
        assert!(fresh.onboarding().unwrap().pending);

        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn, &MIGRATIONS[..1]).unwrap();
        run_migrations(&mut conn, MIGRATIONS).unwrap();
        let upgraded = LibraryStore { conn: Mutex::new(conn) };
        assert!(!upgraded.onboarding().unwrap().pending);
    }

    #[test]
    fn onboarding_saves_artists_once_and_keeps_them_when_replay_is_skipped() {
        let store = LibraryStore::open_in_memory().unwrap();
        let artist = SavedItem {
            kind: "artist".into(),
            id: "UC_dp".into(),
            title: "Daft Punk".into(),
            subtitle: "Artist".into(),
            thumbnail: None,
            playlist_id: None,
        };

        let invalid = SavedItem {
            kind: "album".into(),
            ..artist.clone()
        };
        assert!(store.finish_onboarding(&[artist.clone(), invalid]).is_err());
        assert!(store.onboarding().unwrap().pending);
        assert!(store.snapshot().unwrap().saved_artists.is_empty());

        store
            .finish_onboarding(&[artist.clone(), artist.clone()])
            .unwrap();
        store.finish_onboarding(&[]).unwrap();
        let onboarding = store.onboarding().unwrap();
        assert!(!onboarding.pending);
        assert_eq!(onboarding.artists, vec![artist.clone()]);
        assert_eq!(store.snapshot().unwrap().saved_artists, vec![artist.clone()]);

        assert!(!store.toggle_save_item(&artist).unwrap());
        assert!(store.onboarding().unwrap().artists.is_empty());
    }

    #[test]
    fn failed_migration_rolls_back_leaving_db_untouched() {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn, MIGRATIONS).unwrap();
        let newest = MIGRATIONS.last().unwrap().0;
        let bad = &[(
            newest + 1,
            "CREATE TABLE temp_ok (id INT); INVALID SQL SYNTAX HERE;",
        )];
        assert!(run_migrations(&mut conn, bad).is_err());
        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, newest);
        let temp_exists: Option<String> = conn
            .query_row(
                "SELECT name FROM sqlite_master WHERE type='table' AND name='temp_ok'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap();
        assert!(temp_exists.is_none());
    }

    #[test]
    fn podcast_subscriptions_and_progress_round_trip() {
        let store = LibraryStore::open_in_memory().unwrap();
        let show = PodcastShow {
            browse_id: "MPSP123".into(),
            title: "Syntax".into(),
            author: "Wes & Scott".into(),
            thumbnail_url: Some("https://img/show.jpg".into()),
            description: Some("Web dev".into()),
        };
        assert!(!store.is_podcast_subscribed("MPSP123").unwrap());
        assert!(store.toggle_podcast_show(&show).unwrap());
        assert!(store.is_podcast_subscribed("MPSP123").unwrap());
        assert_eq!(store.list_podcast_shows().unwrap(), vec![show.clone()]);
        assert!(!store.toggle_podcast_show(&show).unwrap());
        assert!(store.list_podcast_shows().unwrap().is_empty());

        let ep = PodcastEpisode {
            video_id: "ep_1".into(),
            title: "Episode 1".into(),
            show_title: "Syntax".into(),
            show_browse_id: Some("MPSP123".into()),
            thumbnail_url: None,
            description: None,
            published: Some("1d ago".into()),
            duration_text: Some("40 min".into()),
            played_percent: 0,
        };
        let saved = store
            .save_episode_progress(&ep, 120_000, 2_400_000, None)
            .unwrap();
        assert_eq!(saved.resume_at(), Some(120_000));
        assert!(saved.in_progress());
        let fetched = store.get_episode_progress("ep_1").unwrap().unwrap();
        assert_eq!(fetched.position_ms, 120_000);
        assert_eq!(store.list_episode_progress().unwrap().len(), 1);

        let finished = store
            .save_episode_progress(&ep, 2_390_000, 2_400_000, None)
            .unwrap();
        assert!(finished.finished);
        assert_eq!(finished.resume_at(), None);
    }

    #[test]
    fn radio_favorites_and_recents_round_trip() {
        let store = LibraryStore::open_in_memory().unwrap();
        let st = RadioStation {
            uuid: "st-1".into(),
            name: "SomaFM Groove Salad".into(),
            stream_url: "https://ice.somafm.com/groovesalad-128-mp3".into(),
            favicon: None,
            homepage: None,
            tags: vec!["ambient".into(), "chill".into()],
            country: Some("United States".into()),
            country_code: Some("US".into()),
            codec: Some("MP3".into()),
            bitrate: 128,
            hls: false,
        };
        assert!(!store.is_radio_favorite("st-1").unwrap());
        assert!(store.toggle_radio_favorite(&st).unwrap());
        assert!(store.is_radio_favorite("st-1").unwrap());
        assert_eq!(store.list_radio_favorites().unwrap(), vec![st.clone()]);
        assert_eq!(
            store.find_radio_station("radio:st-1").unwrap(),
            Some(st.clone())
        );

        store.record_radio_play(&st).unwrap();
        assert_eq!(store.list_radio_recents().unwrap(), vec![st.clone()]);

        assert!(!store.toggle_radio_favorite(&st).unwrap());
        assert!(store.list_radio_favorites().unwrap().is_empty());
    }

    #[test]
    fn playback_session_round_trip() {
        let store = LibraryStore::open_in_memory().unwrap();
        assert_eq!(store.get_playback_session().unwrap(), None);
        store.set_playback_session(Some("{\"positionMs\":1234}")).unwrap();
        assert_eq!(
            store.get_playback_session().unwrap().as_deref(),
            Some("{\"positionMs\":1234}")
        );
        store.set_playback_session(None).unwrap();
        assert_eq!(store.get_playback_session().unwrap(), None);
    }

    #[test]
    fn volume_round_trip_and_clamps() {
        let store = LibraryStore::open_in_memory().unwrap();
        assert_eq!(store.get_volume().unwrap(), (1.0, false));
        store.set_volume(0.35, true).unwrap();
        assert_eq!(store.get_volume().unwrap(), (0.35, true));
        store.set_volume(1.8, false).unwrap();
        assert_eq!(store.get_volume().unwrap(), (1.0, false));
        store.set_volume(-0.5, false).unwrap();
        assert_eq!(store.get_volume().unwrap(), (0.0, false));
    }

    #[test]
    fn spotify_match_cache_round_trip() {
        let store = LibraryStore::open_in_memory().unwrap();
        assert!(store.get_spotify_match("sp1").unwrap().is_none());
        let track = sample_track("yt1", "One More Time");
        store.put_spotify_match("sp1", &track).unwrap();
        assert_eq!(store.get_spotify_match("sp1").unwrap(), Some(track));
    }

    #[test]
    fn recognized_tracks_dedupe_and_delete() {
        let store = LibraryStore::open_in_memory().unwrap();
        let first = RecognizedTrack {
            id: None,
            title: "Instant Crush".into(),
            artist: "Daft Punk".into(),
            album: Some("RAM".into()),
            cover_url: None,
            shazam_url: None,
            video_id: Some("vid1".into()),
            found_at: 100,
        };
        let second = RecognizedTrack {
            id: None,
            title: "instant crush".into(),
            artist: "daft punk".into(),
            album: Some("Random Access Memories".into()),
            cover_url: None,
            shazam_url: None,
            video_id: Some("vid1".into()),
            found_at: 200,
        };
        let other = RecognizedTrack {
            id: None,
            title: "Veridis Quo".into(),
            artist: "Daft Punk".into(),
            album: None,
            cover_url: None,
            shazam_url: None,
            video_id: Some("vid2".into()),
            found_at: 150,
        };
        let _ = store.save_recognized(&first).unwrap();
        let other_id = store.save_recognized(&other).unwrap();
        let latest_id = store.save_recognized(&second).unwrap();

        let rows = store.list_recognized(10).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, Some(latest_id));
        assert_eq!(rows[0].found_at, 200);
        assert_eq!(rows[1].id, Some(other_id));

        store.delete_recognized(latest_id).unwrap();
        let after = store.list_recognized(10).unwrap();
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].id, Some(other_id));
    }
}
