use serde::Serialize;
use serde_json::Value;
use spotibai_core::innertube::{
    AlbumDetail, InnertubeClient, ResolvedStream, SearchItem,
    potoken::{self, IntegrityToken, PoTokenPair},
    sapisid_from,
};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use url::Url;

const SIGN_IN_URL: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&passive=true&continue=https%3A%2F%2Fwww.youtube.com%2Fsignin%3Faction_handle_signin%3Dtrue%26next%3Dhttps%253A%252F%252Fmusic.youtube.com%252F";
const MUSIC_URL: &str = "https://music.youtube.com/";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CookieReport {
    webview_label: String,
    cookie_count: usize,
    cookie_names: Vec<String>,
    has_session: bool,
}

#[tauri::command]
async fn ensure_visitor_data(client: State<'_, InnertubeClient>) -> Result<Option<String>, String> {
    client
        .ensure_visitor_data(false)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_botguard_challenge(client: State<'_, InnertubeClient>) -> Result<Value, String> {
    potoken::fetch_challenge(client.http())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn generate_integrity_token(
    client: State<'_, InnertubeClient>,
    botguard_response: String,
) -> Result<IntegrityToken, String> {
    potoken::generate_integrity_token(client.http(), &botguard_response)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn ytm_search(
    client: State<'_, InnertubeClient>,
    query: String,
) -> Result<Vec<SearchItem>, String> {
    client.search(&query).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn ytm_album(
    client: State<'_, InnertubeClient>,
    browse_id: String,
) -> Result<AlbumDetail, String> {
    client.album(&browse_id).await.map_err(|e| e.to_string())
}

#[tauri::command]
async fn ytm_resolve_stream(
    client: State<'_, InnertubeClient>,
    video_id: String,
    po_token: Option<PoTokenPair>,
) -> Result<ResolvedStream, String> {
    client
        .resolve_stream(&video_id, po_token.as_ref())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn open_login_webview(app: AppHandle) -> Result<String, String> {
    if let Some(existing) = app.get_webview_window("login") {
        let _ = existing.close();
    }
    let url = Url::parse(SIGN_IN_URL).map_err(|e| e.to_string())?;
    let app_for_nav = app.clone();
    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(&app, "login", WebviewUrl::External(url))
        .on_navigation(move |nav_url| {
            let _ = app_for_nav.emit("spike://login-nav", nav_url.as_str().to_string());
            true
        });
    #[cfg(target_os = "android")]
    {
        builder = builder.activity_name("LoginActivity");
    }
    builder
        .build()
        .map_err(|e| format!("WebviewWindowBuilder::build failed: {e}"))?;
    Ok("opened login webview".into())
}

#[tauri::command]
async fn close_login_webview(app: AppHandle) -> Result<String, String> {
    if let Some(win) = app.get_webview_window("login") {
        win.close().map_err(|e| e.to_string())?;
        Ok("closed login webview".into())
    } else {
        Ok("no login webview open".into())
    }
}

#[tauri::command]
async fn read_ytm_cookies(
    app: AppHandle,
    client: State<'_, InnertubeClient>,
    label: Option<String>,
    url: Option<String>,
) -> Result<CookieReport, String> {
    let target_label = label.unwrap_or_else(|| {
        if app.get_webview_window("login").is_some() {
            "login".into()
        } else {
            "main".into()
        }
    });
    let wv = app
        .get_webview_window(&target_label)
        .ok_or_else(|| format!("webview '{target_label}' not found"))?;
    let target_url = Url::parse(url.as_deref().unwrap_or(MUSIC_URL)).map_err(|e| e.to_string())?;
    let cookies = wv
        .cookies_for_url(target_url)
        .map_err(|e| format!("cookies_for_url failed: {e}"))?;

    let cookie_names: Vec<String> = cookies.iter().map(|c| c.name().to_string()).collect();
    let header = cookies
        .iter()
        .map(|c| format!("{}={}", c.name(), c.value()))
        .collect::<Vec<_>>()
        .join("; ");
    let has_session = sapisid_from(&header).is_some();
    if has_session {
        client.set_cookie(Some(header)).await;
    }

    Ok(CookieReport {
        webview_label: target_label,
        cookie_count: cookies.len(),
        cookie_names,
        has_session,
    })
}

#[tauri::command]
async fn ytm_check_auth(client: State<'_, InnertubeClient>) -> Result<Value, String> {
    client.account_menu().await.map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(InnertubeClient::new())
        .plugin(tauri_plugin_spotibai_player::init())
        .invoke_handler(tauri::generate_handler![
            ensure_visitor_data,
            fetch_botguard_challenge,
            generate_integrity_token,
            ytm_search,
            ytm_album,
            ytm_resolve_stream,
            open_login_webview,
            close_login_webview,
            read_ytm_cookies,
            ytm_check_auth,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Spotibai M0 Spike");
}
