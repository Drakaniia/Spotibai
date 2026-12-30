mod apk_installer;
mod auth;
mod downloads;
mod playback;
mod cast;
mod together;
mod spotify;
mod spotify_import;
mod tray;

use std::sync::Arc;

use serde_json::Value;
use spotibai_core::blend::{self, BlendResult};
use spotibai_core::catalog::CatalogService;
use spotibai_core::catalog::types::{
    AlbumPage, ArtistPage, BrowsePage, ExplorePage, ForYouPage, HomePage, PlaylistPage,
    SearchResults, Shelf, Suggestions, Track,
};
use spotibai_core::dj::{self, DjSessionSet, DjVibe};
use spotibai_core::innertube::InnertubeClient;
use spotibai_core::innertube::potoken::{self, IntegrityToken, PoTokenPair};
use spotibai_core::library::{
    DownloadEntry, DownloadSettings, DownloadedList, LibrarySnapshot, LibraryStore,
    LocalPlaylistSummary, OfflineBackup, Onboarding, SavedItem, StorageStats,
};
use spotibai_core::local_audio;
use spotibai_core::lyrics::providers::{
    LyricsQuery, LyricsRepository, LyricsResult, resolve_source_order,
};
use spotibai_core::podcasts::{
    EpisodeProgress, MoreEpisodes, PodcastEpisode, PodcastHome, PodcastService, PodcastShow,
    PodcastShowPage,
};
use spotibai_core::cast::CastTarget;
use spotibai_core::radio::{RadioService, RadioStation, make_custom_station};
use spotibai_core::recognize::{self, RecognizedTrack};
use spotibai_core::recs::{MIX_PREFIX, RecsService};
use spotibai_core::stats::{
    self, Badge, ReplayRange, ReplaySummary, WrappedPeriod, WrappedSummary,
};
use spotibai_core::together::RoomView;
use tauri::{Manager, State};

use auth::{AuthController, AuthState};
use cast::{CastController, CastSnapshot};
use downloads::{DownloadManager, DownloadsSnapshot};
use playback::{PlaybackController, PlayerHydration};
use together::TogetherController;

struct AppState {
    catalog: CatalogService,
    podcasts: PodcastService,
    radio: RadioService,
    recs: RecsService,
    library: Arc<LibraryStore>,
    lyrics: LyricsRepository,
    auth: AuthController,
    downloads: DownloadManager,
    playback: PlaybackController,
    cast: CastController,
    together: TogetherController,
    playlist_edits: tokio::sync::Mutex<()>,
}

