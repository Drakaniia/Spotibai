# Spotibai — Product & Technical Spec

Status: draft v1 · 2026-12-05 · License: GPL-3.0

Spotibai is a mobile YouTube Music catalogue player. It is a close visual clone of the
OpenTune Android app, rebuilt as a Tauri 2 app: a SvelteKit UI on top of a Rust core.
It derives from OpenTune (`reference/Opentune`, GPL-3.0).

## 1. Decisions (settled in design review)

| #       | Topic          | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| ------- | -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1      | Product        | YouTube Music catalogue player, OpenTune-style. Spotify import deferred.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Q2      | Shell          | Tauri 2: one Svelte UI, Rust core in-process, Android + iOS (+ desktop for dev).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Q3      | "Backend"      | The client data/playback layer moves to Rust. OpenTune's Cloudflare Workers (`services/lossless-addon`, `usage-api`) are **not** ported.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| Q4      | License        | GPL-3.0. Port OpenTune code freely. ShadeTube (BSD-4, advertising clause) is design reference only — copy no code.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| Q5/Q21  | YouTube client | Own Rust InnerTube client, hand-ported from OpenTune's Kotlin client (`core/src/main/java/com/opentune/data/innertube/`) + InnerTubeX's `VISIONOS` client (M0 showed `rust-anything` cannot bridge Kotlin `object`/`suspend`/Android-SDK units in `core/`; verified with Rust unit/fixture/live tests instead). PoToken is minted in the Tauri webview, as OpenTune does (`potoken/PoTokenWebView.kt`). `rustypipe` was rejected: no release since 0.11.4 (2025-04-23), open deciphering breakage (issue #75), no write APIs, Android build hurdles. `rust-anything` ports OpenTune's own TS logic, gated against the TS originals. |
| Q6      | Playback       | Native player plugin (Media3/ExoPlayer on Android, AVPlayer on iOS) driven by the Rust core. Rust owns queue and state.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| Q7      | UI stack       | SvelteKit (`adapter-static`, SPA) + Svelte 5 runes + Tailwind v4. No TanStack Query.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Q8      | UI scope       | Phased mobile screen set (see §4). Extension-only pages dropped.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Q9/Q17  | Platforms      | v1 ships Android (built, tested). iOS code is written in v1 but marked **unverified** until a Mac/CI build passes. Desktop is a dev target only.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| Q10/Q14 | Accounts       | Anonymous by default. Optional YouTube sign-in in v1 via Google login webview + cookie capture, cookie stored in OS secure storage.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| Q11     | Offline        | Downloads are phase 2. v1 streams, with Media3's built-in cache on Android.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Q12/Q16 | Look           | Close visual clone of OpenTune Android, rebranded by name. Ground truth: Compose theme source + 6 official phone screenshots.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| Q15     | Library        | Signed in: Library tab is the remote YT Music library (no merge). Signed out: local SQLite library. History and caches always local.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Q18     | Layout         | Cargo workspace split (§3).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| Q20     | Name           | Keep "Spotibai". Spotify trademark risk accepted knowingly (see §9).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| Q22     | Native plugins | Write our own `plugins/player` and `plugins/secure-store`. Existing `tauri-plugin-native-audio` and `tauri-plugin-keyring-store` (MIT/Apache) are reference implementations only.                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

## 2. Non-goals (v1)

- Browser extension, Discord presence, add-on verification, audio add-ons, debug page.
- Porting OpenTune's Cloudflare Workers or any usage analytics.
- Any ShadeTube code.
- Two-way merge of local and remote libraries.
- Desktop as a shipped product.
- Play Store / App Store distribution (see §9).

## 3. Repository layout

