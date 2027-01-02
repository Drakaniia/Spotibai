use super::release::*;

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
