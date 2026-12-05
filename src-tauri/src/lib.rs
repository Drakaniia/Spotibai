mod auth;
mod playback;
mod cast;

use std::sync::Arc;

use serde_json::Value;
use spotibai_core::catalog::CatalogService;
use spotibai_core::catalog::types::{
    AlbumPage, ArtistPage, BrowsePage, ExplorePage, HomePage, PlaylistPage, SearchResults,
    Suggestions, Track,
};
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::innertube::potoken::{self, IntegrityToken, PoTokenPair};
use spotibai_core::library::{LibrarySnapshot, LibraryStore, LocalPlaylistSummary, SavedItem};
use spotibai_core::lyrics::providers::{
    LyricsQuery, LyricsRepository, LyricsResult, resolve_source_order,
};
use tauri::{Manager, State};

use auth::{AuthController, AuthState};
use playback::{PlaybackController, PlayerHydration};

struct AppState {
    catalog: CatalogService,
    library: Arc<LibraryStore>,
    lyrics: LyricsRepository,
    auth: AuthController,
    playback: PlaybackController,
}

#[tauri::command]
async fn get_home(state: State<'_, AppState>) -> Result<HomePage, String> {
    state.catalog.home().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_home_continuation(
    state: State<'_, AppState>,
    token: String,
) -> Result<HomePage, String> {
    state
        .catalog
        .home_continuation(&token)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_explore(state: State<'_, AppState>) -> Result<ExplorePage, String> {
    state.catalog.explore().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_browse(
    state: State<'_, AppState>,
    browse_id: String,
    params: Option<String>,
    fallback_title: Option<String>,
) -> Result<BrowsePage, String> {
    state
        .catalog
        .browse(
            &browse_id,
            params.as_deref(),
            fallback_title.as_deref().unwrap_or("Browse"),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_catalog(
    state: State<'_, AppState>,
    query: String,
) -> Result<SearchResults, String> {
    state
        .catalog
        .search(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_suggestions(
    state: State<'_, AppState>,
    input: String,
) -> Result<Suggestions, String> {
    state
        .catalog
        .suggestions(&input)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_album(state: State<'_, AppState>, id: String) -> Result<AlbumPage, String> {
    state.catalog.album(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_artist(state: State<'_, AppState>, id: String) -> Result<ArtistPage, String> {
    state.catalog.artist(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_playlist(state: State<'_, AppState>, id: String) -> Result<PlaylistPage, String> {
    if id.starts_with("local_") {
        return state
            .library
            .get_local_playlist(&id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("playlist not found: {id}"));
    }
    state.catalog.playlist(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_song_radio(state: State<'_, AppState>, video_id: String) -> Result<Vec<Track>, String> {
    state.catalog.song_radio(&video_id).await.map_err(|e| e.to_string())
}

/// Where a song can be added: the account's editable playlists signed in, the local ones signed out.
#[tauri::command]
async fn get_playlist_options(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<Vec<spotibai_core::catalog::menu::PlaylistOption>, String> {
    if state.auth.is_signed_in().await {
        return state.catalog.playlist_options(&video_id).await.map_err(|e| e.to_string());
    }
    let snap = state.library.snapshot().map_err(|e| e.to_string())?;
    Ok(snap
        .local_playlists
        .into_iter()
        .map(|p| spotibai_core::catalog::menu::PlaylistOption { playlist_id: p.id, title: p.title })
        .collect())
}

#[tauri::command]
async fn get_library(state: State<'_, AppState>) -> Result<LibrarySnapshot, String> {
    state.auth.get_library(false).await
}

#[tauri::command]
async fn refresh_library(state: State<'_, AppState>) -> Result<LibrarySnapshot, String> {
    state.auth.get_library(true).await
}

#[tauri::command]
async fn toggle_like(state: State<'_, AppState>, track: Track) -> Result<bool, String> {
    state.auth.toggle_like(track).await
}

#[tauri::command]
async fn is_liked(state: State<'_, AppState>, video_id: String) -> Result<bool, String> {
    state.auth.is_liked(&video_id).await
}

#[tauri::command]
async fn toggle_save_item(state: State<'_, AppState>, item: SavedItem) -> Result<bool, String> {
    state.auth.toggle_save_item(item).await
}

#[tauri::command]
async fn is_saved_item(
    state: State<'_, AppState>,
    kind: String,
    id: String,
) -> Result<bool, String> {
    state.auth.is_saved_item(&kind, &id).await
}

#[tauri::command]
async fn create_playlist(
    state: State<'_, AppState>,
    title: String,
    description: Option<String>,
) -> Result<LocalPlaylistSummary, String> {
    state.auth.create_playlist(title, description).await
}

#[tauri::command]
async fn rename_playlist(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> Result<(), String> {
    state.auth.rename_playlist(id, title).await
}

#[tauri::command]
async fn delete_playlist(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.auth.delete_playlist(id).await
}

#[tauri::command]
async fn add_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<(), String> {
    state.auth.add_to_playlist(playlist_id, track).await
}

#[tauri::command]
async fn remove_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    video_id: String,
    set_video_id: Option<String>,
) -> Result<(), String> {
    state
        .auth
        .remove_from_playlist(playlist_id, video_id, set_video_id)
        .await
}

// --- Auth commands ---

#[tauri::command]
async fn auth_get_state(state: State<'_, AppState>) -> Result<AuthState, String> {
    Ok(state.auth.state().await)
}

#[tauri::command]
async fn auth_open_login(state: State<'_, AppState>) -> Result<AuthState, String> {
    state.auth.open_login().await
}

#[tauri::command]
async fn auth_check_login(state: State<'_, AppState>) -> Result<AuthState, String> {
    state.auth.check_login().await
}

#[tauri::command]
async fn auth_cancel_login(state: State<'_, AppState>) -> Result<AuthState, String> {
    Ok(state.auth.cancel_login().await)
}

#[tauri::command]
async fn auth_sign_out(state: State<'_, AppState>) -> Result<AuthState, String> {
    state.auth.sign_out().await
}

#[tauri::command]
fn get_recent_searches(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state
        .library
        .recent_searches(20)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn add_recent_search(state: State<'_, AppState>, query: String) -> Result<Vec<String>, String> {
    state
        .library
        .add_recent_search(&query)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn remove_recent_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<String>, String> {
    state
        .library
        .remove_recent_search(&query)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_recent_searches(state: State<'_, AppState>) -> Result<(), String> {
    state
        .library
        .clear_recent_searches()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn record_play(state: State<'_, AppState>, track: Track) -> Result<(), String> {
    state
        .library
        .record_play(&track)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn get_recent_history(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state
        .library
        .recent_history(50)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_play_history(state: State<'_, AppState>) -> Result<(), String> {
    state
        .library
        .clear_play_history()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn clear_lyrics_cache(state: State<'_, AppState>) -> Result<usize, String> {
    state
        .library
        .clear_cache_prefix("lyrics:")
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    query: LyricsQuery,
    source_order: Option<Vec<String>>,
    disabled_sources: Option<Vec<String>>,
    force_refresh: Option<bool>,
) -> Result<Option<LyricsResult>, String> {
    const LYRICS_CACHE_TTL_SECS: i64 = 7 * 86_400;
    let order = source_order.unwrap_or_default();
    let disabled = disabled_sources.unwrap_or_default();
    let active = resolve_source_order(&order, &disabled);
    if active.is_empty() {
        return Ok(None);
    }
    let cache_key = format!("lyrics:{}:{}", query.video_id, active.join(","));
    if !force_refresh.unwrap_or(false) {
        if let Ok(Some(cached)) = state.library.cache_get(&cache_key, LYRICS_CACHE_TTL_SECS) {
            if let Ok(parsed) = serde_json::from_str::<LyricsResult>(&cached) {
                return Ok(Some(parsed));
            }
        }
    }
    let result = state
        .lyrics
        .lookup_with_preferences(&query, &order, &disabled)
        .await;
    if let Some(ref res) = result {
        if let Ok(json) = serde_json::to_string(res) {
            let _ = state.library.cache_set(&cache_key, &json);
        }
    }
    Ok(result)
}

// --- Playback + PoToken commands ---

#[tauri::command]
fn player_get_state(state: State<'_, AppState>) -> PlayerHydration {
    state.playback.hydration()
}

#[tauri::command]
async fn player_play_context(
    state: State<'_, AppState>,
    tracks: Vec<Track>,
    start_index: usize,
    source_title: String,
) -> Result<(), String> {
    state
        .playback
        .play_context(tracks, start_index, source_title)
        .await
}

#[tauri::command]
async fn player_play_track(
    state: State<'_, AppState>,
    track: Track,
    source_title: String,
) -> Result<(), String> {
    state.playback.play_track(track, source_title).await
}

#[tauri::command]
async fn player_enqueue(
    state: State<'_, AppState>,
    track: Track,
    play_next: bool,
) -> Result<(), String> {
    state.playback.enqueue(track, play_next).await
}

#[tauri::command]
async fn player_jump(state: State<'_, AppState>, index: usize) -> Result<(), String> {
    state.playback.jump(index).await
}

#[tauri::command]
async fn player_remove_queue_item(
    state: State<'_, AppState>,
    index: usize,
) -> Result<(), String> {
    state.playback.remove_queue_item(index).await
}

#[tauri::command]
async fn player_toggle_play(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.toggle_play().await
}

#[tauri::command]
async fn player_pause(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.pause().await
}

#[tauri::command]
async fn player_resume(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.resume().await
}

#[tauri::command]
async fn player_stop(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.stop().await
}

#[tauri::command]
async fn player_next(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.skip_next().await
}

#[tauri::command]
async fn player_previous(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.skip_previous().await
}

#[tauri::command]
async fn player_seek(state: State<'_, AppState>, position_ms: i64) -> Result<(), String> {
    state.playback.seek(position_ms).await
}

#[tauri::command]
async fn player_toggle_shuffle(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.toggle_shuffle().await
}

#[tauri::command]
async fn player_cycle_repeat(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.cycle_repeat().await
}

#[tauri::command]
fn player_set_po_token(state: State<'_, AppState>, po_token: Option<PoTokenPair>) {
    state.playback.set_po_token(po_token);
}

#[tauri::command]
async fn ensure_visitor_data(state: State<'_, AppState>) -> Result<Option<String>, String> {
    state
        .catalog
        .client()
        .ensure_visitor_data(false)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_botguard_challenge(state: State<'_, AppState>) -> Result<Value, String> {
    potoken::fetch_challenge(state.catalog.client().http())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn generate_integrity_token(
    state: State<'_, AppState>,
    botguard_response: String,
) -> Result<IntegrityToken, String> {
    potoken::generate_integrity_token(state.catalog.client().http(), &botguard_response)
        .await
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_spotibai_player::init())
        .plugin(tauri_plugin_spotibai_secure_store::init())
        .setup(|app| {
            let db_path = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app_data_dir: {e}"))?
                .join("spotibai.db");
            let library = Arc::new(
                LibraryStore::open(&db_path)
                    .map_err(|e| format!("library startup migration failed: {e}"))?,
            );
            let innertube = InnertubeClient::new();
            let catalog = CatalogService::new(innertube.clone());
            let auth = AuthController::new(app.handle().clone(), catalog.clone(), Arc::clone(&library));
            auth.restore_on_startup();
            let playback =
                PlaybackController::new(app.handle().clone(), innertube, Arc::clone(&library));
            app.manage(AppState {
                catalog,
                library,
                lyrics: LyricsRepository::new(),
                auth,
                playback,
            });
            #[cfg(desktop)]
            {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                app.handle().plugin(tauri_plugin_process::init())?;
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_home,
            get_home_continuation,
            get_explore,
            get_browse,
            search_catalog,
            search_suggestions,
            get_album,
            get_artist,
            get_playlist,
            get_library,
            refresh_library,
            toggle_like,
            is_liked,
            toggle_save_item,
            is_saved_item,
            create_playlist,
            rename_playlist,
            delete_playlist,
            add_to_playlist,
            remove_from_playlist,
            auth_get_state,
            auth_open_login,
            auth_check_login,
            auth_cancel_login,
            auth_sign_out,
            get_recent_searches,
            add_recent_search,
            remove_recent_search,
            clear_recent_searches,
            record_play,
            get_recent_history,
            clear_play_history,
            clear_lyrics_cache,
            get_lyrics,
            player_get_state,
            player_play_context,
            player_play_track,
            player_enqueue,
            player_jump,
            player_remove_queue_item,
            player_toggle_play,
            player_pause,
            player_resume,
            player_stop,
            player_next,
            player_previous,
            player_seek,
            player_toggle_shuffle,
            player_cycle_repeat,
            player_set_po_token,
            ensure_visitor_data,
            fetch_botguard_challenge,
            generate_integrity_token,
            get_song_radio,
            get_playlist_options,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spotibai");
}