```
Spotibai/
  Cargo.toml                 # workspace: crates/*, src-tauri
  package.json               # SvelteKit app
  src/                       # SvelteKit UI
    routes/                  # pages (§4)
    lib/components/          # shell, cards, shelves, player parts
    lib/state/*.svelte.ts    # rune-based state, mirrors Rust events
    lib/ipc/                 # generated Tauri command bindings
    lib/theme/               # tokens extracted from OpenTune Theme.kt
  crates/spotibai-core/      # pure Rust logic, no Tauri dependency
    src/innertube/           # InnerTube client ported from OpenTune Kotlin core
    src/catalog/             # mappers, home shelves on top of innertube/
    src/queue/               # queue builder + timeline
    src/lyrics/              # providers, parse (LRC/TTML), model
    src/library/             # SQLite store (rusqlite), recent searches, history
    src/credits.rs           # artist credit splitting
  src-tauri/                 # Tauri app: commands, events, sign-in, wiring
  plugins/player/            # Tauri plugin: Kotlin (Media3) + Swift (AVPlayer)
  plugins/secure-store/      # Tauri plugin: Android Keystore / iOS Keychain
  rust/RULES.md              # rust-anything porting rules
  docs/SPEC.md, docs/ROADMAP.md
```

`spotibai-core` must build and test with plain `cargo test` on desktop. This is what the
rust-anything gate runs against.

## 4. UI scope

Reference: OpenTune Android `app/src/main/java/com/opentune/ui/` (`AppRoot.kt`,
`BottomChrome.kt`, `player/PlayerScreen.kt`, `player/PlayerParts.kt`, `LyricsView.kt`).
Web page logic to port from `reference/Opentune/web/app/src/pages/`.

### v1 screens

| Route                   | Source reference                                    | Notes                                                                           |
| ----------------------- | --------------------------------------------------- | ------------------------------------------------------------------------------- |
| `/` Home                | `HomePage.tsx`, `homeSections.ts`, Android `home/`  | Shelves, quick picks. Personalised when signed in.                              |
| `/explore`              | `BrowsePage.tsx`, `NewPage.tsx`, Android `explore/` | Moods, genres, new releases, charts.                                            |
| `/search`               | `SearchPage.tsx`, Android `search/`                 | Opened from top bar like OpenTune. Recent searches stored locally.              |
| `/library`              | `LibraryPage.tsx`, Android `library/`               | Local or remote per Q15. Songs, albums, artists, playlists.                     |
| `/album/[id]`           | `AlbumPage.tsx`                                     |                                                                                 |
| `/artist/[id]`          | `ArtistPage.tsx`                                    |                                                                                 |
| `/playlist/[id]`        | `PlaylistPage.tsx`                                  | Edit when signed in or local.                                                   |
| `/settings/*`           | `SettingsPage.tsx`, `AppearanceSettings.tsx`        | Account, appearance, lyrics sources, playback, about/licenses.                  |
| `/login`                | Android `account/LoginScreen.kt`                    | Second webview, see §6.                                                         |
| Player (layout overlay) | Android `player/*`                                  | Mini player above bottom nav, swipe up to full player, queue pane, lyrics pane. |

Bottom navigation in v1 is Home, Explore, Library, matching OpenTune's tabs. The Podcasts
tab is hidden until phase 2.

### Dropped

`ExtensionPage`, `DiscordPhoneSignIn`, `DiscordSettingsPage`, `AddonVerification`,
`AudioAddonsPage`, `SourceList`, `DebugPage`, `IntegrationSettings`, `ConnectSettingsPage`.

### Phase 2

Podcasts, radio, Listen Together, Spotify import (`SpotifyPage`, `SpotifyPlaylistPage`).

## 5. Rust core

### 5.1 IPC

- The UI calls Tauri commands. TS bindings are generated with `tauri-specta` so Rust and TS
  types cannot drift. Risk: `tauri-specta` v2 is pre-1.0. Fallback is hand-written
  bindings in `src/lib/ipc/`.
- The Rust core pushes state to the UI with events: `player://state`, `player://queue`,
  `auth://changed`, `library://changed`.
- The UI holds no source of truth for playback or library. It mirrors events into rune
  state.

### 5.2 Port map (OpenTune web/app/src → Rust)

