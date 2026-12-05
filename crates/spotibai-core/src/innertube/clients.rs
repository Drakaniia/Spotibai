// Derived from OpenTune core/src/main/java/com/opentune/data/innertube/PlayerClient.kt (GPL-3.0).
// Modified 2026-12-05 for Spotibai.

use std::collections::BTreeMap;
use url::Url;

pub const MUSIC_ORIGIN: &str = "https://music.youtube.com";
pub const YOUTUBE_ORIGIN: &str = "https://www.youtube.com";
pub const MUSIC_BASE: &str = "https://music.youtube.com/youtubei/v1";
pub const YT_BASE: &str = "https://www.youtube.com/youtubei/v1";

pub const WEB_USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerClient {
    pub client_name: &'static str,
    pub client_version: &'static str,
    pub client_id: &'static str,
    pub user_agent: &'static str,
    pub os_name: Option<&'static str>,
    pub os_version: Option<&'static str>,
    pub device_make: Option<&'static str>,
    pub device_model: Option<&'static str>,
    pub android_sdk_version: Option<u32>,
    pub origin: Option<&'static str>,
    pub needs_signature_timestamp: bool,
}

impl PlayerClient {
    pub fn referer(&self) -> Option<String> {
        self.origin.map(|o| format!("{o}/"))
    }

    pub fn uses_music_host(&self) -> bool {
        self.origin == Some(MUSIC_ORIGIN)
    }

    pub fn api_base(&self) -> &'static str {
        if self.uses_music_host() {
            MUSIC_BASE
        } else {
            YT_BASE
        }
    }

    pub fn media_headers(&self) -> BTreeMap<String, String> {
        let mut h = BTreeMap::new();
        h.insert("User-Agent".into(), self.user_agent.into());
        if let Some(origin) = self.origin {
            h.insert("Origin".into(), origin.into());
            h.insert("Referer".into(), format!("{origin}/"));
        }
        h
    }

    pub fn for_stream_url(raw_url: &str) -> &'static PlayerClient {
        let Ok(parsed) = Url::parse(raw_url) else {
            return &IOS;
        };
        let mut c: Option<String> = None;
        let mut cver: Option<String> = None;
        for (k, v) in parsed.query_pairs() {
            if k == "c" {
                c = Some(v.to_ascii_uppercase());
            } else if k == "cver" {
                cver = Some(v.into_owned());
            }
        }
        match c.as_deref() {
            Some("VISIONOS") => &VISIONOS,
            Some(n) if n.starts_with("IOS") => {
                if cver.as_deref() == Some(IOS_RECENT.client_version) {
                    &IOS_RECENT
                } else {
                    &IOS
                }
            }
            Some("ANDROID_VR") => {
                if cver.as_deref() == Some(ANDROID_VR_LEGACY.client_version) {
                    &ANDROID_VR_LEGACY
                } else {
                    &ANDROID_VR
                }
            }
            Some("ANDROID_MUSIC") => &ANDROID_MUSIC,
            Some(n) if n.starts_with("ANDROID") => &ANDROID,
            Some(n) if n.starts_with("TVHTML5") => &TVHTML5,
            Some("WEB_REMIX") => &WEB_REMIX,
            Some(n) if n.starts_with("WEB") || n == "MWEB" => &WEB,
            _ => &IOS,
        }
    }
}

pub const ANDROID_MUSIC: PlayerClient = PlayerClient {
    client_name: "ANDROID_MUSIC",
    client_version: "8.39.42",
    client_id: "21",
    user_agent: "com.google.android.apps.youtube.music/8.39.42 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002) gzip",
    os_name: Some("Android"),
    os_version: Some("15"),
    device_make: Some("Google"),
    device_model: Some("Pixel 9 Pro"),
    android_sdk_version: Some(35),
    origin: None,
    needs_signature_timestamp: false,
};

pub const TVHTML5: PlayerClient = PlayerClient {
    client_name: "TVHTML5",
    client_version: "7.20260707.07.00",
    client_id: "7",
    user_agent: "Mozilla/5.0(SMART-TV; Linux; Tizen 4.0.0.2) AppleWebkit/605.1.15 (KHTML, like Gecko) SamsungBrowser/9.2 TV Safari/605.1.15",
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    origin: Some(YOUTUBE_ORIGIN),
    needs_signature_timestamp: false,
};

