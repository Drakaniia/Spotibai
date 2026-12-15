// YouTube Music sign-in, secure cookie storage, sign-out wipe, and signed-in library dispatch (SPEC §6 & Q15).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use spotibai_core::catalog::CatalogService;
use spotibai_core::catalog::types::{AccountProfile, Track};
use spotibai_core::innertube::{InnertubeError, sapisid_from};
use spotibai_core::library::{LibrarySnapshot, LibraryStore, LocalPlaylistSummary, SavedItem};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_spotibai_secure_store::SecureStoreExt;
use tokio::sync::RwLock;
use url::Url;

const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";
const MUSIC_URL: &str = "https://music.youtube.com/";
const YOUTUBE_URL: &str = "https://www.youtube.com/";
const LOGIN_WINDOW_LABEL: &str = "login";
const COOKIE_STORAGE_KEY: &str = "ytm_session_cookie";

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthState {
    pub signed_in: bool,
    pub account: Option<AccountProfile>,
    pub login_in_progress: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct AuthController {
    app: AppHandle,
    catalog: CatalogService,
    local_library: Arc<LibraryStore>,
    state: Arc<RwLock<AuthState>>,
    remote_library: Arc<RwLock<Option<LibrarySnapshot>>>,
    login_done: Arc<AtomicBool>,
}

impl AuthController {
    pub fn new(app: AppHandle, catalog: CatalogService, local_library: Arc<LibraryStore>) -> Self {
        Self {
            app,
            catalog,
            local_library,
            state: Arc::new(RwLock::new(AuthState::default())),
            remote_library: Arc::new(RwLock::new(None)),
            login_done: Arc::new(AtomicBool::new(false)),
        }
    }

    pub async fn state(&self) -> AuthState {
        self.state.read().await.clone()
    }

    pub async fn is_signed_in(&self) -> bool {
        self.state.read().await.signed_in
    }

    async fn emit_auth(&self) {
        let snap = self.state.read().await.clone();
        let _ = self.app.emit("auth://changed", snap);
    }

    fn emit_library(&self, snap: &LibrarySnapshot) {
        let _ = self.app.emit("library://changed", self.with_imported_playlists(snap.clone()));
    }

    fn with_imported_playlists(&self, mut snap: LibrarySnapshot) -> LibrarySnapshot {
        if snap.is_remote {
            snap.local_playlists = self.local_library.imported_local_playlists().unwrap_or_default();
        }
        snap
    }

    pub(crate) async fn notify_library_changed(&self) {
        if let Ok(snap) = self.get_library(false).await {
            self.emit_library(&snap);
        }
    }

    /// Restores a previously stored session cookie from OS secure storage on startup.
    pub fn restore_on_startup(&self) {
        let this = self.clone();
        tauri::async_runtime::spawn(async move {
            let Ok(Some(cookie)) = this.app.secure_store().get(COOKIE_STORAGE_KEY).await else {
                return;
            };
            if !has_complete_session_cookies(&cookie) {
                let _ = this.app.secure_store().delete(COOKIE_STORAGE_KEY).await;
                return;
            }
            this.catalog.client().set_cookie(Some(cookie)).await;
            {
                let mut st = this.state.write().await;
                st.signed_in = true;
                st.error = None;
            }
            this.emit_auth().await;
            this.hydrate_signed_in_data().await;
        });
    }

    async fn hydrate_signed_in_data(&self) {
        let (profile_res, lib_res) = tokio::join!(
            self.catalog.account_profile(),
            self.catalog.remote_library(),
        );
        if !self.is_signed_in().await {
            return;
        }
        let mut profile_loaded = false;
        if let Ok(Some(profile)) = profile_res {
            profile_loaded = true;
            let mut st = self.state.write().await;
            st.account = Some(profile);
            st.error = None;
        }
        match lib_res {
            Ok(snap) => {
                *self.remote_library.write().await = Some(snap.clone());
                self.emit_library(&snap);
            }
            Err(InnertubeError::NotSignedIn) if !profile_loaded => {
                self.expire_session().await;
                return;
            }
            Err(_) => {}
        }
        self.emit_auth().await;
    }

    /// Clears a dead/expired YouTube Music session so the app falls back to local mode instead of failing every library/like call.
    async fn expire_session(&self) {
        self.login_done.store(false, Ordering::SeqCst);
        let _ = self.app.secure_store().delete(COOKIE_STORAGE_KEY).await;
        self.catalog.client().set_cookie(None).await;
        *self.remote_library.write().await = None;
        {
            let mut st = self.state.write().await;
            st.signed_in = false;
            st.account = None;
            st.login_in_progress = false;
            st.error = Some("Your YouTube Music session expired. Sign in again.".into());
        }
        self.emit_auth().await;
        if let Ok(local_snap) = self.local_library.snapshot() {
            self.emit_library(&local_snap);
        }
    }

    async fn map_remote_err<T>(&self, res: Result<T, InnertubeError>) -> Result<T, String> {
        match res {
            Ok(v) => Ok(v),
            Err(InnertubeError::NotSignedIn) => {
                self.expire_session().await;
                Err("Your YouTube Music session expired. Sign in again.".into())
            }
            Err(e) => Err(e.to_string()),
        }
    }

    pub async fn open_login(&self) -> Result<AuthState, String> {
        self.login_done.store(false, Ordering::SeqCst);
        {
            let mut st = self.state.write().await;
            st.login_in_progress = true;
            st.error = None;
        }
        self.emit_auth().await;

        // Start with a clean cookie jar so Google shows the account chooser instead of reusing a stale session.
        let _ = self.app.secure_store().clear_webview_cookies().await;
        if let Some(existing) = self.app.get_webview_window(LOGIN_WINDOW_LABEL) {
            let _ = existing.close();
        }

        let url = Url::parse(SIGN_IN_URL).map_err(|e| e.to_string())?;
        let nav_controller = self.clone();
        let sent_to_music = Arc::new(AtomicBool::new(false));
        let sent_flag = Arc::clone(&sent_to_music);

        #[allow(unused_mut)]
        let mut builder = WebviewWindowBuilder::new(&self.app, LOGIN_WINDOW_LABEL, WebviewUrl::External(url))
            .title("Sign in to YouTube Music")
            .on_navigation(move |nav_url| {
                if !is_youtube_return_url(nav_url) {
                    return true;
                }
                let ctrl = nav_controller.clone();
                let sent = Arc::clone(&sent_flag);
                let host = nav_url.host_str().unwrap_or("").to_ascii_lowercase();
                tauri::async_runtime::spawn(async move {
                    // Check immediately and over a few seconds because WebView cookies can flush after navigation starts.
                    for delay_ms in [0_u64, 800, 2_000, 4_000] {
                        if delay_ms > 0 {
                            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                        }
                        if ctrl.login_done.load(Ordering::SeqCst) {
                            return;
                        }
                        if ctrl.app.get_webview_window(LOGIN_WINDOW_LABEL).is_none() {
                            return;
                        }
                        if let Some(cookie) = ctrl.capture_session_cookie().await {
                            let _ = ctrl.complete_sign_in(cookie).await;
                            return;
                        }
                        if host != "music.youtube.com"
                            && ctrl.has_youtube_root_session().await
                            && !sent.swap(true, Ordering::SeqCst)
                        {
                            if let Some(wv) = ctrl.app.get_webview_window(LOGIN_WINDOW_LABEL) {
                                if let Ok(music) = Url::parse(MUSIC_URL) {
                                    let _ = wv.navigate(music);
                                }
                            }
                            return;
                        }
                    }
                });
                true
            });

        #[cfg(target_os = "android")]
        {
            builder = builder.activity_name("LoginActivity");
        }

        match builder.build() {
            Ok(win) => {
                let close_ctrl = self.clone();
                win.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Destroyed)
                        && !close_ctrl.login_done.load(Ordering::SeqCst)
                    {
                        let c = close_ctrl.clone();
                        tauri::async_runtime::spawn(async move {
                            let mut st = c.state.write().await;
                            if st.login_in_progress && !st.signed_in {
                                st.login_in_progress = false;
                                drop(st);
                                c.emit_auth().await;
                            }
                        });
                    }
                });
                Ok(self.state().await)
            }
            Err(e) => {
                let msg = format!(
                    "Could not open Google sign-in webview ({e}). You can keep using Spotibai signed out."
                );
                {
                    let mut st = self.state.write().await;
                    st.login_in_progress = false;
                    st.error = Some(msg.clone());
                }
                self.emit_auth().await;
                Err(msg)
            }
        }
    }

    pub async fn check_login(&self) -> Result<AuthState, String> {
        if self.is_signed_in().await {
            return Ok(self.state().await);
        }
        if let Some(cookie) = self.capture_session_cookie().await {
            return self.complete_sign_in(cookie).await;
        }
        let msg = "No YouTube Music session found yet. Complete Google sign-in in the browser window first.".to_string();
        {
            let mut st = self.state.write().await;
            st.error = Some(msg);
        }
        self.emit_auth().await;
        Ok(self.state().await)
    }

    pub async fn cancel_login(&self) -> AuthState {
        if let Some(win) = self.app.get_webview_window(LOGIN_WINDOW_LABEL) {
            let _ = win.close();
        }
        {
            let mut st = self.state.write().await;
            st.login_in_progress = false;
            st.error = None;
        }
        self.emit_auth().await;
        self.state().await
    }

    async fn read_cookies_header(&self, url_str: &str) -> Option<String> {
        let target_url = Url::parse(url_str).ok()?;
        if let Some(wv) = self
            .app
            .get_webview_window(LOGIN_WINDOW_LABEL)
            .or_else(|| self.app.get_webview_window("main"))
        {
            if let Ok(cookies) = wv.cookies_for_url(target_url) {
                let header = cookies
                    .iter()
                    .map(|c| format!("{}={}", c.name(), c.value()))
                    .collect::<Vec<_>>()
                    .join("; ");
                if has_complete_session_cookies(&header) {
                    return Some(header);
                }
            }
        }
        // Fallback to native CookieManager / WKHTTPCookieStore (SPEC §6) in case HttpOnly cookies are omitted.
        if let Ok(Some(native)) = self.app.secure_store().get_webview_cookie(url_str).await {
            if has_complete_session_cookies(&native) {
                return Some(native);
            }
        }
        None
    }

    async fn capture_session_cookie(&self) -> Option<String> {
        self.read_cookies_header(MUSIC_URL).await
    }

    async fn has_youtube_root_session(&self) -> bool {
        self.read_cookies_header(YOUTUBE_URL).await.is_some()
    }

    async fn complete_sign_in(&self, cookie_header: String) -> Result<AuthState, String> {
        if self.login_done.swap(true, Ordering::SeqCst) {
            return Ok(self.state().await);
        }
        // Persist ONLY in OS secure storage; never log or write to SQLite/files (SPEC §6.3).
        if let Err(e) = self
            .app
            .secure_store()
            .set(COOKIE_STORAGE_KEY, &cookie_header)
            .await
        {
            self.login_done.store(false, Ordering::SeqCst);
            let msg = format!("Could not store session in secure storage: {e}");
            let mut st = self.state.write().await;
            st.login_in_progress = false;
            st.error = Some(msg.clone());
            drop(st);
            self.emit_auth().await;
            return Err(msg);
        }

        self.catalog.client().set_cookie(Some(cookie_header)).await;
        *self.remote_library.write().await = None;

        if let Some(win) = self.app.get_webview_window(LOGIN_WINDOW_LABEL) {
            let _ = win.close();
        }

        {
            let mut st = self.state.write().await;
            st.signed_in = true;
            st.account = None;
            st.login_in_progress = false;
            st.error = None;
        }
        self.emit_auth().await;

        let hydrator = self.clone();
        tauri::async_runtime::spawn(async move {
            hydrator.hydrate_signed_in_data().await;
        });

        Ok(self.state().await)
    }

    /// Wipes stored cookie, WebView cookies, and remote cache; returns Library to local SQLite mode (SPEC §6.5).
    pub async fn sign_out(&self) -> Result<AuthState, String> {
        self.login_done.store(false, Ordering::SeqCst);
        if let Some(win) = self.app.get_webview_window(LOGIN_WINDOW_LABEL) {
            let _ = win.clear_all_browsing_data();
            let _ = win.close();
        }
        self.app
            .secure_store()
            .delete(COOKIE_STORAGE_KEY)
            .await
            .map_err(|e| format!("failed to delete stored session: {e}"))?;
        let _ = self.app.secure_store().clear_webview_cookies().await;
        #[cfg(desktop)]
        if let Some(main) = self.app.get_webview_window("main") {
            let _ = main.clear_all_browsing_data();
        }

        self.catalog.client().set_cookie(None).await;
        *self.remote_library.write().await = None;

        {
            let mut st = self.state.write().await;
            st.signed_in = false;
            st.account = None;
            st.login_in_progress = false;
            st.error = None;
        }
        self.emit_auth().await;

        if let Ok(local_snap) = self.local_library.snapshot() {
            self.emit_library(&local_snap);
        }
        Ok(self.state().await)
    }

    // --- Library dispatch (SPEC Q15: remote when signed in, local SQLite when signed out, no merge) ---

    pub async fn get_library(&self, force_refresh: bool) -> Result<LibrarySnapshot, String> {
        if !self.is_signed_in().await {
            return self.local_library.snapshot().map_err(|e| e.to_string());
        }
        if !force_refresh {
            if let Some(cached) = self.remote_library.read().await.clone() {
                return Ok(self.with_imported_playlists(cached));
            }
        }
        let snap = match self.catalog.remote_library().await {
            Ok(s) => s,
            Err(InnertubeError::NotSignedIn) => {
                self.expire_session().await;
                return self.local_library.snapshot().map_err(|e| e.to_string());
            }
            Err(e) => return Err(e.to_string()),
        };
        *self.remote_library.write().await = Some(snap.clone());
        self.emit_library(&snap);
        Ok(self.with_imported_playlists(snap))
    }

    async fn ensure_remote_cache(&self) -> Result<(), String> {
        if self.remote_library.read().await.is_some() {
            return Ok(());
        }
        let _ = self.get_library(true).await?;
        Ok(())
    }

    pub async fn is_liked(&self, video_id: &str) -> Result<bool, String> {
        if !self.is_signed_in().await {
            return self
                .local_library
                .is_liked(video_id)
                .map_err(|e| e.to_string());
        }
        let cache = self.remote_library.read().await;
        Ok(cache
            .as_ref()
            .is_some_and(|s| s.liked_songs.iter().any(|t| t.video_id == video_id)))
    }

    pub async fn toggle_like(&self, track: Track) -> Result<bool, String> {
        if !self.is_signed_in().await {
            let liked = self
                .local_library
                .toggle_like(&track)
                .map_err(|e| e.to_string())?;
            if let Ok(snap) = self.local_library.snapshot() {
                self.emit_library(&snap);
            }
            return Ok(liked);
        }

        let _ = self.ensure_remote_cache().await;
        let currently_liked = self
            .remote_library
            .read()
            .await
            .as_ref()
            .is_some_and(|s| s.liked_songs.iter().any(|t| t.video_id == track.video_id));
        let next_liked = !currently_liked;

        self.map_remote_err(self.catalog.rate_video(&track.video_id, next_liked).await)
            .await?;

        let updated_snap = {
            let mut guard = self.remote_library.write().await;
            let snap = guard.get_or_insert_with(|| LibrarySnapshot {
                is_remote: true,
                liked_songs: Vec::new(),
                saved_albums: Vec::new(),
                saved_artists: Vec::new(),
                saved_playlists: Vec::new(),
                local_playlists: Vec::new(),
            });
            snap.liked_songs.retain(|t| t.video_id != track.video_id);
            if next_liked {
                snap.liked_songs.insert(0, track);
            }
            snap.clone()
        };
        self.emit_library(&updated_snap);
        Ok(next_liked)
    }

    pub async fn is_saved_item(&self, kind: &str, id: &str) -> Result<bool, String> {
        if !self.is_signed_in().await {
            return self
                .local_library
                .is_saved_item(kind, id)
                .map_err(|e| e.to_string());
        }
        let cache = self.remote_library.read().await;
        let Some(snap) = cache.as_ref() else {
            return Ok(false);
        };
        let list = match kind {
            "album" => &snap.saved_albums,
            "artist" => &snap.saved_artists,
            _ => &snap.saved_playlists,
        };
        Ok(list.iter().any(|i| same_item_id(&i.id, id)))
    }

    pub async fn toggle_save_item(&self, mut item: SavedItem) -> Result<bool, String> {
        if !self.is_signed_in().await {
            let saved = self
                .local_library
                .toggle_save_item(&item)
                .map_err(|e| e.to_string())?;
            if let Ok(snap) = self.local_library.snapshot() {
                self.emit_library(&snap);
            }
            return Ok(saved);
        }

        let _ = self.ensure_remote_cache().await;
        let currently_saved = self.is_saved_item(&item.kind, &item.id).await?;
        let next_saved = !currently_saved;

        if item.kind == "artist" {
            self.map_remote_err(self.catalog.set_subscribed(&item.id, next_saved).await)
                .await?;
        } else {
            let mut playlist_id = item.playlist_id.clone();
            if playlist_id.is_none() && item.kind == "album" {
                if let Ok(alb) = self.catalog.album(&item.id).await {
                    playlist_id = alb
                        .header
                        .library
                        .map(|l| l.playlist_id)
                        .or(alb.playlist_id);
                }
            }
            let target_pid = playlist_id.clone().unwrap_or_else(|| item.id.clone());
            self.map_remote_err(self.catalog.rate_playlist(&target_pid, next_saved).await)
                .await?;
            item.playlist_id = Some(target_pid);
        }

        let updated_snap = {
            let mut guard = self.remote_library.write().await;
            let snap = guard.get_or_insert_with(|| LibrarySnapshot {
                is_remote: true,
                liked_songs: Vec::new(),
                saved_albums: Vec::new(),
                saved_artists: Vec::new(),
                saved_playlists: Vec::new(),
                local_playlists: Vec::new(),
            });
            let list = match item.kind.as_str() {
                "album" => &mut snap.saved_albums,
                "artist" => &mut snap.saved_artists,
                _ => &mut snap.saved_playlists,
            };
            list.retain(|i| !same_item_id(&i.id, &item.id));
            if next_saved {
                list.insert(0, item);
            }
            snap.clone()
        };
        self.emit_library(&updated_snap);
        Ok(next_saved)
    }

    pub async fn create_playlist(
        &self,
        title: String,
        description: Option<String>,
    ) -> Result<LocalPlaylistSummary, String> {
        if !self.is_signed_in().await {
            let pl = self
                .local_library
                .create_playlist(&title, description.as_deref())
                .map_err(|e| e.to_string())?;
            if let Ok(snap) = self.local_library.snapshot() {
                self.emit_library(&snap);
            }
            return Ok(pl);
        }
        self.create_youtube_playlist(title, description).await
    }

    pub(crate) async fn create_youtube_playlist(
        &self,
        title: String,
        description: Option<String>,
    ) -> Result<LocalPlaylistSummary, String> {
        if !self.is_signed_in().await {
            return Err("Sign in to YouTube Music to save this playlist there.".into());
        }
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return Err("playlist title cannot be empty".into());
        }
        let pid = self
            .map_remote_err(
                self.catalog
                    .create_remote_playlist(trimmed, description.as_deref())
                    .await,
            )
            .await?;
        let browse_id = if pid.starts_with("VL") {
            pid.clone()
        } else {
            format!("VL{pid}")
        };
        let saved = SavedItem {
            kind: "playlist".into(),
            id: browse_id.clone(),
            title: trimmed.to_string(),
            subtitle: "Playlist".into(),
            thumbnail: None,
            playlist_id: Some(pid.strip_prefix("VL").unwrap_or(&pid).to_string()),
        };
        let updated_snap = {
            let mut guard = self.remote_library.write().await;
            let snap = guard.get_or_insert_with(|| LibrarySnapshot {
                is_remote: true,
                liked_songs: Vec::new(),
                saved_albums: Vec::new(),
                saved_artists: Vec::new(),
                saved_playlists: Vec::new(),
                local_playlists: Vec::new(),
            });
            snap.saved_playlists.insert(0, saved);
            snap.clone()
        };
        self.emit_library(&updated_snap);
        Ok(LocalPlaylistSummary {
            id: browse_id,
            title: trimmed.to_string(),
            description,
            track_count: 0,
            thumbnail: None,
            updated_at: 0,
        })
    }

    pub async fn rename_playlist(&self, id: String, title: String) -> Result<(), String> {
        if !self.is_signed_in().await || id.starts_with("local_") {
            self.local_library
                .rename_playlist(&id, &title)
                .map_err(|e| e.to_string())?;
            self.notify_library_changed().await;
            return Ok(());
        }
        self.map_remote_err(self.catalog.rename_remote_playlist(&id, title.trim()).await)
            .await?;
        if let Some(ref mut snap) = *self.remote_library.write().await {
            for pl in &mut snap.saved_playlists {
                if same_item_id(&pl.id, &id) {
                    pl.title = title.trim().to_string();
                }
            }
            self.emit_library(snap);
        }
        Ok(())
    }

    pub async fn delete_playlist(&self, id: String) -> Result<(), String> {
        if !self.is_signed_in().await || id.starts_with("local_") {
            self.local_library
                .delete_playlist(&id)
                .map_err(|e| e.to_string())?;
            self.notify_library_changed().await;
            return Ok(());
        }
        self.map_remote_err(self.catalog.delete_remote_playlist(&id).await)
            .await?;
        self.local_library.forget_spotify_source(&id).map_err(|e| e.to_string())?;
        if let Some(ref mut snap) = *self.remote_library.write().await {
            snap.saved_playlists.retain(|pl| !same_item_id(&pl.id, &id));
            self.emit_library(snap);
        }
        Ok(())
    }

    pub async fn add_to_playlist(&self, playlist_id: String, track: Track) -> Result<(), String> {
        if !self.is_signed_in().await || playlist_id.starts_with("local_") {
            self.local_library
                .add_track_to_playlist(&playlist_id, &track)
                .map_err(|e| e.to_string())?;
            self.notify_library_changed().await;
            return Ok(());
        }
        self.map_remote_err(
            self.catalog
                .add_to_remote_playlist(&playlist_id, &track.video_id)
                .await,
        )
        .await?;
        Ok(())
    }

    pub async fn remove_from_playlist(
        &self,
        playlist_id: String,
        video_id: String,
        set_video_id: Option<String>,
    ) -> Result<(), String> {
        if !self.is_signed_in().await || playlist_id.starts_with("local_") {
            self.local_library
                .remove_track_from_playlist(&playlist_id, &video_id)
                .map_err(|e| e.to_string())?;
            self.notify_library_changed().await;
            return Ok(());
        }
        let svid = match set_video_id {
            Some(s) if !s.is_empty() => s,
            _ => {
                let page = self
                    .catalog
                    .playlist(&playlist_id)
                    .await
                    .map_err(|e| e.to_string())?;
                page.tracks
                    .into_iter()
                    .find(|t| t.video_id == video_id)
                    .and_then(|t| t.set_video_id)
                    .ok_or_else(|| "track cannot be removed from this playlist".to_string())?
            }
        };
        self.map_remote_err(
            self.catalog
                .remove_from_remote_playlist(&playlist_id, &svid, &video_id)
                .await,
        )
        .await?;
        Ok(())
    }
}