| TS source                                                                                                           | Destination                | Method                                                                                                                  |
| ------------------------------------------------------------------------------------------------------------------- | -------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| OpenTune Kotlin `core/.../data/innertube/` + InnerTubeX `VISIONOS` client (requests, parsers, cipher, PoToken glue) | `innertube/`               | Hand-port in Rust (M0 fallback: Kotlin `core/` is blocked in `rust-anything`); verify with Rust unit/fixture/live tests |
| `data/music/api.ts`, `queries.ts`                                                                                   | `catalog/` on `innertube/` | Rewrite as calls into `innertube/`                                                                                      |
| `data/music/mappers.ts`, `types.ts`, `homeShelves.ts`                                                               | `catalog/`                 | rust-anything where logic is OpenTune's own; `innertube/` models replace youtubei.js shapes                             |
| `playback/queue/builder.ts`, `timeline.ts`                                                                          | `queue/`                   | rust-anything                                                                                                           |
| `lyrics/parse.ts`, `ttml.ts`, `model.ts`                                                                            | `lyrics/`                  | rust-anything                                                                                                           |
| `lyrics/providers.ts`, `http.ts`, `repository.ts`, `sources.ts`                                                     | `lyrics/`                  | rust-anything (network calls made from Rust, so no CORS)                                                                |
| `lib/artistCredits.ts`                                                                                              | `credits.rs`               | rust-anything                                                                                                           |
| `lib/recentSearches.ts`, `data/music/library.ts`                                                                    | `library/` (SQLite)        | Rewrite                                                                                                                 |
| `playback/historyReporting.ts`                                                                                      | `catalog/history.rs`       | rust-anything                                                                                                           |
| `playback/youtube/*` (engine, resolver, botguard, shaka)                                                            | —                          | Replaced by `innertube/` + native player                                                                                |
| `lib/artworkColor.ts`, `meshPalette.ts`, `lyrics/clock.ts`                                                          | stays TS in `src/lib/`     | UI concern, port to Svelte                                                                                              |
| `data/spotify/*`, `data/apple/*`, `data/match/trackMatcher.ts`                                                      | —                          | Phase 2 (trackMatcher is a rust-anything candidate then)                                                                |
| `playback/discordPresence.ts`                                                                                       | —                          | Dropped                                                                                                                 |

### 5.3 rust-anything workflow

- Per unit: `analyze → bridge → record → port → build → diff → shadow → gate`.
- A unit is "done" only when `gate` passes. No exceptions.
- Recording needs the TS originals runnable: `pnpm install --ignore-scripts` in
  `reference/Opentune/web` (third-party code, so no install scripts). Verified in M0 on
  `src/lib/artistCredits.ts` (300 cases, 100% coverage via `--from-tests -- pnpm.cmd exec vitest run ...` on Windows).
- **M0 Kotlin fallback:** `reference/Opentune/core` is not gated through `rust-anything`
  (mixed `.java`/`.kt` triggers Java detection with no `--lang` on `bridge`, `innertube/`
  uses Kotlin `object`/`suspend`/Ktor/Android SDK with 0 bridgeable exports, and `kotlinc`
  is absent). Kotlin-derived code (`innertube/`) is hand-ported in `crates/spotibai-core`
  and verified with Rust unit, fixture, and live integration tests.
- `rust-anything bridge` scaffolds a separate crate per unit. After `gate` passes, move the
  unit's `port.rs` into `crates/spotibai-core` and keep its recorded cases as tests there.
- User corrections to behaviour go into `rust/RULES.md` via the `rules` tool.

### 5.4 Library storage

- `rusqlite` with a schema for local likes, playlists, play history, recent searches and
  cached metadata.
- Migrations are versioned and forward-only. They run on startup in a transaction.
  A failed migration aborts startup and leaves the old DB untouched.

## 6. Sign-in (v1, optional)

Follows `reference/Opentune/app/src/main/java/com/opentune/ui/account/LoginScreen.kt`.

1. `/login` opens a second Tauri webview on
   `accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&...`.
2. When the webview lands back on `music.youtube.com` with a valid session cookie
   (`SAPISID` present), Rust reads the cookie with `Webview::cookies_for_url` (not
   `cookies()`, which always returns empty on Android) and closes the webview. Call it from
   an async command: sync calls deadlock on Windows.
3. The cookie is stored only in `plugins/secure-store` (Android Keystore-backed storage,
   iOS Keychain). It must never be written to plain files, SQLite, logs or crash reports.
4. Rust's `innertube/` client signs authenticated requests with the cookie (SAPISIDHASH),
   as OpenTune's Kotlin client does.
5. Sign-out deletes the stored cookie, clears the login webview's cookies, and switches
   Library back to local mode.
6. If no webview can be created, or Google blocks embedded sign-in, show a clear error.
   The app stays fully usable signed out.

Verified in M0 (Tauri 2.13.0 on Android 35 emulator):

