use serde::{Deserialize, Serialize};

pub(super) const RELEASES_LIST_URL: &str =
    "https://api.github.com/repos/Drakaniia/Spotibai/releases?per_page=30";
pub(super) const RELEASES_PAGE_URL: &str = "https://github.com/Drakaniia/Spotibai/releases";
const TAG_PREFIX: &str = "spotify-v";
const REPO_URL_PREFIX: &str = "https://github.com/Drakaniia/Spotibai/";
const RELEASE_PATH_PREFIX: &str = "/Drakaniia/Spotibai/releases/download/";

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
pub(super) struct GithubRelease {
    pub(super) tag_name: Option<String>,
    pub(super) body: Option<String>,
    pub(super) html_url: Option<String>,
    #[serde(default)]
    pub(super) draft: bool,
    #[serde(default)]
    pub(super) prerelease: bool,
    #[serde(default)]
    pub(super) assets: Vec<GithubAsset>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct GithubAsset {
    pub(super) name: Option<String>,
    pub(super) browser_download_url: Option<String>,
    pub(super) digest: Option<String>,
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
    let clean = raw
        .strip_prefix("sha256:")
        .or_else(|| raw.strip_prefix("SHA256:"))
        .unwrap_or(raw)
        .to_ascii_lowercase();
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

pub(super) fn pick_windows_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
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

pub(super) fn pick_android_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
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

pub(super) fn strip_spotify_tag(tag: &str) -> Option<&str> {
    let trimmed = tag.trim();
    if trimmed.len() <= TAG_PREFIX.len() {
        return None;
    }
    let (prefix, rest) = trimmed.split_at(TAG_PREFIX.len());
    prefix.eq_ignore_ascii_case(TAG_PREFIX).then_some(rest)
}

pub(super) fn find_latest_spotify_release(releases: &[GithubRelease]) -> Option<&GithubRelease> {
    releases.iter().find(|r| {
        !r.draft
            && !r.prerelease
            && r.tag_name
                .as_deref()
                .and_then(strip_spotify_tag)
                .is_some()
    })
}

pub(super) fn find_compatible_release(
    release: &GithubRelease,
    current_version: &str,
) -> Option<PendingRelease> {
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
        notes: release
            .body
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned),
        page_url,
        asset_name,
        asset_url,
        expected_sha256: parse_sha256_digest(asset.digest.as_deref()),
    })
}

pub(super) fn sanitize_asset_filename(name: &str, expected_ext: &str) -> String {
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
