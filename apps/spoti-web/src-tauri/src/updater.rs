//! Self-updater for Spotibai Spotify (desktop + Android).
//! Fetches release metadata from GitHub over the locked-down native bridge so
//! `open.spotify.com` never gets Tauri IPC permissions or supplies download URLs.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::json;
use spotibai_core::util::Sha256Hasher;
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::io::AsyncWriteExt;

const RELEASES_LIST_URL: &str =
    "https://api.github.com/repos/Drakaniia/Spotibai/releases?per_page=30";
const RELEASES_PAGE_URL: &str = "https://github.com/Drakaniia/Spotibai/releases";
const TAG_PREFIX: &str = "spotify-v";
const REPO_URL_PREFIX: &str = "https://github.com/Drakaniia/Spotibai/";
const RELEASE_PATH_PREFIX: &str = "/Drakaniia/Spotibai/releases/download/";
#[cfg(target_os = "android")]
const NEEDS_INSTALL_PERMISSION: &str = "needs_install_permission";
const USER_AGENT: &str = "Spotibai-Spotify-Updater";

#[derive(Debug, Clone)]
pub struct PendingRelease {
    pub version: String,
    pub notes: Option<String>,
    pub page_url: String,
    pub asset_name: String,
    pub asset_url: String,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCheckResult {
    pub available: bool,
    pub current_version: String,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub page_url: String,
    pub asset_name: Option<String>,
    pub supported: bool,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
struct GithubAsset {
    name: Option<String>,
    browser_download_url: Option<String>,
    digest: Option<String>,
}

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

pub fn is_spotibai_github_url(raw: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path().starts_with("/Drakaniia/Spotibai/")
}

pub fn is_release_asset_url(raw: &str, expected_ext: &str) -> bool {
    let Ok(parsed) = url::Url::parse(raw) else {
        return false;
    };
    parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.path().starts_with(RELEASE_PATH_PREFIX)
        && parsed.path().to_ascii_lowercase().ends_with(expected_ext)
}

pub fn parse_sha256_digest(raw: Option<&str>) -> Option<String> {
    let raw = raw?.trim();
    let clean = raw.strip_prefix("sha256:").or_else(|| raw.strip_prefix("SHA256:")).unwrap_or(raw).to_ascii_lowercase();
    (clean.len() == 64 && clean.bytes().all(|b| b.is_ascii_hexdigit())).then_some(clean)
}

pub fn is_newer(candidate: &str, current: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split('-')
            .next()
            .unwrap_or("")
            .split('.')
            .map(|p| p.parse::<u64>().unwrap_or(0))
            .collect()
    };
    let a = parse(candidate);
    let b = parse(current);
    let len = a.len().max(b.len());
    for i in 0..len {
        let av = *a.get(i).unwrap_or(&0);
        let bv = *b.get(i).unwrap_or(&0);
        if av != bv {
            return av > bv;
        }
    }
    false
}

fn is_spoti_web_asset_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    if lower.contains("ytm") {
        return false;
    }
    lower.contains("spotify") || lower.contains("spoti-web") || lower.contains("spotiweb")
}

fn pick_windows_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let matching: Vec<&GithubAsset> = assets
        .iter()
        .filter(|a| {
            let name = a.name.as_deref().unwrap_or("");
            let url = a.browser_download_url.as_deref().unwrap_or("");
            is_spoti_web_asset_name(name) && !url.is_empty()
        })
        .collect();

    matching
        .iter()
        .copied()
        .find(|a| {
            let n = a.name.as_deref().unwrap_or("").to_ascii_lowercase();
            n.ends_with(".exe") && n.contains("setup")
        })
        .or_else(|| {
            matching
                .iter()
                .copied()
                .find(|a| a.name.as_deref().unwrap_or("").to_ascii_lowercase().ends_with(".msi"))
        })
        .or_else(|| {
            matching
                .iter()
                .copied()
                .find(|a| a.name.as_deref().unwrap_or("").to_ascii_lowercase().ends_with(".exe"))
        })
}