- Opening a second webview on Android requires declaring a second `TauriActivity` subclass
  (e.g. `LoginActivity`) in `AndroidManifest.xml` and calling
  `WebviewWindowBuilder::activity_name("LoginActivity")` (unqualified class name; `tao`
  prepends the app package). Without `activity_name`, `build()` fails with
  `failed to create window`.
- `LoginActivity` loaded `accounts.google.com/ServiceLogin` cleanly and `Webview::cookies_for_url`
  read real cookies (`__Host-GAPS`) from Rust. Full credentialed sign-in (`SAPISID` capture)
  remains to be verified with a real account in M4; fallback stays native `CookieManager` /
  `WKHTTPCookieStore` if needed.

## 7. Playback

- `plugins/player` exposes `load(queue item, stream url)`, `play`, `pause`, `seek`,
  `stop` and emits position, buffering, ended and error events.
- Android: Media3 `MediaSessionService` for background playback, lock screen, notification
  and Bluetooth controls. Media3 `SimpleCache` gives the small v1 audio cache.
- iOS: AVPlayer + `MPNowPlayingInfoCenter` + `MPRemoteCommandCenter`, background audio
  mode. **Unverified in v1.**
- Rust resolves stream URLs just before playback and re-resolves on expiry (HTTP 403) or
  error, once, before skipping to the next track.
- Rust owns the queue (shuffle, repeat, up next). Media-session next/previous commands
  route back into Rust.

## 8. Visual clone

- Tokens come from `reference/Opentune/app/src/main/java/com/opentune/ui/theme/Theme.kt`
  and `ArtworkColors.kt`: colours, type scale, dp spacing, corner radii. They become
  Tailwind v4 `@theme` tokens in `src/lib/theme/`.
- Motion comes from `ui/PageMotion.kt`, `ui/components/Motion.kt` and
  `ui/player/EchoMotion.kt`: durations and easings mapped to Svelte transitions and CSS.
- Artwork-derived accent colour, as OpenTune does.
- Name, app icon and package ID are Spotibai's. No OpenTune name or logo in the app.
- Acceptance: side-by-side comparison against
  `reference/Opentune/fastlane/metadata/android/en-US/images/phoneScreenshots/1.jpg`–`6.jpg`
  on an Android emulator at the same resolution.
- Accessibility: every icon button has a label. Touch targets are at least 48dp. Text
  meets WCAG AA contrast against the tinted backgrounds.

## 9. Risks

- **YouTube changes** (PoToken, ciphers, InnerTube shapes) can break playback at any time.
  We own the `innertube/` client, so we must track OpenTune's Kotlin fixes and port them.
- **Name**: Spotify's developer branding rules ban names "similar to 'Spotify' in sound or
  spelling", and Spotify has opposed POTIFY (refused by the TTAB, 2022), Opstify and
  Syotify. Keeping "Spotibai" is an accepted risk. A forced rename would touch the package
  ID, icon and store listings.
- **Google may block embedded-webview sign-in.** Sign-in is optional, so the app degrades
  to signed-out mode.
- **Excluded data**: no SponsorBlock data (CC BY-NC-SA 4.0 is not GPL-compatible).
- **`tauri-specta`** is still `2.0.0-rc.29`. Fall back to hand-written bindings if it breaks.
- **iOS unverified**: there is no Mac or CI. iOS code may not compile until tested.
- **Distribution**: Play Store and App Store routinely reject YouTube-streaming apps.
  v1 ships as a GitHub release APK, like OpenTune. IzzyOnDroid or F-Droid are options
  later (F-Droid tags such apps "NonFreeNet").
- **GPL-3.0 obligations**: every distributed APK must come with matching source code and
  the license. Keep OpenTune's notices (`THIRD_PARTY_NOTICES.md`) and the Outfit font's
  `OFL.txt`. Mark modified files with a dated notice. Remove OpenTune's name, logo, URLs
  and usage endpoint.

## 10. Testing

- `crates/spotibai-core`: `cargo test`, plus rust-anything `gate` per ported unit.
- UI: Vitest for state modules in `src/lib/state/`.
- End-to-end on an Android emulator: search → play → background → lock-screen controls →
  lyrics, plus sign-in / sign-out.
- Visual acceptance per §8.
