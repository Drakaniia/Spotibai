# Spotibai

Spotibai combines a custom music library with Spotify's embedded player. Paste a Spotify link to open a track, album, artist, playlist, episode or show. Use the embedded play control to start audio.

## Listening

- Bookmark music on this device. Guest bookmarks and each signed-in account have separate lists. This session lists items opened since the last sign-in or restart.
- Set a sleep timer for 15, 30 or 60 minutes. It closes the embed or requests a pause on the selected Connect device. Keep the app open. A suspended device can delay the timer.
- Sign in with Spotify to search, browse albums and recent plays, manage liked tracks, create private playlists, rename playlists and edit tracks in owned playlists. Access depends on Spotify's permissions for the app and account.
- Devices lists Spotify Connect targets. Transfers and playback commands require eligible accounts. Queue shows the Spotify Connect queue, separate from the embed. Spotibai never chooses a fallback track.

Spotify controls playback availability, previews and advertising. The authorization flow grants Web API access and does not sign the embedded player into a browser session. Spotify Free cannot guarantee full tracks or ad-free music. Offline audio, custom equalization and synchronized lyrics are unavailable in this player.

## Sign-in setup

The native builds use Spotify authorization code flow with PKCE. Set `SPOTIBAI_SPOTIFY_CLIENT_ID` in the environment or root `.env` before building. A client secret is unnecessary. Register the desktop loopback redirect `http://127.0.0.1:8888/spotify/callback` and Android redirect `https://drakaniia.github.io/Spotibai/spotify-callback.html` in your Spotify app. Set SPOTIBAI_SPOTIFY_DESKTOP_REDIRECT_URI to match an existing registered loopback address. PKCE allows a temporary port if the configured port is busy. Android needs the hosted callback page to forward the response to `com.spotibai.app://spotify/callback`. Add your account to the Spotify development app's user list where required.

## Build

Use the workspace pnpm version, Rust and the Tauri 2 prerequisites for your platform. Android builds also require the Android SDK and NDK.

```sh
pnpm install --frozen-lockfile
pnpm check
pnpm tauri build --debug --no-bundle
pnpm tauri android build --debug --apk --target aarch64
```

The original Spotibai screens live in `apps/app/src/routes`. The Spotify tools are under `/spotify`. Desktop sign-in supports a custom loopback URI in **Spotify redirect settings**. Tauri starts in `apps/app/src-tauri/src/player.rs`. Browser development supports pasted links and local bookmarks. Sign-in requires a native build.

<details>
<summary>Archived documentation for the previous player</summary>

<div align="center">

<img src="docs/assets/logo.png" width="96" alt="Spotibai logo" />

# Spotibai