fn same_item_id(a: &str, b: &str) -> bool {
    a == b || a.strip_prefix("VL").unwrap_or(a) == b.strip_prefix("VL").unwrap_or(b)
}

fn has_complete_session_cookies(cookie_header: &str) -> bool {
    if sapisid_from(cookie_header).is_none() {
        return false;
    }
    cookie_header.split(';').any(|part| {
        let Some((k, v)) = part.trim().split_once('=') else {
            return false;
        };
        !v.trim().is_empty()
            && matches!(k.trim(), "SID" | "__Secure-1PSID" | "__Secure-3PSID")
    })
}

fn is_youtube_return_url(url: &Url) -> bool {
    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    if !matches!(
        host.as_str(),
        "youtube.com" | "www.youtube.com" | "m.youtube.com" | "music.youtube.com"
    ) {
        return false;
    }
    !url.path().starts_with("/signin")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn youtube_return_url_skips_google_and_signin_handoff() {
        assert!(!is_youtube_return_url(
            &Url::parse("https://accounts.google.com/ServiceLogin?ltmpl=music").unwrap()
        ));
        assert!(!is_youtube_return_url(
            &Url::parse("https://accounts.youtube.com/accounts/SetSID?continue=https://music.youtube.com/").unwrap()
        ));
        assert!(!is_youtube_return_url(
            &Url::parse("https://www.youtube.com/signin?action_handle_signin=true").unwrap()
        ));
        assert!(is_youtube_return_url(&Url::parse("https://music.youtube.com/").unwrap()));
        assert!(is_youtube_return_url(&Url::parse("https://m.youtube.com/").unwrap()));
    }

    #[test]
    fn session_cookies_require_sapisid_and_sid() {
        assert!(!has_complete_session_cookies("SAPISID=abc"));
        assert!(!has_complete_session_cookies("SID=xyz"));
        assert!(has_complete_session_cookies("SAPISID=abc; SID=xyz"));
        assert!(has_complete_session_cookies("__Secure-3PAPISID=abc; __Secure-3PSID=xyz"));
    }

    #[test]
    fn same_item_id_normalizes_vl_prefix() {
        assert!(same_item_id("VLPL123", "PL123"));
        assert!(same_item_id("MPREb_1", "MPREb_1"));
        assert!(!same_item_id("PL123", "PL456"));
    }
}
