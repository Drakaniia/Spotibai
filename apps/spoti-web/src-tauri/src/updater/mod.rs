//! Self-updater for Spotibai Spotify (desktop + Android).
//! Fetches release metadata from GitHub over the locked-down native bridge so
//! `open.spotify.com` never gets Tauri IPC permissions or supplies download URLs.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::json;
use spotibai_core::util::Sha256Hasher;
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::io::AsyncWriteExt;

mod release;
#[cfg(test)]
mod tests;

pub use release::{is_release_asset_url, is_spotibai_github_url, PendingRelease, UpdateCheckResult};
use release::{
    find_compatible_release, find_latest_spotify_release, sanitize_asset_filename, GithubRelease,
    RELEASES_LIST_URL, RELEASES_PAGE_URL,
};

#[cfg(target_os = "android")]
const NEEDS_INSTALL_PERMISSION: &str = "needs_install_permission";
const USER_AGENT: &str = "Spotibai-Spotify-Updater";

pub struct UpdateService {
    pending: Mutex<Option<PendingRelease>>,
    busy: Mutex<bool>,
}

impl UpdateService {
    pub fn new() -> Self {
        Self {
            pending: Mutex::new(None),
            busy: Mutex::new(false),
        }
    }

    pub fn current_version(app: &AppHandle) -> String {
        app.package_info().version.to_string()
    }

    pub fn is_supported() -> bool {
        cfg!(any(target_os = "windows", target_os = "android"))
    }

    pub async fn check(&self, app: &AppHandle) -> Result<UpdateCheckResult, String> {
        let current = Self::current_version(app);
        let supported = Self::is_supported();
        if !supported {
            return Ok(UpdateCheckResult {
                available: false,
                current_version: current,
                version: None,
                notes: None,
                page_url: RELEASES_PAGE_URL.to_string(),
                asset_name: None,
                supported: false,
            });
        }

        let client = build_http_client(Duration::from_secs(20))?;
        let resp = client
            .get(RELEASES_LIST_URL)
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", USER_AGENT)
            .send()
            .await
            .map_err(|e| format!("Update check failed: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Update check failed (HTTP {})", resp.status()));
        }
        let releases: Vec<GithubRelease> = resp
            .json()
            .await
            .map_err(|e| format!("Invalid update response: {e}"))?;

        let latest_spotify = find_latest_spotify_release(&releases);
        let pending = latest_spotify.and_then(|rel| find_compatible_release(rel, &current));
        let result = match &pending {
            Some(rel) => UpdateCheckResult {
                available: true,
                current_version: current,
                version: Some(rel.version.clone()),
                notes: rel.notes.clone(),
                page_url: rel.page_url.clone(),
                asset_name: Some(rel.asset_name.clone()),
                supported: true,
            },
            None => UpdateCheckResult {
                available: false,
                current_version: current,
                version: None,
                notes: None,
                page_url: latest_spotify
                    .and_then(|rel| rel.html_url.as_deref())
                    .filter(|u| is_spotibai_github_url(u))
                    .unwrap_or(RELEASES_PAGE_URL)
                    .to_string(),
                asset_name: None,
                supported: true,
            },
        };

        if let Ok(mut slot) = self.pending.lock() {
            *slot = pending;
        }
        Ok(result)
    }

    pub async fn install(&self, app: &AppHandle, window: &WebviewWindow) -> Result<String, String> {
        if !Self::is_supported() {
            return Err("Open the release page to install updates on this platform.".into());
        }
        {
            let mut busy = self.busy.lock().map_err(|_| "updater lock error".to_string())?;
            if *busy {
                return Err("An update is already in progress.".into());
            }
            *busy = true;
        }
        let result = self.install_inner(app, window).await;
        if let Ok(mut busy) = self.busy.lock() {
            *busy = false;
        }
        result
    }

    async fn install_inner(&self, app: &AppHandle, window: &WebviewWindow) -> Result<String, String> {
        let release = self
            .pending
            .lock()
            .map_err(|_| "updater lock error".to_string())?
            .clone()
            .ok_or_else(|| "No update available. Check for updates first.".to_string())?;

        let expected_ext = if cfg!(target_os = "android") {
            ".apk"
        } else if release.asset_name.to_ascii_lowercase().ends_with(".msi") {
            ".msi"
        } else {
            ".exe"
        };
        if !is_release_asset_url(&release.asset_url, expected_ext) {
            return Err("Update URL is not a Spotibai release asset.".into());
        }

        let dir = app
            .path()
            .cache_dir()
            .or_else(|_| app.path().app_local_data_dir())
            .map_err(|e| e.to_string())?
            .join("updates");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| format!("Failed to prepare update directory: {e}"))?;

        let file_name = if cfg!(target_os = "android") {
            "update.apk".to_string()
        } else {
            sanitize_asset_filename(&release.asset_name, expected_ext)
        };
        let path = dir.join(&file_name);
        let temp_path = dir.join(format!("{file_name}.part"));

        emit_progress(window, 0, "downloading");
        download_and_verify(
            &release.asset_url,
            release.expected_sha256.as_deref(),
            &temp_path,
            &path,
            window,
        )
        .await?;
        emit_progress(window, 100, "installing");

        launch_installer(app, &path, &release.asset_name)
    }
}