**A mobile-first YouTube Music catalogue player — no ads, no account required, built with Tauri 2, SvelteKit, and Rust.**<br/>
Inspired by [OpenTune](https://github.com/justshivv/Opentune) and [ShadeTube](https://github.com/shadesofdeath/ShadeTube).

[![Release](https://img.shields.io/github/v/release/Drakaniia/Spotibai?style=flat-square&color=1DB954&labelColor=0B0E11)](https://github.com/Drakaniia/Spotibai/releases/latest)
[![Platform](https://img.shields.io/badge/Android-APK-1DB954?style=flat-square&logo=android&logoColor=white&labelColor=0B0E11)](#-download)
[![Desktop](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-CI%20Builds-1DB954?style=flat-square&labelColor=0B0E11)](#-download)
[![Tauri 2](https://img.shields.io/badge/Tauri-2-1DB954?style=flat-square&logo=tauri&logoColor=white&labelColor=0B0E11)](https://v2.tauri.app/)
[![License](https://img.shields.io/badge/license-GPL--3.0-1DB954?style=flat-square&labelColor=0B0E11)](LICENSE)

[**Download**](https://github.com/Drakaniia/Spotibai/releases/latest) ·
[Features](#-features) ·
[Screenshots](#-screenshots) ·
[Build from source](#-build-from-source) ·
[Roadmap](#-roadmap) ·
[FAQ](#-faq)

<br/>

<p align="center">
  <img src="docs/assets/home.jpg" alt="Spotibai Home screen with Quick picks and New releases" width="23%" />
  &nbsp;
  <img src="docs/assets/player.jpg" alt="Spotibai Now Playing screen with artwork-reactive gradient" width="23%" />
  &nbsp;
  <img src="docs/assets/lyrics.jpg" alt="Spotibai Synced Lyrics view with word-by-word highlight" width="23%" />
  &nbsp;
  <img src="docs/assets/explore.jpg" alt="Spotibai Explore screen with Moods and Genres" width="23%" />
</p>

</div>

---

Spotibai is a mobile-first YouTube Music player powered by a shared Rust core (`spotibai-core`), a Svelte 5 / SvelteKit UI, and native playback plugins (Media3 / ExoPlayer on Android, AVPlayer on iOS). Browse and play anonymously out of the box, or optionally sign in with your Google account to access your YouTube Music library.

## Features

- **YouTube Music catalogue** — Home shelves and quick picks, Explore (new releases, charts, moods & genres), full Search with local recent history, plus dedicated Album, Artist, and Playlist views.
- **Native playback & queue** — Rust-managed playback queue driving native audio (`Media3 / ExoPlayer` on Android, `AVPlayer` on iOS) with background playback, lock-screen / media controls, shuffle, repeat, and a 100 MB on-device stream cache.
- **Synced lyrics** — Line-by-line and word-by-word (`LRC` / `TTML`) synced lyrics with customizable source priority, large-text mode, and local lyrics caching.
- **Local & remote library** — Browse your on-device SQLite library anonymously (songs, albums, artists, playlists) or sign in via Google WebView to switch to your YouTube Music library.
- **Spotify playlist import** — Choose the Playlist JSON files from your Spotify account data export in **Library**. Save a matched playlist on this device or in YouTube Music. To update it, open the playlist, choose **Refresh from Spotify export**, and review the changes before applying them.
- **Appearance & theming** — Pure black OLED mode, dynamic colors extracted from album artwork, custom accent color picker, Light / Dark / Automatic page tones, Liquid Glass dock on supported WebViews, and reduced-motion support.
- **Private by default** — No telemetry, no ads, and no Spotibai account. Session cookies are stored in OS secure storage (Android Keystore / iOS Keychain) and wiped on sign-out.
- **Rust core + Svelte 5 UI** — InnerTube client, catalog mappers, queue engine, lyrics parser, and SQLite persistence live in `crates/spotibai-core` for fast, native performance.

## Screenshots

| | |
|---|---|
| ![Home](docs/assets/home.jpg) | ![Now Playing](docs/assets/player.jpg) |
| **Home** — quick picks, mood chips, and new releases | **Now Playing** — artwork-reactive gradient, queue, and controls |
| ![Synced Lyrics](docs/assets/lyrics.jpg) | ![Explore](docs/assets/explore.jpg) |
| **Synced Lyrics** — word-by-word highlight and source switcher | **Explore** — new releases, charts, and moods & genres |

## Download

Pre-built artifacts are published on [GitHub Releases](https://github.com/Drakaniia/Spotibai/releases/latest):

| Platform | Artifact | Notes |
|---|---|---|
| **Android** (primary) | `.apk` | Unsigned unless built with release keystore; allow install from unknown sources. |
| **Windows / macOS / Linux** | Desktop installers & bundles | Built in CI via Tauri (`tauri-action`); desktop is currently a dev/preview target with auto-updater support. |

## Build from source

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) (stable) + Cargo
- [Node.js](https://nodejs.org/) 22+ and `npm`
- For Android builds: Android SDK & NDK (`27.0.12077973`), Java 17 (`temurin`), and Android Rust targets (`aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`)

### Commands

```bash
# Install frontend dependencies
npm install

# Run UI + TypeScript checks and unit tests
npm run check
npm test

# Run pure-Rust core tests
cargo test -p spotibai-core

# Start desktop dev app
npm run tauri dev

# Build Android APK
npm run tauri android build
```

See [docs/SPEC.md](docs/SPEC.md) for architecture details and [docs/ROADMAP.md](docs/ROADMAP.md) for milestone tracking.

### Enable Spotify account linking

Spotibai can connect a Spotify account alongside YouTube Music. In **Settings → Connected services**, select **Connect Spotify**. Open **Spotify library** from Library to browse playlists, Liked Songs, and saved albums. Track links open in Spotify.

For tagged GitHub builds, add the public Spotify Web API client ID as `SPOTIBAI_SPOTIFY_CLIENT_ID` under **Settings → Secrets and variables → Actions → Variables** in the repository. The OAuth PKCE flow uses this client ID. Spotify sign-in stays unavailable in builds without a client ID.

Register the following redirect URIs in the Spotify developer dashboard.

- Desktop uses `http://127.0.0.1:8888/spotify/callback` with an explicit port.
- Android and iOS use `https://drakaniia.github.io/Spotibai/spotify-callback.html`. Deploy the website before enabling this redirect. To use your own HTTPS host, serve both `spotify-callback` files from `apps/website/static` together and set `SPOTIBAI_SPOTIFY_MOBILE_REDIRECT_URI` to the registered HTML URL.

Development Mode limits access to up to five allowlisted Spotify accounts and requires the app owner to have Premium. A public release needs Spotify’s Extended Quota approval. Confirm the app name and the YouTube Music integration with Spotify before enabling a public release. [Quota modes](https://developer.spotify.com/documentation/web-api/concepts/quota-modes) · [Developer Policy](https://developer.spotify.com/policy)

## Roadmap

Planned for Phase 2:
- iOS build verification and packaging
- Offline downloads
- Podcasts, radio, and Listen Together
- Full desktop release support

## FAQ

**Do I need a Google or YouTube Music account?**
No. Spotibai works anonymously by default using a local SQLite library. Sign in under **Settings** only if you want your remote YouTube Music library and personalized Home shelves.

**Where is my session stored?**
When you sign in, your session cookie is stored in OS secure storage (`Android Keystore` / `iOS Keychain` via `plugins/secure-store`) and removed when you sign out.

**How do I clear cached data?**
Open **Settings → Playback & Storage** to clear cached lyrics, recent searches, or local play history on your device.

## Disclaimer

The screenshots showcase sample albums, artists, and tracks for demonstration purposes. Cover art, names, and recordings belong to their respective owners. Spotibai is not affiliated with or endorsed by YouTube, Google, Spotify, or any artist or label.

## License

Spotibai is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for details.

</details>
