use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use spotibai_core::catalog::types::{MusicItem, Track};
use spotibai_core::innertube::YOUTUBE_PLAYLIST_LIMIT;
use tauri::State;

use crate::AppState;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SpotifyImport {
    source_title: String,
    description: Option<String>,
    destination: Destination,
    target_id: Option<String>,
    expected: Vec<(String, Option<String>)>,
    tracks: Vec<Track>,
}

#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Destination {
    Device,
    Youtube,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportResult {
    id: String,
    warning: Option<String>,
}

#[tauri::command]
pub(crate) async fn search_spotify_import_songs(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<MusicItem>, String> {
    state
        .catalog
        .client()
        .spotify_import_song_search(&query)
        .await
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) async fn spotify_playlist_source(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<String>, String> {
    if !id.starts_with("local_") && !state.auth.is_signed_in().await {
        return Ok(None);
    }
    state
        .library
        .spotify_source(&id)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) async fn spotify_refresh_tracks(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<Track>, String> {
    if state
        .library
        .spotify_source(&id)
        .map_err(|err| err.to_string())?
        .is_none()
    {
        return Err("Choose a playlist previously imported from Spotify.".into());
    }
    if id.starts_with("local_") {
        return state
            .library
            .get_local_playlist(&id)
            .map_err(|err| err.to_string())?
            .map(|playlist| playlist.tracks)
            .ok_or_else(|| "This playlist no longer exists.".into());
    }
    state
        .catalog
        .client()
        .editable_playlist(&id)
        .await
        .map(|playlist| playlist.tracks)
        .map_err(|err| err.to_string())
}

#[tauri::command]
pub(crate) async fn apply_spotify_import(
    state: State<'_, AppState>,
    mut request: SpotifyImport,
) -> Result<ImportResult, String> {
    let _edit = state.playlist_edits.lock().await;
    let title = request.source_title.trim();
    if title.is_empty()
        || request
            .tracks
            .iter()
            .any(|track| track.video_id.is_empty() || track.source.is_some())
    {
        return Err("The import contains an invalid playlist or track.".into());
    }
    let mut seen = HashSet::new();
    request
        .tracks
        .retain(|track| seen.insert(track.video_id.clone()));
    if request.destination == Destination::Youtube && request.tracks.len() > YOUTUBE_PLAYLIST_LIMIT
    {
        return Err(format!(
            "YouTube Music playlists can hold up to {YOUTUBE_PLAYLIST_LIMIT} tracks."
        ));
    }
    if let Some(id) = request.target_id.as_deref() {
        if id.starts_with("local_") != (request.destination == Destination::Device)
            || state
                .library
                .spotify_source(id)
                .map_err(|err| err.to_string())?
                .is_none()
        {
            return Err("This playlist can no longer be refreshed from Spotify.".into());
        }
        return refresh(&state, id, title, &request).await;
    }

    let description = request
        .description
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    if request.destination == Destination::Device {
        let id = state
            .library
            .import_spotify_playlist(title, description, &request.tracks)
            .map_err(|err| err.to_string())?;
        state.auth.notify_library_changed().await;
        return Ok(ImportResult { id, warning: None });
    }

    let id = state
        .auth
        .create_youtube_playlist(title.into(), description.map(ToOwned::to_owned))
        .await?
        .id;
    let warning = match state.library.save_spotify_source(&id, title) {
        Ok(()) => state.catalog.client().mirror_spotify_tracks(&id, Vec::new(), &request.tracks).await.err().map(|err|
            format!("YouTube Music created the playlist, but the import is incomplete. Open the playlist and refresh from the same export. {err}")
        ),
        Err(err) => Some(format!("YouTube Music created the playlist, but Spotibai couldn’t save its import link. {err}")),
    };
    Ok(ImportResult { id, warning })
}

async fn refresh(
    state: &AppState,
    id: &str,
    title: &str,
    request: &SpotifyImport,
) -> Result<ImportResult, String> {
    if request.destination == Destination::Device {
        let expected: Vec<_> = request
            .expected
            .iter()
            .map(|(video_id, _)| video_id.as_str())
            .collect();
        state
            .library
            .refresh_spotify_playlist(id, title, &expected, &request.tracks)
            .map_err(|err| err.to_string())?;
        state.auth.notify_library_changed().await;
    } else {
        if !state.auth.is_signed_in().await {
            return Err("Sign in to YouTube Music to refresh this playlist.".into());
        }
        let youtube = state.catalog.client();
        let current = youtube
            .editable_playlist(id)
            .await
            .map_err(|err| err.to_string())?
            .tracks;
        let entries = current
            .iter()
            .map(|track| (&track.video_id, &track.set_video_id));
        if !entries.eq(request
            .expected
            .iter()
            .map(|(video_id, set_id)| (video_id, set_id)))
        {
            return Err("The YouTube Music playlist changed. Preview the refresh again.".into());
        }
        youtube.mirror_spotify_tracks(id, current, &request.tracks).await.map_err(|err|
            format!("YouTube Music couldn’t finish the refresh. Some changes may have been applied. Preview the playlist again to retry. {err}")
        )?;
        state
            .library
            .save_spotify_source(id, title)
            .map_err(|err| err.to_string())?;
    }
    Ok(ImportResult {
        id: id.to_owned(),
        warning: None,
    })
}
