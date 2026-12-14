# Third-Party Notices

Spotibai is licensed under the GNU General Public License v3.0 or later (see [LICENSE](LICENSE)).
It adapts code, algorithms, and design tokens from GPL-3.0 upstream projects and uses open-source
fonts, icons, and libraries under their respective licences.

## GPL-3.0 Upstream Derivations

- **OpenTune** (GPL-3.0): Catalog structure, home shelf layout, queue timeline/builder, lyrics
  parsers (LRC/TTML/background vocals/instrumental gaps/source ordering), artist credit splitting,
  artwork color/mesh extraction, lyric playhead clock, audio spectrum/onset wave analysis
  (`AudioLevels.kt` / `PlayerParts.kt`), and visual tokens/motion timings. Modified
  and ported to Rust, Kotlin, and Svelte 5 for Spotibai (2026-12-14). OpenTune branding, logos, URLs,
  Cloudflare Workers, analytics endpoints, and SponsorBlock integrations are not included.
- **BitChord** (<https://github.com/kushagrasinghx/BitChord>, GPL-3.0): Upstream origin of the
  InnerTube client, response parsers, PoToken glue, and web player architecture adapted via
  OpenTune.
- **InnerTubeX** (<https://github.com/MetrolistGroup/innertubex>, GPL-3.0): `VISIONOS` client
  parameters and stream resolution patterns.
- **NewPipeExtractor** (<https://github.com/TeamNewPipe/NewPipeExtractor>, GPL-3.0): BotGuard
  PoToken minting design.
- **Echo Music** (<https://github.com/EchoMusicApp/Echo-Music>, GPL-3.0): Motion spring and mini
  player glow concepts carried via OpenTune's motion tokens.

## Fonts & Icons

- **Outfit** (<https://github.com/Outfitio/Outfit-Fonts>): SIL Open Font License 1.1. The complete
  licence text is bundled at [static/fonts/OFL.txt](static/fonts/OFL.txt).
- **Material Symbols / Material Icons**: Apache License 2.0 (SVG icon paths in
  [src/lib/components/Icon.svelte](src/lib/components/Icon.svelte)).
- **Spotify logo**: Spotify AB trademark from the [Spotify Newsroom](https://newsroom.spotify.com/media-kit/logo-and-brand-assets/).
  Used to identify Spotify as the source of the connected library.

## Platform & Runtime Libraries

- **Tauri 2** (MIT / Apache-2.0): Mobile and desktop application runtime and plugin system.
- **AndroidX Media3 / ExoPlayer** (Apache-2.0): Android background audio playback, `MediaSession`,
  and LRU audio stream caching (`plugins/player`).
- **AndroidX Security / Keystore** (Apache-2.0): Encrypted session storage (`plugins/secure-store`).
- **Svelte 5, SvelteKit & Tailwind CSS v4** (MIT): Reactive frontend UI and styling.
- **Rust crates** (`Cargo.lock`): `reqwest`, `serde`, `serde_json`, `tokio`, `rusqlite`, `regex`,
  `thiserror`, `sha1`, `base64`, `url`, and transitive dependencies under MIT / Apache-2.0 /
  BSD-3-Clause / ISC / Zlib licences.

## Excluded Data & Sources

- **SponsorBlock** data (CC BY-NC-SA 4.0) is intentionally excluded due to GPL-3.0 incompatibility.
- **ShadeTube** (BSD-4-Clause) was used as design inspiration only; no ShadeTube code is included.
