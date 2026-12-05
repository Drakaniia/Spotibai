// Local SQLite library store (SPEC §5.4).
// Forward-only versioned migrations run inside a transaction on startup.

use std::path::Path;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::catalog::types::{AlbumRef, ArtistRef, HeaderInfo, PlaylistPage, Track};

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
)];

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
        let local_playlists = query_local_playlists(&conn)?;
        Ok(LibrarySnapshot {
            is_remote: false,
            liked_songs,
            saved_albums,
            saved_artists,
            saved_playlists,
            local_playlists,
        })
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
        conn.execute(
            "INSERT INTO saved_items (kind, id, title, subtitle, thumbnail_url, saved_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                item.kind,
                item.id,
                item.title,
                item.subtitle,
                item.thumbnail.as_deref(),
                now_millis(),
            ],
        )?;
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
        let artists_json = serde_json::to_string(&track.artists)?;
        let now = now_millis();
        conn.execute(
            "INSERT OR REPLACE INTO playlist_tracks
             (playlist_id, video_id, position, title, artists_json, album_id, album_name, duration_sec, explicit, thumbnail_url, added_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                playlist_id,
                track.video_id,
                next_pos,
                track.title,
                artists_json,
                track.album.as_ref().and_then(|a| a.id.as_deref()),
                track.album.as_ref().map(|a| a.name.as_str()),
                track.duration_sec.map(i64::from),
                i64::from(track.explicit),
                track.thumbnail.as_deref(),
                now,
            ],
        )?;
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
}

fn run_migrations(conn: &mut Connection, migrations: &[(i64, &str)]) -> Result<(), LibraryError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            applied_at INTEGER NOT NULL
        );",
    )?;
    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?;
    for &(version, sql) in migrations {
        if version <= current {
            continue;
        }
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
            params![version, now_secs()],
        )?;
        tx.commit()?;
    }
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

fn query_local_playlists(conn: &Connection) -> Result<Vec<LocalPlaylistSummary>, LibraryError> {
    let mut stmt = conn.prepare(
        "SELECT p.id, p.title, p.description, p.updated_at,
                (SELECT COUNT(*) FROM playlist_tracks pt WHERE pt.playlist_id = p.id) AS cnt,
                (SELECT pt.thumbnail_url FROM playlist_tracks pt WHERE pt.playlist_id = p.id ORDER BY pt.position ASC LIMIT 1) AS thumb
         FROM playlists p
         ORDER BY p.updated_at DESC",
    )?;
    let rows = stmt
        .query_map([], |r| {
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
    fn failed_migration_rolls_back_leaving_db_untouched() {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn, MIGRATIONS).unwrap();
        let bad = &[(
            2,
            "CREATE TABLE temp_ok (id INT); INVALID SQL SYNTAX HERE;",
        )];
        assert!(run_migrations(&mut conn, bad).is_err());
        let version: i64 = conn
            .query_row("SELECT MAX(version) FROM schema_migrations", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 1);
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
}