pub fn open_release_url(raw_url: &str) -> Result<(), String> {
    if !is_spotibai_github_url(raw_url) {
        return Err("Refusing to open non-Spotibai URL.".into());
    }
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", raw_url])
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
        return Ok(());
    }
    #[cfg(target_os = "android")]
    {
        return crate::platform::android_installer::open_url(raw_url);
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        let _ = raw_url;
        Err("Opening external URLs is not supported on this platform.".into())
    }
}

fn launch_installer(app: &AppHandle, path: &PathBuf, asset_name: &str) -> Result<String, String> {
    #[cfg(target_os = "windows")]
    {
        let lower = asset_name.to_ascii_lowercase();
        let mut cmd = if lower.ends_with(".msi") {
            let mut c = std::process::Command::new("msiexec");
            c.arg("/i").arg(path).arg("/passive");
            c
        } else if lower.contains("setup") {
            let mut c = std::process::Command::new(path);
            c.args(["/P", "/R"]);
            c
        } else {
            let mut c = std::process::Command::new("explorer");
            c.arg(format!("/select,{}", path.to_string_lossy()));
            c.spawn()
                .map_err(|e| format!("Failed to reveal downloaded update: {e}"))?;
            return Ok("revealed".into());
        };

        cmd.spawn()
            .map_err(|e| format!("Failed to launch installer: {e}"))?;

        let app_exit = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(350));
            app_exit.exit(0);
        });
        return Ok("installing".into());
    }
    #[cfg(target_os = "android")]
    {
        let _ = (app, asset_name);
        let outcome = crate::platform::android_installer::install_apk(&path.to_string_lossy())?;
        if outcome == NEEDS_INSTALL_PERMISSION {
            return Err(NEEDS_INSTALL_PERMISSION.into());
        }
        return Ok("ready".into());
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        let _ = (app, path, asset_name);
        Err("Installing updates is not supported on this platform.".into())
    }
}

async fn download_and_verify(
    url: &str,
    expected_sha256: Option<&str>,
    temp_path: &PathBuf,
    final_path: &PathBuf,
    window: &WebviewWindow,
) -> Result<(), String> {
    let client = build_http_client(Duration::from_secs(180))?;
    let mut resp = client
        .get(url)
        .header("User-Agent", USER_AGENT)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Download failed: {e}"))?;

    let total = resp.content_length().filter(|t| *t > 0);
    let mut file = tokio::fs::File::create(temp_path)
        .await
        .map_err(|e| format!("Failed to create temp update file: {e}"))?;
    let mut hasher = Sha256Hasher::new();
    let (mut received, mut last_pct) = (0u64, 0u64);

    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| format!("Download interrupted: {e}"))?
    {
        hasher.update(&chunk);
        file.write_all(&chunk)
            .await
            .map_err(|e| format!("Failed to write update file: {e}"))?;
        received += chunk.len() as u64;
        if let Some(total) = total {
            let pct = (received.saturating_mul(100) / total).min(100);
            if pct != last_pct {
                last_pct = pct;
                emit_progress(window, pct, "downloading");
            }
        }
    }

    file.flush()
        .await
        .map_err(|e| format!("Failed to flush update file: {e}"))?;
    drop(file);

    if let Some(expected) = expected_sha256 {
        let actual = hasher.finalize_hex();
        if actual != expected {
            let _ = tokio::fs::remove_file(temp_path).await;
            return Err("Update integrity check failed (SHA-256 mismatch).".into());
        }
    }

    tokio::fs::rename(temp_path, final_path)
        .await
        .map_err(|e| format!("Failed to finalize update file: {e}"))?;
    Ok(())
}

fn emit_progress(window: &WebviewWindow, progress: u64, status: &str) {
    let payload = json!({
        "type": "update_progress",
        "progress": progress,
        "status": status,
    });
    if let Ok(encoded) = serde_json::to_string(&payload) {
        let script = format!(
            "window.__spotibaiDownloadsEvent && window.__spotibaiDownloadsEvent({encoded});"
        );
        let _ = window.eval(script);
    }
}

fn build_http_client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(12))
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 || !trusted_host(attempt.url()) {
                attempt.stop()
            } else {
                attempt.follow()
            }
        }))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))
}

fn trusted_host(url: &url::Url) -> bool {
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