pub const ANDROID_VR: PlayerClient = PlayerClient {
    client_name: "ANDROID_VR",
    client_version: "1.65.10",
    client_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
    os_name: Some("Android"),
    os_version: Some("12L"),
    device_make: Some("Oculus"),
    device_model: Some("Quest 3"),
    android_sdk_version: Some(32),
    origin: None,
    needs_signature_timestamp: false,
};

pub const ANDROID_VR_LEGACY: PlayerClient = PlayerClient {
    client_name: "ANDROID_VR",
    client_version: "1.43.32",
    client_id: "28",
    user_agent: "com.google.android.apps.youtube.vr.oculus/1.43.32 (Linux; U; Android 12; en_US; Quest 3; Build/SQ3A.220605.009.A1; Cronet/107.0.5284.2)",
    os_name: Some("Android"),
    os_version: Some("12L"),
    device_make: Some("Oculus"),
    device_model: Some("Quest 3"),
    android_sdk_version: Some(32),
    origin: None,
    needs_signature_timestamp: false,
};

pub const IOS: PlayerClient = PlayerClient {
    client_name: "IOS",
    client_version: "21.26.4",
    client_id: "5",
    user_agent: "com.google.ios.youtube/21.26.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
    os_name: Some("iPhone"),
    os_version: Some("18.3.2.22D82"),
    device_make: Some("Apple"),
    device_model: Some("iPhone16,2"),
    android_sdk_version: None,
    origin: None,
    needs_signature_timestamp: false,
};

pub const IOS_RECENT: PlayerClient = PlayerClient {
    client_name: "IOS",
    client_version: "21.29.1",
    client_id: "5",
    user_agent: "com.google.ios.youtube/21.29.1 (iPhone16,2; U; CPU iOS 18_5 like Mac OS X;)",
    os_name: Some("iPhone"),
    os_version: Some("18.5.22F70"),
    device_make: Some("Apple"),
    device_model: Some("iPhone16,2"),
    android_sdk_version: None,
    origin: None,
    needs_signature_timestamp: false,
};

pub const ANDROID: PlayerClient = PlayerClient {
    client_name: "ANDROID",
    client_version: "21.26.364",
    client_id: "3",
    user_agent: "com.google.android.youtube/21.26.364 (Linux; U; Android 15; en_US; Pixel 9 Pro; Build/AP4A.250205.002; Cronet/132.0.6834.79) gzip",
    os_name: Some("Android"),
    os_version: Some("15"),
    device_make: Some("Google"),
    device_model: Some("Pixel 9 Pro"),
    android_sdk_version: Some(35),
    origin: None,
    needs_signature_timestamp: true,
};

pub const WEB_REMIX: PlayerClient = PlayerClient {
    client_name: "WEB_REMIX",
    client_version: "1.20260707.12.00",
    client_id: "67",
    user_agent: WEB_USER_AGENT,
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    origin: Some(MUSIC_ORIGIN),
    needs_signature_timestamp: true,
};

pub const WEB: PlayerClient = PlayerClient {
    client_name: "WEB",
    client_version: "2.20260708.00.00",
    client_id: "1",
    user_agent: WEB_USER_AGENT,
    os_name: None,
    os_version: None,
    device_make: None,
    device_model: None,
    android_sdk_version: None,
    origin: Some(YOUTUBE_ORIGIN),
    needs_signature_timestamp: false,
};

/// Apple Vision Pro YouTube client — leads OpenTune's InnerTubeX catalog.
/// Returns unciphered audio formats + HLS without cipher solving.
pub const VISIONOS: PlayerClient = PlayerClient {
    client_name: "VISIONOS",
    client_version: "0.1",
    client_id: "101",
    user_agent: "com.google.ios.youtube/19.29.1 (RealityDevice14,1; U; CPU OS 17_5 like Mac OS X;)",
    os_name: Some("visionOS"),
    os_version: Some("1.3.21O771"),
    device_make: Some("Apple"),
    device_model: Some("RealityDevice14,1"),
    android_sdk_version: None,
    origin: None,
    needs_signature_timestamp: false,
};

/// Unciphered-first client walk (InnerTubeX VISIONOS first, then OpenTune StreamResolver.CLIENTS).
pub const STREAM_CLIENTS: &[&PlayerClient] = &[
    &VISIONOS,
    &ANDROID_VR,
    &ANDROID_MUSIC,
    &TVHTML5,
    &ANDROID_VR_LEGACY,
    &IOS,
    &IOS_RECENT,
];