fn pick_android_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    let matching: Vec<&GithubAsset> = assets
        .iter()
        .filter(|a| {
            let name = a.name.as_deref().unwrap_or("");
            let url = a.browser_download_url.as_deref().unwrap_or("");
            is_spoti_web_asset_name(name)
                && name.to_ascii_lowercase().ends_with(".apk")
                && !url.is_empty()
        })
        .collect();

    matching
        .iter()
        .copied()
        .find(|a| a.name.as_deref().unwrap_or("").to_ascii_lowercase().contains("universal"))
        .or_else(|| matching.into_iter().next())
}

fn strip_spotify_tag(tag: &str) -> Option<&str> {
    let trimmed = tag.trim();
    if trimmed.len() <= TAG_PREFIX.len() {
        return None;
    }
    let (prefix, rest) = trimmed.split_at(TAG_PREFIX.len());
    prefix.eq_ignore_ascii_case(TAG_PREFIX).then_some(rest)
}

fn find_latest_spotify_release(releases: &[GithubRelease]) -> Option<&GithubRelease> {
    releases.iter().find(|r| {
        !r.draft
            && !r.prerelease
            && r.tag_name
                .as_deref()
                .and_then(strip_spotify_tag)
                .is_some()
    })
}

fn find_compatible_release(release: &GithubRelease, current_version: &str) -> Option<PendingRelease> {
    if release.draft || release.prerelease {
        return None;
    }
    let tag = release.tag_name.as_deref()?.trim();
    let version = strip_spotify_tag(tag)?.to_string();
    if version.is_empty() || !is_newer(&version, current_version) {
        return None;
    }

    let asset = if cfg!(target_os = "android") {
        pick_android_asset(&release.assets)
    } else {
        pick_windows_asset(&release.assets)
    }?;

    let asset_name = asset.name.clone()?;
    let asset_url = asset.browser_download_url.clone()?;
    let expected_ext = if cfg!(target_os = "android") {
        ".apk"
    } else if asset_name.to_ascii_lowercase().ends_with(".msi") {
        ".msi"
    } else {
        ".exe"
    };
    if !is_release_asset_url(&asset_url, expected_ext) {
        return None;
    }

    let page_url = release
        .html_url
        .as_deref()
        .filter(|u| is_spotibai_github_url(u))
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| format!("{REPO_URL_PREFIX}releases/tag/{TAG_PREFIX}{version}"));

    Some(PendingRelease {
        version,
        notes: release.body.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(ToOwned::to_owned),
        page_url,
        asset_name,
        asset_url,
        expected_sha256: parse_sha256_digest(asset.digest.as_deref()),
    })
}