#[tauri::command]
async fn get_home(state: State<'_, AppState>, params: Option<String>) -> Result<HomePage, String> {
    if let Some(p) = params.as_deref().filter(|s| !s.is_empty()) {
        return state
            .catalog
            .home_with_params(Some(p))
            .await
            .map_err(|e| e.to_string());
    }
    // Our own recommendations; YouTube Music's home only when they come up empty.
    match state.recs.home(state.catalog.client(), &state.library).await {
        Ok(page) if !page.shelves.is_empty() => return Ok(page),
        Ok(_) => {}
        Err(e) => eprintln!(
            "home recommendations failed: {}",
            spotibai_core::util::redact_log_text(&e.to_string())
        ),
    }
    state.catalog.home().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_for_you(
    state: State<'_, AppState>,
    home_params: Option<String>,
) -> Result<ForYouPage, String> {
    state
        .catalog
        .for_you(home_params.as_deref().filter(|s| !s.is_empty()))
        .await
        .map_err(|e| e.to_string())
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

/// Shelves of what people in `country` (ISO code, "ZZ" = worldwide) listen to.
/// Each source fails alone: a shelf is missing, never the whole feed.
#[tauri::command]
async fn get_charts(
    state: State<'_, AppState>,
    country: String,
    country_name: String,
) -> Result<Vec<Shelf>, String> {
    if country.len() != 2 || !country.bytes().all(|b| b.is_ascii_alphabetic()) {
        return Err(format!("bad country code: {country}"));
    }
    let country = country.to_ascii_uppercase();
    let (songs, yt, playlists, releases) = tokio::join!(
        state.recs.charts(state.catalog.client(), &state.library, &country_name),
        state.catalog.charts(&country),
        state.catalog.popular_playlists(&country, &country_name),
        state.catalog.new_releases(),
    );
    let mut songs = songs.into_iter();
    let mut yt = yt.unwrap_or_default().into_iter();
    // Viral first: trending playlists sit beside the country's top songs.
    let (top, global) = (songs.next(), songs.next());
    let trending = yt.next();
    let popular_playlists = playlists.ok().flatten();
    let mut shelves: Vec<Shelf> = [top, popular_playlists, trending, global]
        .into_iter()
        .flatten()
        .collect();
    shelves.extend(releases.unwrap_or_default().into_iter().take(1));
    shelves.extend(yt);
    Ok(shelves)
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
async fn spotify_resolve_track(
    state: State<'_, AppState>,
    spotify_id: String,
    title: String,
    artist: String,
    album: Option<String>,
    duration_sec: Option<u32>,
) -> Result<Track, String> {
    if let Ok(Some(cached)) = state.library.get_spotify_match(&spotify_id) {
        return Ok(cached);
    }
    let query = format!("{artist} {title}").trim().to_string();
    let results = state.catalog.search(&query).await.map_err(|e| e.to_string())?;
    let mut candidates = results.songs;
    candidates.extend(results.top);
    let primary_artist = artist.split(',').next().unwrap_or(&artist).trim();
    let matched = spotibai_core::recs::matching::best_match_with_duration(
        &title,
        primary_artist,
        album.as_deref().unwrap_or(""),
        duration_sec,
        candidates,
    )
    .ok_or_else(|| format!("No matching YouTube Music song found for {title}."))?;
    let track = Track {
        video_id: matched.id,
        title: matched.title,
        artists: matched.artists,
        album: matched.album,
        duration_sec: matched.duration_sec,
        explicit: matched.explicit,
        thumbnail: matched.thumbnail,
        index: None,
        plays: None,
        set_video_id: None,
        source: None,
    };
    let _ = state.library.put_spotify_match(&spotify_id, &track);
    Ok(track)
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
    if id.starts_with(MIX_PREFIX) {
        return state
            .recs
            .daily_mix(state.catalog.client(), &state.library, &id)
            .await
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("no Daily Mix today: {id}"));
    }
    if id.starts_with("local_") {
        return state
            .library
            .get_local_playlist(&id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("playlist not found: {id}"));
    }
    if state.library.spotify_source(&id).ok().flatten().is_some()
        && state.auth.is_signed_in().await
        && let Ok(playlist) = state.catalog.client().editable_playlist(&id).await
    {
        return Ok(playlist);
    }
    state.catalog.playlist(&id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_song_radio(state: State<'_, AppState>, video_id: String) -> Result<Vec<Track>, String> {
    state.catalog.song_radio(&video_id).await.map_err(|e| e.to_string())
}

// --- Podcasts commands ---

#[tauri::command]
async fn get_podcast_home(state: State<'_, AppState>) -> Result<PodcastHome, String> {
    state.podcasts.home().await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_podcast_shows(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<PodcastShow>, String> {
    state
        .podcasts
        .search_shows(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn search_podcast_episodes(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<PodcastEpisode>, String> {
    state
        .podcasts
        .search_episodes(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_podcast_show(
    state: State<'_, AppState>,
    browse_id: String,
) -> Result<PodcastShowPage, String> {
    state
        .podcasts
        .show(&browse_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_podcast_more_episodes(
    state: State<'_, AppState>,
    show: PodcastShow,
    token: String,
) -> Result<MoreEpisodes, String> {
    state
        .podcasts
        .more_episodes(&show, &token)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn get_podcast_latest_episodes(
    state: State<'_, AppState>,
    per_show: Option<usize>,
) -> Result<Vec<PodcastEpisode>, String> {
    let shows = state
        .library
        .list_podcast_shows()
        .map_err(|e| e.to_string())?;
    Ok(state
        .podcasts
        .latest_from(&shows, per_show.unwrap_or(3))
        .await)
}

#[tauri::command]
fn list_subscribed_podcasts(state: State<'_, AppState>) -> Result<Vec<PodcastShow>, String> {
    state.library.list_podcast_shows().map_err(|e| e.to_string())
}

#[tauri::command]
fn is_podcast_subscribed(
    state: State<'_, AppState>,
    browse_id: String,
) -> Result<bool, String> {
    state
        .library
        .is_podcast_subscribed(&browse_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn toggle_podcast_subscription(
    state: State<'_, AppState>,
    show: PodcastShow,
) -> Result<bool, String> {
    state
        .library
        .toggle_podcast_show(&show)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_podcast_progress(state: State<'_, AppState>) -> Result<Vec<EpisodeProgress>, String> {
    state
        .library
        .list_episode_progress()
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn play_podcast_episode(
    state: State<'_, AppState>,
    episode: PodcastEpisode,
) -> Result<(), String> {
    state.playback.play_podcast_episode(episode).await
}

// --- Internet Radio commands ---

#[tauri::command]
async fn radio_popular(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<RadioStation>, String> {
    state
        .radio
        .popular(limit.unwrap_or(60))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn radio_search(
    state: State<'_, AppState>,
    query: Option<String>,
    tag: Option<String>,
    country_code: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<RadioStation>, String> {
    state
        .radio
        .search(
            query.as_deref(),
            tag.as_deref(),
            country_code.as_deref(),
            limit.unwrap_or(60),
        )
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn radio_favorites(state: State<'_, AppState>) -> Result<Vec<RadioStation>, String> {
    state
        .library
        .list_radio_favorites()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn radio_toggle_favorite(
    state: State<'_, AppState>,
    station: RadioStation,
) -> Result<bool, String> {
    state
        .library
        .toggle_radio_favorite(&station)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn radio_recents(state: State<'_, AppState>) -> Result<Vec<RadioStation>, String> {
    state.library.list_radio_recents().map_err(|e| e.to_string())
}

#[tauri::command]
fn radio_add_custom(
    state: State<'_, AppState>,
    name: String,
    stream_url: String,
) -> Result<RadioStation, String> {
    let station = make_custom_station(&name, &stream_url).map_err(|e| e.to_string())?;
    state
        .library
        .save_radio_favorite(&station)
        .map_err(|e| e.to_string())?;
    Ok(station)
}

#[tauri::command]
fn radio_remove_favorite(state: State<'_, AppState>, uuid: String) -> Result<(), String> {
    state
        .library
        .remove_radio_favorite(&uuid)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn play_radio_station(
    state: State<'_, AppState>,
    station: RadioStation,
) -> Result<(), String> {
    let radio = state.radio.clone();
    let uuid = station.uuid.clone();
    tauri::async_runtime::spawn(async move {
        radio.report_click(&uuid).await;
    });
    state.playback.play_radio_station(station).await
}

// --- Listen Together commands ---

#[tauri::command]
fn together_get_state(state: State<'_, AppState>) -> Option<RoomView> {
    state.together.current_view()
}

#[tauri::command]
fn together_create_room(
    state: State<'_, AppState>,
    name: String,
    ask_to_join: Option<bool>,
) -> Result<RoomView, String> {
    state
        .together
        .create_room(name, ask_to_join.unwrap_or(true))
}

#[tauri::command]
fn together_join_room(
    state: State<'_, AppState>,
    code: String,
    name: String,
) -> Result<RoomView, String> {
    state.together.join_room(code, name)
}

#[tauri::command]
fn together_leave_room(state: State<'_, AppState>) {
    state.together.leave_room();
}

#[tauri::command]
fn together_approve(state: State<'_, AppState>, id: String) {
    state.together.approve(id);
}

#[tauri::command]
fn together_reject(state: State<'_, AppState>, id: String) {
    state.together.reject(id);
}

#[tauri::command]
fn together_remove_member(state: State<'_, AppState>, id: String) {
    state.together.remove_member(id);
}

#[tauri::command]
fn together_set_ask_to_join(state: State<'_, AppState>, on: bool) {
    state.together.set_ask_to_join(on);
}

#[tauri::command]
fn together_set_open(state: State<'_, AppState>, on: bool) {
    state.together.set_open(on);
}

#[tauri::command]
fn together_send_chat(state: State<'_, AppState>, text: String) {
    state.together.say(text);
}

// --- Stats (Replay, Wrapped, Streaks) commands ---

fn now_millis_sys() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[tauri::command]
fn stats_get_replay(
    state: State<'_, AppState>,
    range: ReplayRange,
) -> Result<ReplaySummary, String> {
    let records = state.library.list_play_records().map_err(|e| e.to_string())?;
    Ok(stats::replay(
        &records,
        range,
        now_millis_sys(),
        &chrono::Local,
        &|_| None,
    ))
}

#[tauri::command]
fn stats_get_wrapped(
    state: State<'_, AppState>,
    period: WrappedPeriod,
) -> Result<WrappedSummary, String> {
    let records = state.library.list_play_records().map_err(|e| e.to_string())?;
    Ok(stats::wrapped(
        &records,
        period,
        now_millis_sys(),
        &chrono::Local,
    ))
}

#[tauri::command]
fn stats_get_badges(state: State<'_, AppState>) -> Result<Vec<Badge>, String> {
    let records = state.library.list_play_records().map_err(|e| e.to_string())?;
    Ok(stats::badges(&records, now_millis_sys(), &chrono::Local))
}

// --- Cast (Chromecast + DLNA) commands ---

#[tauri::command]
fn cast_get_state(state: State<'_, AppState>) -> CastSnapshot {
    state.cast.snapshot()
}

#[tauri::command]
async fn cast_scan(state: State<'_, AppState>) -> Result<Vec<CastTarget>, String> {
    state.cast.scan().await
}

#[tauri::command]
async fn cast_connect(
    state: State<'_, AppState>,
    target: CastTarget,
) -> Result<CastSnapshot, String> {
    state.cast.connect(target).await
}

#[tauri::command]
async fn cast_disconnect(state: State<'_, AppState>) -> Result<CastSnapshot, String> {
    state.cast.disconnect().await;
    Ok(state.cast.snapshot())
}

#[tauri::command]
async fn cast_set_volume(state: State<'_, AppState>, level: f32) -> Result<(), String> {
    state.cast.set_volume(level).await
}

// --- Song Recognition (Shazam) commands ---

#[tauri::command]
async fn recognize_audio(
    state: State<'_, AppState>,
    samples: Vec<i16>,
    sample_rate: u32,
) -> Result<Option<RecognizedTrack>, String> {
    let fp = recognize::fingerprint_pcm(&samples, sample_rate).map_err(|e| e.to_string())?;
    let http = state.catalog.client().http();
    let Some(mut found) = recognize::lookup_shazam(http, &fp.bytes, fp.duration_ms)
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(None);
    };

    // Best-effort catalog match so the UI can play the track immediately and file it in "Recognized".
    let q = if found.artist.is_empty() {
        found.title.clone()
    } else {
        format!("{} {}", found.title, found.artist)
    };
    if let Ok(res) = state.catalog.search(&q).await {
        if let Some(item) = res.songs.first().or_else(|| res.videos.first()) {
            found.video_id = Some(item.id.clone());
            let track = spotibai_core::catalog::types::Track {
                video_id: item.id.clone(),
                title: item.title.clone(),
                artists: item.artists.clone(),
                album: item.album.clone(),
                duration_sec: item.duration_sec,
                explicit: item.explicit,
                thumbnail: item.thumbnail.clone().or_else(|| found.cover_url.clone()),
                index: None,
                plays: None,
                set_video_id: None,
                source: None,
            };
            let _ = save_to_recognized_playlist(&state, track).await;
        }
    }
    if let Ok(id) = state.library.save_recognized(&found) {
        found.id = Some(id);
    }
    Ok(Some(found))
}

async fn save_to_recognized_playlist(state: &AppState, track: Track) -> Result<(), String> {
    const TITLE: &str = "Recognized";
    let snap = state.auth.get_library(false).await?;
    let existing_id = if snap.is_remote {
        snap.saved_playlists
            .iter()
            .find(|p| p.title.eq_ignore_ascii_case(TITLE))
            .map(|p| p.id.clone())
    } else {
        snap.local_playlists
            .iter()
            .find(|p| p.title.eq_ignore_ascii_case(TITLE))
            .map(|p| p.id.clone())
    };
    let playlist_id = match existing_id {
        Some(id) => id,
        None => {
            state
                .auth
                .create_playlist(TITLE.to_string(), Some("Songs identified by Spotibai".to_string()))
                .await?
                .id
        }
    };
    let already_in = if playlist_id.starts_with("local_") {
        state
            .library
            .get_local_playlist(&playlist_id)
            .ok()
            .flatten()
            .is_some_and(|p| p.tracks.iter().any(|t| t.video_id == track.video_id))
    } else {
        state
            .catalog
            .playlist(&playlist_id)
            .await
            .ok()
            .is_some_and(|p| p.tracks.iter().any(|t| t.video_id == track.video_id))
    };
    if !already_in {
        state.auth.add_to_playlist(playlist_id, track).await?;
    }
    Ok(())
}

#[tauri::command]
fn recognize_history(state: State<'_, AppState>) -> Result<Vec<RecognizedTrack>, String> {
    state.library.list_recognized(30).map_err(|e| e.to_string())
}

#[tauri::command]
fn recognize_delete_history(state: State<'_, AppState>, id: i64) -> Result<(), String> {
    state.library.delete_recognized(id).map_err(|e| e.to_string())
}

#[tauri::command]
fn recognize_clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.library.clear_recognized().map_err(|e| e.to_string())
}

/// Where a song can be added: the account's editable playlists signed in, the local ones signed out.
#[tauri::command]
async fn get_playlist_options(
    state: State<'_, AppState>,
    video_id: String,
) -> Result<Vec<spotibai_core::catalog::menu::PlaylistOption>, String> {
    use spotibai_core::catalog::menu::PlaylistOption;

    let signed_in = state.auth.is_signed_in().await;
    let local = if signed_in {
        state.library.imported_local_playlists()
    } else {
        state.library.snapshot().map(|snapshot| snapshot.local_playlists)
    }.map_err(|err| err.to_string())?;
    let mut options = if signed_in {
        match state.catalog.playlist_options(&video_id).await {
            Ok(options) => options,
            Err(err) if local.is_empty() => return Err(err.to_string()),
            Err(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };
    options.extend(local.into_iter().map(|playlist| PlaylistOption {
        playlist_id: playlist.id,
        title: playlist.title,
    }));
    Ok(options)
}

#[tauri::command]
async fn get_library(state: State<'_, AppState>) -> Result<LibrarySnapshot, String> {
    state.auth.get_library(false).await
}

#[tauri::command]
fn get_onboarding(state: State<'_, AppState>) -> Result<Onboarding, String> {
    state.library.onboarding().map_err(|e| e.to_string())
}

#[tauri::command]
fn finish_onboarding(state: State<'_, AppState>, artists: Vec<SavedItem>) -> Result<(), String> {
    state.library.finish_onboarding(&artists).map_err(|e| e.to_string())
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
    let _edit = state.playlist_edits.lock().await;
    state.auth.create_playlist(title, description).await
}

#[tauri::command]
async fn rename_playlist(
    state: State<'_, AppState>,
    id: String,
    title: String,
) -> Result<(), String> {
    let _edit = state.playlist_edits.lock().await;
    state.auth.rename_playlist(id, title).await
}

#[tauri::command]
async fn delete_playlist(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let _edit = state.playlist_edits.lock().await;
    state.auth.delete_playlist(id).await
}

#[tauri::command]
async fn add_to_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    track: Track,
) -> Result<(), String> {
    let _edit = state.playlist_edits.lock().await;
    state.auth.add_to_playlist(playlist_id, track).await
}

#[tauri::command]
async fn remove_from_playlist(
    state: State<'_, AppState>,
    playlist_id: String,
    video_id: String,
    set_video_id: Option<String>,
) -> Result<(), String> {
    let _edit = state.playlist_edits.lock().await;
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
    let _edit = state.playlist_edits.lock().await;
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
    source_href: Option<String>,
) -> Result<(), String> {
    let res = state
        .playback
        .play_context(tracks, start_index, source_title, source_href)
        .await;
    state.together.notify_player_changed();
    res
}

#[tauri::command]
async fn player_play_track(
    state: State<'_, AppState>,
    track: Track,
    source_title: String,
    source_href: Option<String>,
) -> Result<(), String> {
    let res = state
        .playback
        .play_track(track, source_title, source_href)
        .await;
    state.together.notify_player_changed();
    res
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
    let res = state.playback.toggle_play().await;
    state.together.notify_player_changed();
    res
}

#[tauri::command]
async fn player_pause(state: State<'_, AppState>) -> Result<(), String> {
    let res = state.playback.pause().await;
    state.together.notify_player_changed();
    res
}

#[tauri::command]
async fn player_resume(state: State<'_, AppState>) -> Result<(), String> {
    let res = state.playback.resume().await;
    state.together.notify_player_changed();
    res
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
async fn player_set_autoplay(state: State<'_, AppState>, enabled: bool) -> Result<(), String> {
    state.playback.set_autoplay(enabled).await
}

#[tauri::command]
fn player_set_crossfade(state: State<'_, AppState>, ms: i64) {
    state.playback.set_crossfade(ms);
}

#[tauri::command]
fn player_set_shuffle_mode(
    state: State<'_, AppState>,
    mode: spotibai_core::queue::shuffle::ShuffleMode,
) {
    state.playback.set_shuffle_mode(mode);
}

#[tauri::command]
fn player_set_keep_queued(state: State<'_, AppState>, keep: bool) {
    state.playback.set_keep_queued(keep);
}

#[tauri::command]
fn player_set_play_next_in_order(state: State<'_, AppState>, enabled: bool) {
    state.playback.set_play_next_in_order(enabled);
}

#[tauri::command]
async fn player_reshuffle(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.reshuffle().await
}

#[tauri::command]
fn player_set_smart_shuffle_enabled(state: State<'_, AppState>, enabled: bool) {
    state.playback.set_smart_shuffle_enabled(enabled);
}

#[tauri::command]
fn player_set_smart_shuffle_interval(state: State<'_, AppState>, interval: usize) {
    state.playback.set_smart_shuffle_interval(interval);
}

#[tauri::command]
async fn player_select_radio_chip(
    state: State<'_, AppState>,
    playlist_id: String,
) -> Result<(), String> {
    state.playback.select_radio_chip(playlist_id).await
}

#[cfg(target_os = "windows")]
fn apply_windows_material(window: &tauri::WebviewWindow, material: &str, dark: bool) {
    let _ = window_vibrancy::clear_mica(window);
    let _ = window_vibrancy::clear_acrylic(window);
    match material {
        "mica" => {
            let _ = window_vibrancy::apply_mica(window, Some(dark));
        }
        "acrylic" => {
            let tint = if dark {
                (17, 16, 15, 165)
            } else {
                (255, 250, 246, 165)
            };
            let _ = window_vibrancy::apply_acrylic(window, Some(tint));
        }
        _ => {}
    }
}

#[tauri::command]
fn window_set_always_on_top(window: tauri::WebviewWindow, on_top: bool) -> Result<(), String> {
    #[cfg(desktop)]
    {
        window.set_always_on_top(on_top).map_err(|e| e.to_string())?;
    }
    #[cfg(not(desktop))]
    {
        let _ = (window, on_top);
    }
    Ok(())
}

#[tauri::command]
fn window_set_material(window: tauri::WebviewWindow, material: String, dark: bool) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    apply_windows_material(&window, &material, dark);
    #[cfg(not(target_os = "windows"))]
    let _ = (window, material, dark);
    Ok(())
}

#[tauri::command]
fn window_toggle_mini(app: tauri::AppHandle) -> Result<bool, String> {
    #[cfg(desktop)]
    {
        if let Some(existing) = app.get_webview_window("mini") {
            let _ = existing.close();
            return Ok(false);
        }
        let win = tauri::WebviewWindowBuilder::new(&app, "mini", tauri::WebviewUrl::App("mini".into()))
            .title("Spotibai Mini")
            .inner_size(360.0, 96.0)
            .min_inner_size(240.0, 96.0)
            .decorations(false)
            .transparent(true)
            .always_on_top(true)
            .resizable(false)
            .build()
            .map_err(|e| e.to_string())?;
        #[cfg(target_os = "windows")]
        apply_windows_material(&win, "acrylic", true);
        let _ = win;
        return Ok(true);
    }
    #[cfg(not(desktop))]
    {
        let _ = app;
        Ok(false)
    }
}

#[tauri::command]
fn window_set_mini_mode(window: tauri::WebviewWindow, mode: String) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let (w, h) = if mode == "artwork" { (280.0, 280.0) } else { (360.0, 96.0) };
        window
            .set_size(tauri::LogicalSize::new(w, h))
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(desktop))]
    let _ = (window, mode);
    Ok(())
}

#[tauri::command]
fn window_focus_main(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.show();
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }
    #[cfg(not(desktop))]
    let _ = app;
    Ok(())
}

#[tauri::command]
fn player_set_volume(
    state: State<'_, AppState>,
    volume: f64,
    muted: Option<bool>,
    persist: Option<bool>,
) -> Result<(), String> {
    state
        .playback
        .set_volume(volume, muted, persist.unwrap_or(true))
}

#[tauri::command]
fn player_toggle_mute(state: State<'_, AppState>) -> Result<(), String> {
    state.playback.toggle_mute()
}

#[tauri::command]
fn player_set_po_token(state: State<'_, AppState>, po_token: Option<PoTokenPair>) {
    state.playback.set_po_token(po_token.clone());
    state.downloads.set_po_token(po_token);
}

#[tauri::command]
fn desktop_player_event(
    #[allow(unused_variables)] app: tauri::AppHandle,
    #[allow(unused_variables)] event: tauri_plugin_spotibai_player::PlayerEvent,
) {
    #[cfg(desktop)]
    {
        use tauri_plugin_spotibai_player::PlayerExt;
        app.player().report_event(event);
    }
}

#[tauri::command]
fn downloads_get_snapshot(state: State<'_, AppState>) -> Result<DownloadsSnapshot, String> {
    state.downloads.snapshot()
}

#[tauri::command]
fn downloads_enqueue_track(state: State<'_, AppState>, track: Track) -> Result<DownloadEntry, String> {
    state.downloads.enqueue_track(track)
}

#[tauri::command]
fn downloads_enqueue_list(state: State<'_, AppState>, list: DownloadedList) -> Result<(), String> {
    state.downloads.enqueue_list(list)
}

#[tauri::command]
fn downloads_retry_track(state: State<'_, AppState>, video_id: String) -> Result<(), String> {
    state.downloads.retry_track(&video_id)
}

#[tauri::command]
fn downloads_remove_track(state: State<'_, AppState>, video_id: String) -> Result<(), String> {
    state.downloads.remove_track(&video_id)
}

#[tauri::command]
fn downloads_remove_list(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.downloads.remove_list(&id)
}

#[tauri::command]
fn downloads_get_list(state: State<'_, AppState>, id: String) -> Result<Option<DownloadedList>, String> {
    state
        .library
        .get_downloaded_list(&id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn downloads_update_settings(
    state: State<'_, AppState>,
    settings: DownloadSettings,
) -> Result<DownloadSettings, String> {
    state.downloads.update_settings(settings).await
}

#[tauri::command]
async fn downloads_run_smart_now(state: State<'_, AppState>) -> Result<usize, String> {
    state.downloads.run_smart_downloads().await
}

#[tauri::command]
fn downloads_clear_cache(state: State<'_, AppState>) -> Result<StorageStats, String> {
    state.downloads.clear_audio_cache()
}

#[tauri::command]
fn downloads_set_device_conditions(
    state: State<'_, AppState>,
    on_wifi: bool,
    battery_pct: u8,
    charging: bool,
) {
    state
        .downloads
        .set_device_conditions(on_wifi, battery_pct, charging);
}

#[tauri::command]
fn get_offline_backup(state: State<'_, AppState>) -> Result<OfflineBackup, String> {
    state
        .library
        .offline_backup(true)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn local_audio_list(state: State<'_, AppState>) -> Result<Vec<Track>, String> {
    state
        .library
        .list_local_audio_tracks()
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn local_audio_import(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<Vec<Track>, String> {
    let files = local_audio::collect_audio_paths(&paths);
    if files.is_empty() {
        return Err("No supported audio files found (.flac, .wav, .m4a, .mp3, .ogg, .opus).".into());
    }
    let mut tracks = Vec::with_capacity(files.len());
    for file in files {
        if let Ok(track) = local_audio::track_from_local_file(&file) {
            tracks.push(track);
        }
    }
    if tracks.is_empty() {
        return Err("Could not read any of the selected audio files.".into());
    }
    state
        .library
        .upsert_local_audio_tracks(&tracks)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn local_audio_remove(state: State<'_, AppState>, video_id: String) -> Result<(), String> {
    state
        .library
        .remove_local_audio_track(&video_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn blend_export_code(state: State<'_, AppState>, name: String) -> Result<String, String> {
    let card = blend::build_taste_card(&name, &state.library).map_err(|e| e.to_string())?;
    if card.artists.is_empty() && card.tracks.is_empty() {
        return Err("Like or play a few songs first to generate your Taste Code.".into());
    }
    blend::encode_taste_card(&card)
}

#[tauri::command]
fn blend_compute(
    state: State<'_, AppState>,
    my_name: String,
    friend_code: String,
) -> Result<BlendResult, String> {
    let mine = blend::build_taste_card(&my_name, &state.library).map_err(|e| e.to_string())?;
    let theirs = blend::decode_taste_card(&friend_code)?;
    Ok(blend::compute_blend(&mine, &theirs))
}

#[tauri::command]
async fn dj_build_set(
    state: State<'_, AppState>,
    vibe: DjVibe,
    exclude_ids: Vec<String>,
) -> Result<DjSessionSet, String> {
    dj::build_dj_set(
        vibe,
        &exclude_ids,
        &state.catalog,
        &state.recs,
        &state.library,
    )
    .await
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

#[tauri::command]
async fn apk_download_and_install(
    app: tauri::AppHandle,
    url: String,
    expected_sha256: Option<String>,
) -> Result<(), String> {
    apk_installer::download_and_install(app, url, expected_sha256).await
}

fn is_spotibai_github_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path().starts_with("/Drakaniia/Spotibai/")
}

#[tauri::command]
fn open_release_url(app: tauri::AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !is_spotibai_github_url(&url) {
        return Err("Only Spotibai GitHub links can be opened here.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Could not open GitHub.".into())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default().plugin(
        tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build(),
    );
    #[cfg(mobile)]
    let builder = builder.plugin(tauri_plugin_deep_link::init());
    #[cfg(target_os = "android")]
    let builder = builder.plugin(apk_installer::init());
    builder
        .plugin(tauri_plugin_spotibai_player::init())
        .plugin(tauri_plugin_spotibai_secure_store::init())
        .setup(|app| {
            spotify::setup(app)?;
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app_data_dir: {e}"))?;
            let _ = std::fs::create_dir_all(&data_dir);
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700));
            }
            let db_path = data_dir.join("spotibai.db");
            let library = Arc::new(
                LibraryStore::open(&db_path)
                    .map_err(|e| format!("library startup migration failed: {e}"))?,
            );
            let innertube = InnertubeClient::new();
            let catalog = CatalogService::new(innertube.clone());
            let podcasts = PodcastService::new(innertube.clone());
            let auth = AuthController::new(app.handle().clone(), catalog.clone(), Arc::clone(&library));
            auth.restore_on_startup();
            let downloads =
                DownloadManager::new(app.handle().clone(), innertube.clone(), Arc::clone(&library));
            let playback = PlaybackController::new(
                app.handle().clone(),
                innertube,
                Arc::clone(&library),
                downloads.clone(),
            );
            let cast = CastController::new(app.handle().clone(), playback.clone());
            let together = TogetherController::new(app.handle().clone(), playback.clone());
            app.manage(AppState {
                catalog,
                podcasts,
                radio: RadioService::new(),
                recs: RecsService::new(),
                library,
                lyrics: LyricsRepository::new(),
                auth,
                downloads,
                playback,
                cast,
                together,
                playlist_edits: tokio::sync::Mutex::new(()),
            });
            #[cfg(desktop)]
            {
                app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
                app.handle().plugin(tauri_plugin_process::init())?;
                #[cfg(target_os = "windows")]
                if let Some(win) = app.get_webview_window("main") {
                    apply_windows_material(&win, "mica", true);
                }
                if let Err(err) = tray::setup(app.handle()) {
                    eprintln!(
                    "[spotibai] failed to set up tray icon: {}",
                    spotibai_core::util::redact_log_text(&err.to_string())
                );
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_home,
            get_home_continuation,
            get_for_you,
            get_charts,
            get_explore,
            get_browse,
            search_catalog,
            search_suggestions,
            get_album,
            get_artist,
            get_playlist,
            spotify_import::search_spotify_import_songs,
            spotify_import::spotify_playlist_source,
            spotify_import::spotify_refresh_tracks,
            spotify_import::apply_spotify_import,
            spotify::spotify_account,
            spotify::spotify_connect,
            spotify::spotify_cancel,
            spotify::spotify_disconnect,
            spotify::spotify_library_page,
            spotify::spotify_open,
            spotify_resolve_track,
            get_library,
            get_onboarding,
            finish_onboarding,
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
            player_set_autoplay,
            player_set_crossfade,
            player_set_shuffle_mode,
            player_set_keep_queued,
            player_set_play_next_in_order,
            player_reshuffle,
            player_set_smart_shuffle_enabled,
            player_set_smart_shuffle_interval,
            player_select_radio_chip,
            window_set_always_on_top,
            window_set_material,
            window_toggle_mini,
            window_set_mini_mode,
            window_focus_main,
            player_set_volume,
            player_toggle_mute,
            player_set_po_token,
            desktop_player_event,
            downloads_get_snapshot,
            downloads_enqueue_track,
            downloads_enqueue_list,
            downloads_retry_track,
            downloads_remove_track,
            downloads_remove_list,
            downloads_get_list,
            downloads_update_settings,
            downloads_run_smart_now,
            downloads_clear_cache,
            downloads_set_device_conditions,
            get_offline_backup,
            local_audio_list,
            local_audio_import,
            local_audio_remove,
            blend_export_code,
            blend_compute,
            dj_build_set,
            ensure_visitor_data,
            fetch_botguard_challenge,
            generate_integrity_token,
            get_song_radio,
            get_playlist_options,
            get_podcast_home,
            search_podcast_shows,
            search_podcast_episodes,
            get_podcast_show,
            get_podcast_more_episodes,
            get_podcast_latest_episodes,
            list_subscribed_podcasts,
            is_podcast_subscribed,
            toggle_podcast_subscription,
            list_podcast_progress,
            play_podcast_episode,
            radio_popular,
            radio_search,
            radio_favorites,
            radio_toggle_favorite,
            radio_recents,
            radio_add_custom,
            radio_remove_favorite,
            play_radio_station,
            together_get_state,
            together_create_room,
            together_join_room,
            together_leave_room,
            together_approve,
            together_reject,
            together_remove_member,
            together_set_ask_to_join,
            together_set_open,
            together_send_chat,
            stats_get_replay,
            stats_get_wrapped,
            stats_get_badges,
            cast_get_state,
            cast_scan,
            cast_connect,
            cast_disconnect,
            cast_set_volume,
            apk_download_and_install,
            open_release_url,
            recognize_audio,
            recognize_history,
            recognize_delete_history,
            recognize_clear_history,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Spotibai")
        .run(|app, event| {
            if matches!(
                event,
                tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit
            ) {
                app.state::<AppState>().playback.persist_session_now();
            }
        });
}
