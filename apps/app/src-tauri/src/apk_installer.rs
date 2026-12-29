//! Android self-update: Kotlin `InstallerPlugin` is called from Rust only, so the webview gets no
//! direct plugin ACL permission. App command `apk_download_and_install` handles the download.

#[cfg(target_os = "android")]
use tauri::{AppHandle, Emitter, Manager, Runtime, plugin::{Builder, PluginHandle, TauriPlugin}};
#[cfg(target_os = "android")]
use tokio::io::AsyncWriteExt;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.spotibai.app";
#[cfg(target_os = "android")]
const PROGRESS_EVENT: &str = "apk-installer://progress";
/// Only this project's release assets may be installed.
#[cfg(target_os = "android")]
const RELEASE_PATH_PREFIX: &str = "/Drakaniia/Spotibai/releases/download/";

#[cfg(target_os = "android")]
struct Installer<R: Runtime>(PluginHandle<R>);

#[cfg(target_os = "android")]
#[derive(serde::Serialize)]
struct InstallRequest {
    path: String,
}

#[cfg(target_os = "android")]
fn trusted_host(url: &reqwest::Url) -> bool {
    url.scheme() == "https"
        && matches!(
            url.host_str(),
            Some(
                "github.com"
                    | "objects.githubusercontent.com"
                    | "release-assets.githubusercontent.com"
            )
        )
}

#[cfg(target_os = "android")]
fn is_release_asset_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path().starts_with(RELEASE_PATH_PREFIX)
        && parsed.path().ends_with(".apk")
}

#[cfg(target_os = "android")]
pub async fn download_and_install<R: Runtime>(
    app: AppHandle<R>,
    url: String,
    expected_sha256: Option<String>,
) -> Result<(), String> {
    if !is_release_asset_url(&url) {
        return Err("update url is not a Spotibai release asset".into());
    }
    let expected_hex = match expected_sha256 {
        Some(raw) => {
            let clean = raw
                .trim()
                .strip_prefix("sha256:")
                .unwrap_or(raw.trim())
                .to_ascii_lowercase();
            if clean.len() != 64 || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("update SHA-256 digest is invalid".into());
            }
            Some(clean)
        }
        None => None,
    };
    let dir = app
        .path()
        .cache_dir()
        .map_err(|e| e.to_string())?
        .join("updates");
    tokio::fs::create_dir_all(&dir).await.map_err(|e| e.to_string())?;
    let path = dir.join("update.apk");
    let temp_path = dir.join("update.apk.part");

    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(std::time::Duration::from_secs(180))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !trusted_host(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| format!("download failed: {e}"))?;

    let mut resp = client
        .get(&url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("download failed: {e}"))?;
    let total = resp.content_length().filter(|t| *t > 0);
    let mut file = tokio::fs::File::create(&temp_path).await.map_err(|e| e.to_string())?;
    let mut hasher = spotibai_core::util::Sha256Hasher::new();
    let (mut received, mut last_pct) = (0u64, 0u64);
    while let Some(chunk) = resp.chunk().await.map_err(|e| format!("download failed: {e}"))? {
        hasher.update(&chunk);
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        received += chunk.len() as u64;
        if let Some(total) = total {
            let pct = (received * 100 / total).min(100);
            if pct != last_pct {
                last_pct = pct;
                let _ = app.emit(PROGRESS_EVENT, pct);
            }
        }
    }
    file.flush().await.map_err(|e| e.to_string())?;
    drop(file);
    if let Some(expected) = expected_hex {
        let actual = hasher.finalize_hex();
        if actual != expected {
            let _ = tokio::fs::remove_file(&temp_path).await;
            return Err("update integrity check failed (SHA-256 mismatch)".into());
        }
    }
    tokio::fs::rename(&temp_path, &path).await.map_err(|e| e.to_string())?;
    let _ = app.emit(PROGRESS_EVENT, 100u64);

    let _: serde_json::Value = app
        .state::<Installer<R>>()
        .0
        .run_mobile_plugin_async(
            "install",
            InstallRequest {
                path: path.to_string_lossy().into_owned(),
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(not(target_os = "android"))]
pub async fn download_and_install<R: tauri::Runtime>(
    _app: tauri::AppHandle<R>,
    _url: String,
    _expected_sha256: Option<String>,
) -> Result<(), String> {
    Err("APK updates require Android.".into())
}

#[cfg(target_os = "android")]
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("apk-installer")
        .setup(|app, api| {
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "InstallerPlugin")?;
            app.manage(Installer(handle));
            Ok(())
        })
        .build()
}
