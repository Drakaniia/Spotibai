mod adblock;
mod downloads;
mod platform;
mod policy;
mod updater;

use adblock::AdblockState;
use downloads::DownloadService;
use tauri::utils::config::Color;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use tauri::webview::NewWindowResponse;
use tauri::{Manager, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

const LOCKDOWN_JS: &str = include_str!("../assets/lockdown.js");
const DOWNLOADS_JS: &str = include_str!("../assets/downloads.js");

#[cfg(windows)]
const DESKTOP_CHROME_JS: &str = include_str!("../assets/desktop_chrome.js");

#[cfg(windows)]
pub(crate) fn sync_maximized(window: &WebviewWindow, maximized: bool) {
    let flag = if maximized { "true" } else { "false" };
    let _ = window.eval(format!(
        "window.__spotibaiSetMaximized && window.__spotibaiSetMaximized({flag});"
    ));
}

#[cfg(target_os = "android")]
const ANDROID_LOCKDOWN_JS: &str = r#"(() => {
  if (window.top !== window || window.location.hostname !== "open.spotify.com") return;
  if (window.__spotibaiAndroidInit) return;
  window.__spotibaiAndroidInit = true;
  const allowZoom = () => {
    let meta = document.querySelector('meta[name="viewport"]');
    if (!meta) {
      meta = document.createElement("meta");
      meta.name = "viewport";
      (document.head || document.documentElement).appendChild(meta);
    }
    const content = meta.getAttribute("content") || "width=device-width, initial-scale=1";
    const cleaned = content
      .split(",")
      .map((p) => p.trim())
      .filter((p) => p && !/^user-scalable\s*=/i.test(p) && !/^maximum-scale\s*=/i.test(p));
    cleaned.push("user-scalable=yes", "maximum-scale=5");
    meta.setAttribute("content", cleaned.join(", "));
  };
  const hideMobileUpsells = () => {
    const style = document.createElement("style");
    style.id = "spotibai-android-css";
    style.textContent = `
      [data-testid="open-in-app-button"],
      [data-testid="get-app-button"],
      [data-testid="mobile-banner"],
      a[href^="intent://"],
      a[href^="spotify://"] {
        display: none !important;
      }
    `;
    (document.head || document.documentElement)?.appendChild(style);
  };
  if (document.documentElement) {
    allowZoom();
    hideMobileUpsells();
  } else {
    document.addEventListener("DOMContentLoaded", () => { allowZoom(); hideMobileUpsells(); }, { once: true });
  }
})();"#;

/// Standard desktop Chromium UA so Android gets the full web player (not mobile upsell)
/// and Google OAuth avoids embedded-WebView rejections.
const DESKTOP_CHROME_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

fn inject_cosmetic_css(window: &WebviewWindow, state: &AdblockState, url: &str) {
    let css = state.cosmetic_css_for(url);
    if css.is_empty() {
        return;
    }
    if let Ok(encoded) = serde_json::to_string(&css) {
        let script = format!("window.__spotibaiInjectCss && window.__spotibaiInjectCss({encoded});");
        let _ = window.eval(script);
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }));
    }

    builder
        .setup(|app| {
            let app_data_dir = app.path().app_local_data_dir()?;
            let (adblock, needs_refresh) = AdblockState::load(&app_data_dir);
            #[cfg(target_os = "android")]
            platform::android_adblock::register(adblock.clone());
            let home_url: url::Url = policy::SPOTIFY_HOME_URL.parse()?;

            let mut win_builder = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(home_url))
                .title("Spotibai Spotify")
                .theme(Some(Theme::Dark))
                .background_color(Color(0, 0, 0, 255))
                .user_agent(DESKTOP_CHROME_UA)
                .initialization_script(LOCKDOWN_JS)
                .initialization_script(DOWNLOADS_JS)
                .on_navigation(|url| policy::is_allowed_top_level(url));

            #[cfg(target_os = "android")]
            {
                win_builder = win_builder.initialization_script(ANDROID_LOCKDOWN_JS);
            }

            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            {
                let profile_dir = app_data_dir.join("webview-profile");
                let app_handle = app.handle().clone();
                win_builder = win_builder
                    .inner_size(1280.0, 800.0)
                    .min_inner_size(400.0, 500.0)
                    .center()
                    .data_directory(profile_dir)
                    .on_new_window(move |url, _features| {
                        // Never allow secondary windows or popups; bounce allowed OAuth flows in-place.
                        if policy::is_allowed_top_level(&url) {
                            if let Some(main_win) = app_handle.get_webview_window("main") {
                                let _ = main_win.navigate(url);
                            }
                        }
                        NewWindowResponse::Deny
                    });
            }

            #[cfg(windows)]
            {
                win_builder = win_builder
                    .decorations(false)
                    .initialization_script(DESKTOP_CHROME_JS);
            }

            let adblock_on_load = adblock.clone();
            win_builder = win_builder.on_page_load(move |window, payload| {
                if payload.url().host_str() == Some("open.spotify.com") {
                    inject_cosmetic_css(&window, &adblock_on_load, payload.url().as_str());
                }
            });

            let window = win_builder.build()?;

            let downloads = DownloadService::init(&app_data_dir, window.clone())
                .map_err(|e| std::io::Error::other(e))?;

            #[cfg(target_os = "android")]
            platform::android_bridge::register(downloads.clone());

            #[cfg(windows)]
            {
                let win_evt = window.clone();
                let last_max = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
                    window.is_maximized().unwrap_or(false),
                ));
                window.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Resized(_)) {
                        let cur = win_evt.is_maximized().unwrap_or(false);
                        let prev = last_max.swap(cur, std::sync::atomic::Ordering::Relaxed);
                        if cur != prev {
                            sync_maximized(&win_evt, cur);
                        }
                    }
                });
                platform::windows::configure(&window, adblock.clone(), downloads.clone())?;
            }

            if needs_refresh {
                let adblock_bg = adblock.clone();
                let win_bg = window.clone();
                std::thread::spawn(move || {
                    match adblock_bg.refresh_from_upstream() {
                        Ok(()) => {
                            inject_cosmetic_css(&win_bg, &adblock_bg, policy::SPOTIFY_HOME_URL);
                        }
                        Err(err) => {
                            eprintln!("adblock filter refresh skipped: {err}");
                        }
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running spotibai-spotify");
}