fn sanitize_asset_filename(name: &str, expected_ext: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() || !trimmed.to_ascii_lowercase().ends_with(expected_ext) {
        format!("spotibai-spotify-update{expected_ext}")
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asset(name: &str, url: &str) -> GithubAsset {
        GithubAsset {
            name: Some(name.into()),
            browser_download_url: Some(url.into()),
            digest: Some(format!("sha256:{}", "a".repeat(64))),
        }
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.12.2", "0.12.1"));
        assert!(is_newer("v1.0.0", "0.99.9"));
        assert!(is_newer("0.2", "0.1.9"));
        assert!(is_newer("0.2.0-beta.1", "0.1.0"));
        assert!(!is_newer("0.12.1", "0.12.1"));
        assert!(!is_newer("0.12.0", "0.12.1"));
    }

    #[test]
    fn validates_urls_and_digests() {
        let hex = "a".repeat(64);
        assert_eq!(parse_sha256_digest(Some(&format!("sha256:{hex}"))), Some(hex.clone()));
        assert_eq!(parse_sha256_digest(Some(&hex)), Some(hex));
        assert_eq!(parse_sha256_digest(Some("sha256:short")), None);

        assert!(is_spotibai_github_url("https://github.com/Drakaniia/Spotibai/releases/tag/v0.2.0"));
        assert!(!is_spotibai_github_url("https://evil.com/Drakaniia/Spotibai/releases/tag/v0.2.0"));
        assert!(!is_spotibai_github_url("https://user:pass@github.com/Drakaniia/Spotibai/releases"));

        assert!(is_release_asset_url(
            "https://github.com/Drakaniia/Spotibai/releases/download/v0.2.0/Spotibai-Spotify_0.2.0_x64-setup.exe",
            ".exe"
        ));
        assert!(!is_release_asset_url(
            "https://github.com/Other/Repo/releases/download/v0.2.0/app.exe",
            ".exe"
        ));
    }

    #[test]
    fn picks_only_spoti_web_assets() {
        let base = "https://github.com/Drakaniia/Spotibai/releases/download/v0.2.0";
        let assets = vec![
            asset("Spotibai.YTM_0.2.0_x64-setup.exe", &format!("{base}/Spotibai.YTM_0.2.0_x64-setup.exe")),
            asset("spotibai-spotify.exe", &format!("{base}/spotibai-spotify.exe")),
            asset("Spotibai.Spotify_0.2.0_x64_en-US.msi", &format!("{base}/Spotibai.Spotify_0.2.0_x64_en-US.msi")),
            asset("Spotibai.Spotify_0.2.0_x64-setup.exe", &format!("{base}/Spotibai.Spotify_0.2.0_x64-setup.exe")),
            asset("spotibai-ytm-universal.apk", &format!("{base}/spotibai-ytm-universal.apk")),
            asset("spoti-web-arm64.apk", &format!("{base}/spoti-web-arm64.apk")),
            asset("spoti-web-universal.apk", &format!("{base}/spoti-web-universal.apk")),
        ];
        assert_eq!(
            pick_windows_asset(&assets).and_then(|a| a.name.as_deref()),
            Some("Spotibai.Spotify_0.2.0_x64-setup.exe")
        );
        assert_eq!(
            pick_android_asset(&assets).and_then(|a| a.name.as_deref()),
            Some("spoti-web-universal.apk")
        );

        let ytm_only = vec![
            asset("Spotibai.YTM_0.2.0_x64-setup.exe", &format!("{base}/Spotibai.YTM_0.2.0_x64-setup.exe")),
            asset("app-universal-release.apk", &format!("{base}/app-universal-release.apk")),
        ];
        assert!(pick_windows_asset(&ytm_only).is_none());
        assert!(pick_android_asset(&ytm_only).is_none());
    }

    #[test]
    fn filters_spotify_release_tags() {
        let base = "https://github.com/Drakaniia/Spotibai/releases/download/spotify-v0.2.0";
        let releases = vec![
            GithubRelease {
                tag_name: Some("ytm-v9.0.0".into()),
                body: None,
                html_url: None,
                draft: false,
                prerelease: false,
                assets: vec![asset("Spotibai.YTM_9.0.0_universal.apk", &format!("{base}/Spotibai.YTM_9.0.0_universal.apk"))],
            },
            GithubRelease {
                tag_name: Some("spotify-v0.3.0".into()),
                body: None,
                html_url: None,
                draft: true,
                prerelease: false,
                assets: vec![],
            },
            GithubRelease {
                tag_name: Some("spotify-v0.2.0".into()),
                body: None,
                html_url: None,
                draft: false,
                prerelease: false,
                assets: vec![
                    asset("Spotibai.Spotify_0.2.0_x64-setup.exe", &format!("{base}/Spotibai.Spotify_0.2.0_x64-setup.exe")),
                    asset("Spotibai.Spotify_0.2.0_universal.apk", &format!("{base}/Spotibai.Spotify_0.2.0_universal.apk")),
                ],
            },
        ];
        let picked = find_latest_spotify_release(&releases).unwrap();
        assert_eq!(picked.tag_name.as_deref(), Some("spotify-v0.2.0"));
        assert_eq!(strip_spotify_tag("spotify-v0.2.0"), Some("0.2.0"));
        assert_eq!(strip_spotify_tag("ytm-v0.2.0"), None);
        assert_eq!(strip_spotify_tag("v0.2.0"), None);
        assert_eq!(
            find_compatible_release(picked, "0.1.0").map(|r| r.version),
            Some("0.2.0".into())
        );
    }
}
