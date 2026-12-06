use std::collections::HashSet;

use super::{
    Connection, LibraryError, LibraryStore, LocalPlaylistSummary, OptionalExtension, Track,
    TransactionBehavior, now_millis, params, put_playlist_track, query_local_playlists,
};

fn source_key(id: &str) -> &str {
    id.strip_prefix("VL").unwrap_or(id)
}

fn save_source(conn: &Connection, id: &str, title: &str) -> Result<(), LibraryError> {
    conn.execute(
        "INSERT INTO spotify_imports (playlist_id, source_title) VALUES (?1, ?2)
         ON CONFLICT (playlist_id) DO UPDATE SET source_title = excluded.source_title",
        params![source_key(id), title],
    )?;
    Ok(())
}

fn replace_tracks(
    conn: &Connection,
    id: &str,
    tracks: &[Track],
    now: i64,
) -> Result<(), LibraryError> {
    conn.execute("DELETE FROM playlist_tracks WHERE playlist_id = ?1", [id])?;
    let mut seen = HashSet::new();
    for (position, track) in tracks.iter().enumerate() {
        if seen.insert(&track.video_id) {
            put_playlist_track(conn, id, position as i64, track, now)?;
        }
    }
    Ok(())
}

impl LibraryStore {
    pub fn imported_local_playlists(&self) -> Result<Vec<LocalPlaylistSummary>, LibraryError> {
        let conn = self.lock()?;
        query_local_playlists(&conn, true)
    }

    pub fn spotify_source(&self, id: &str) -> Result<Option<String>, LibraryError> {
        let conn = self.lock()?;
        Ok(conn
            .query_row(
                "SELECT source_title FROM spotify_imports WHERE playlist_id = ?1",
                [source_key(id)],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn save_spotify_source(&self, id: &str, title: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        save_source(&conn, id, title)
    }

    pub fn forget_spotify_source(&self, id: &str) -> Result<(), LibraryError> {
        let conn = self.lock()?;
        conn.execute(
            "DELETE FROM spotify_imports WHERE playlist_id = ?1",
            [source_key(id)],
        )?;
        Ok(())
    }

    pub fn import_spotify_playlist(
        &self,
        title: &str,
        description: Option<&str>,
        tracks: &[Track],
    ) -> Result<String, LibraryError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let now = now_millis();
        let id = format!("local_{now}");
        tx.execute(
            "INSERT INTO playlists (id, title, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![id, title, description, now],
        )?;
        replace_tracks(&tx, &id, tracks, now)?;
        save_source(&tx, &id, title)?;
        tx.commit()?;
        Ok(id)
    }

    pub fn refresh_spotify_playlist(
        &self,
        id: &str,
        source_title: &str,
        expected: &[&str],
        tracks: &[Track],
    ) -> Result<(), LibraryError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let exists = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM playlists JOIN spotify_imports ON playlist_id = id WHERE id = ?1)",
            [id],
            |r| r.get::<_, bool>(0),
        )?;
        if !exists {
            return Err(LibraryError::NotFound(id.into()));
        }
        let current = {
            let mut stmt = tx.prepare(
                "SELECT video_id FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
            )?;
            stmt.query_map([id], |r| r.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        if current != expected {
            return Err(LibraryError::InvalidInput(
                "The playlist changed. Preview the refresh again.".into(),
            ));
        }
        let now = now_millis();
        if !current
            .iter()
            .map(String::as_str)
            .eq(tracks.iter().map(|track| track.video_id.as_str()))
        {
            replace_tracks(&tx, id, tracks, now)?;
            tx.execute(
                "UPDATE playlists SET updated_at = ?2 WHERE id = ?1",
                params![id, now],
            )?;
        }
        save_source(&tx, id, source_title)?;
        tx.commit()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn track(id: &str) -> Track {
        serde_json::from_value(
            json!({"videoId": id, "title": id, "artists": [], "explicit": false}),
        )
        .unwrap()
    }

    #[test]
    fn local_refresh_keeps_the_destination_and_checks_the_preview() {
        let library = LibraryStore::open_in_memory().unwrap();
        let id = library
            .import_spotify_playlist("Mix", None, &[track("b"), track("a"), track("b")])
            .unwrap();
        assert_eq!(
            library.imported_local_playlists().unwrap()[0].track_count,
            2
        );
        assert!(
            library
                .refresh_spotify_playlist(&id, "Mix", &["a", "b"], &[])
                .is_err()
        );
        library
            .refresh_spotify_playlist(
                &id,
                "New export name",
                &["b", "a"],
                &[track("a"), track("c")],
            )
            .unwrap();
        let playlist = library.get_local_playlist(&id).unwrap().unwrap();
        assert_eq!(playlist.header.title, "Mix");
        assert_eq!(playlist.tracks, vec![track("a"), track("c")]);
        assert_eq!(
            library.spotify_source(&id).unwrap().as_deref(),
            Some("New export name")
        );
        library.delete_playlist(&id).unwrap();
        assert_eq!(library.spotify_source(&id).unwrap(), None);
    }
}
