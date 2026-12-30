use url::Url;

pub const SPOTIFY_HOME_URL: &str = "https://open.spotify.com/";

/// Hosts allowed for top-level page navigation (HTTPS only).
pub const ALLOWED_TOP_LEVEL_HOSTS: &[&str] = &[
    "open.spotify.com",
    "accounts.spotify.com",
    "login5.spotify.com",
    "challenge.spotify.com",
    "accounts.google.com",
    "accounts.youtube.com",
    "appleid.apple.com",
];

/// Returns true if a top-level navigation or OAuth popup redirect should be allowed.
pub fn is_allowed_top_level(url: &Url) -> bool {
    if url.scheme() == "about" && url.as_str() == "about:blank" {
        return true;
    }
    if url.scheme() != "https" {
        return false;
    }
    match url.host_str() {
        Some(host) => {
            let lower = host.to_ascii_lowercase();
            ALLOWED_TOP_LEVEL_HOSTS.iter().any(|allowed| lower == *allowed)
        }
        None => false,
    }
}

/// Core playback, DRM, and login subresources that generic adblock filters must never break.
pub fn is_core_bypass(raw_url: &str, resource_type: &str) -> bool {
    let Ok(url) = Url::parse(raw_url) else {
        return false;
    };

    // Never block top-level document loads to allowed player/login hosts.
    if resource_type == "document" && is_allowed_top_level(&url) {
        return true;
    }

    if url.scheme() != "https" {
        return false;
    }

    let Some(host) = url.host_str() else {
        return false;
    };
    let host = host.to_ascii_lowercase();
    let path = url.path().to_ascii_lowercase();

    // Never block Widevine license, playback, or melody sync calls on spclient.
    if host.ends_with("spclient.spotify.com") || host == "spclient.wg.spotify.com" {
        if path.starts_with("/widevine-license/")
            || path.starts_with("/melody/")
            || path.starts_with("/playback/")
            || path.starts_with("/track-playback/")
            || path.starts_with("/storage-resolve/")
            || path.starts_with("/connect-state/")
        {
            return true;
        }
    }

    // Never block encrypted MSE audio segments (fetched via XHR/fetch) from Spotify audio CDNs.
    // Unencrypted HTML5 <audio>/<video> (`media`) requests on these hosts are ad audio and must
    // still be evaluated by the adblock engine.
    if resource_type != "media" {
        if host.starts_with("audio-") && host.ends_with(".spotifycdn.com") {
            return true;
        }
        if host.starts_with("audio-") && host.ends_with(".scdn.co") {
            return true;
        }
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Url {
        Url::parse(s).unwrap()
    }

    #[test]
    fn allows_spotify_player_and_auth_hosts() {
        assert!(is_allowed_top_level(&u("https://open.spotify.com/")));
        assert!(is_allowed_top_level(&u("https://open.spotify.com/search/test")));
        assert!(is_allowed_top_level(&u("https://accounts.spotify.com/en/login")));
        assert!(is_allowed_top_level(&u("https://login5.spotify.com/v3/login")));
        assert!(is_allowed_top_level(&u("https://challenge.spotify.com/")));
        assert!(is_allowed_top_level(&u("https://accounts.google.com/o/oauth2/v2/auth")));
        assert!(is_allowed_top_level(&u("https://accounts.youtube.com/accounts/SetSID")));
        assert!(is_allowed_top_level(&u("https://appleid.apple.com/auth/authorize")));
        assert!(is_allowed_top_level(&u("https://OPEN.SPOTIFY.COM/playlist/123")));
        assert!(is_allowed_top_level(&u("about:blank")));
    }

    #[test]
    fn denies_external_lookalike_and_insecure_urls() {
        assert!(!is_allowed_top_level(&u("http://open.spotify.com/")));
        assert!(!is_allowed_top_level(&u("https://open.spotify.com.evil.com/")));
        assert!(!is_allowed_top_level(&u("https://evilopen.spotify.com/")));
        assert!(!is_allowed_top_level(&u("https://www.google.com/search?q=hi")));
        assert!(!is_allowed_top_level(&u("https://www.spotify.com/us/premium/")));
        assert!(!is_allowed_top_level(&u("https://support.spotify.com/")));
        assert!(!is_allowed_top_level(&u("spotify:track:4uLU6hMCjMI75M1A2tKUQC")));
        assert!(!is_allowed_top_level(&u("file:///C:/Windows/System32/drivers/etc/hosts")));
        assert!(!is_allowed_top_level(&u("javascript:alert(1)")));
        assert!(!is_allowed_top_level(&u("data:text/html,hi")));
    }

    #[test]
    fn bypasses_drm_audio_and_allowed_documents_but_not_ads() {
        assert!(is_core_bypass("https://open.spotify.com/", "document"));
        assert!(is_core_bypass("https://accounts.spotify.com/login", "document"));
        assert!(is_core_bypass(
            "https://spclient.wg.spotify.com/widevine-license/v1/audio/license",
            "xmlhttprequest"
        ));
        assert!(is_core_bypass(
            "https://audio-ak.spotifycdn.com/audio/abc123",
            "xmlhttprequest"
        ));
        assert!(!is_core_bypass(
            "https://audio-ak.spotifycdn.com/audio/abc123",
            "media"
        ));
        assert!(!is_core_bypass(
            "https://gae2-spclient.spotify.com/ads/v2/config",
            "xmlhttprequest"
        ));
        assert!(!is_core_bypass(
            "https://spclient.wg.spotify.com/ad-logic/state/config",
            "xmlhttprequest"
        ));
        assert!(!is_core_bypass(
            "https://adeventtracker.spotify.com/v1/event",
            "xmlhttprequest"
        ));
        assert!(!is_core_bypass(
            "https://securepubads.g.doubleclick.net/gampad/ads",
            "script"
        ));
    }
}
