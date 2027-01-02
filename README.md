# Spotibai

A Tauri 2 + Svelte 5 music workspace containing two standalone apps powered by a shared Rust core (`crates/spotibai-core`):

- **Spotibai YTM** (`apps/red`) — YouTube Music player with a SvelteKit UI, local SQLite library, synced lyrics, native playback (`plugins/player`), OS secure storage (`plugins/secure-store`), and optional Spotify tools (`/spotify`).
- **Spotibai Spotify** (`apps/spoti-web`) — Locked-down Spotify Web Player wrapper using Tauri 2, Brave `adblock-rust`, injected Svelte 5 chrome, and a Rust download service.

## Downloads

Click any link below to download directly from [GitHub Releases](https://github.com/Drakaniia/Spotibai/releases):

### Spotibai YTM (`ytm-v0.27.0`)

| Platform                    | Direct Download                                                                                                                                                                                                                                      |
| --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Android (Universal APK)** | [Spotibai.YTM_0.27.0_universal.apk](https://github.com/Drakaniia/Spotibai/releases/download/ytm-v0.27.0/Spotibai.YTM_0.27.0_universal.apk)                                                                                                           |
| **Windows (Installer)**     | [NSIS Setup (`.exe`)](https://github.com/Drakaniia/Spotibai/releases/download/ytm-v0.27.0/Spotibai.YTM_0.27.0_x64-setup.exe) · [MSI (`.msi`)](https://github.com/Drakaniia/Spotibai/releases/download/ytm-v0.27.0/Spotibai.YTM_0.27.0_x64_en-US.msi) |

### Spotibai Spotify (`spotify-v0.27.0`)

| Platform                    | Direct Download                                                                                                                                                                                                                                                      |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Android (Universal APK)** | [Spotibai.Spotify_0.27.0_universal.apk](https://github.com/Drakaniia/Spotibai/releases/download/spotify-v0.27.0/Spotibai.Spotify_0.27.0_universal.apk)                                                                                                               |
| **Windows (Installer)**     | [NSIS Setup (`.exe`)](https://github.com/Drakaniia/Spotibai/releases/download/spotify-v0.27.0/Spotibai.Spotify_0.27.0_x64-setup.exe) · [MSI (`.msi`)](https://github.com/Drakaniia/Spotibai/releases/download/spotify-v0.27.0/Spotibai.Spotify_0.27.0_x64_en-US.msi) |

## Build from source

Requires [Rust](https://www.rust-lang.org/tools/install) (stable), [Node.js](https://nodejs.org/) 22+, `pnpm` (`pnpm@12.3.4`), and the [Tauri 2 prerequisites](https://v2.tauri.app/start/prerequisites/). Android builds also require the Android SDK, NDK (`27.0.12077973`), Java 17, and Android Rust targets.

```sh
# Install workspace dependencies
pnpm install --frozen-lockfile

# Spotibai YTM (default workspace target)
pnpm check
pnpm test
pnpm tauri dev
pnpm tauri build
pnpm tauri android build --apk

# Spotibai Spotify
pnpm spotify:check
pnpm spotify:build
pnpm --filter spotibai-spotify exec tauri build
pnpm --filter spotibai-spotify exec tauri android build --apk

# Shared Rust core tests
cargo test -p spotibai-core
```

**Where are credentials stored?**
Spotibai YTM stores session data in OS secure storage via `plugins/secure-store` and clears it on sign-out.

## Disclaimer

Spotibai is not affiliated with or endorsed by YouTube, Google, Spotify, or any artist or label. All trademarks, cover art, and recordings belong to their respective owners.

## License

Licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for details.
