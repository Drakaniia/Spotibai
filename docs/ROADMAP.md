# Spotibai Roadmap

See `SPEC.md` for decisions. Each milestone has a single acceptance check. A milestone is
done when its check passes on an Android emulator or device.

## M0 — Spikes (de-risk before building)

1. `innertube/`: a minimal Rust port of OpenTune's Kotlin client does YTM search, album and
   stream URL resolution on Android, with a PoToken minted in the Tauri webview.
2. Tauri 2 Android: a second webview completes Google sign-in and Rust reads the
   YT Music session cookie via `cookies_for_url`.
3. `plugins/player` (Kotlin): Media3 plays a resolved URL and keeps playing with the screen
   locked.
4. rust-anything: OpenTune TS originals install (`pnpm install --ignore-scripts`) and
   `record` runs on one unit (`lib/artistCredits.ts`), plus one Kotlin unit from `core/`.

**Done when:** all four work, or the spec is amended with the fallback for each one that fails.

## M1 — Scaffold + shell

- Cargo workspace, SvelteKit static app, Tauri 2 Android target.
- Theme tokens from `Theme.kt`. Bottom nav, top bar, mini player, full-player sheet with
  mock data.

**Done when:** the shell matches screenshot layout and motion on the emulator.

## M2 — Rust core catalog + library

- `catalog/`: Home, Explore, Search, Album, Artist, Playlist via `innertube/` (ported from OpenTune's Kotlin client).
- rust-anything ports: queue, lyrics parse/providers, artist credits, mappers. All gated.
- Local SQLite library, recent searches.

**Done when:** every v1 screen shows real data, and every ported unit passes `gate`.

## M3 — Playback

- Rust queue drives `plugins/player`. Media session, notification, lock screen,
  Bluetooth controls.
- Stream re-resolve on expiry. Media3 cache.
- Swift AVPlayer plugin written (unverified).

**Done when:** an album plays end to end in the background with working lock-screen
controls.

## M4 — Sign-in + remote library

- `/login` flow, `plugins/secure-store` (Kotlin + Swift), sign-out wipe.
- Signed-in Library tab and personalised Home.

**Done when:** sign in → see own YT Music library → like a song → it appears on
music.youtube.com → sign out → local library returns and no cookie remains on device.

## M5 — Lyrics, settings, polish, release

- Synced lyrics pane, settings screens, accessibility pass.
- Side-by-side visual acceptance against all 6 screenshots.
- Signed release APK with GPL source and notices.

**Done when:** a release APK installs on a clean device and passes the end-to-end check in
SPEC §10.

## Phase 2

- iOS build and verification (Mac or GitHub Actions macOS runner, Apple Developer account).
- Offline downloads.
- Podcasts tab, radio, Listen Together.
- Implemented Spotify playlist import and export-based refresh with on-device and YouTube Music destinations.
- Desktop as a shipped product.
