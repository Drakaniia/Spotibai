# Spotibai Feature Porting Plan

This roadmap tracks porting features from OpenTune (`reference/Opentune`) and ShadeTube (`reference/ShadeTube`) into Spotibai (`crates/spotibai-core`, `apps/app`, and `plugins/`).

## Locked Scope & Architecture Decisions

- **Target platforms:** Cross-platform Tauri 2 application (Android and Desktop: Windows, macOS, Linux).
- **Audio engine:** Shared Rust PCM audio engine on Desktop (decoding, DSP, EQ, AutoEq, crossfade, AutoMix, silence trim, FFT visualizer); Android retains Media3 / ExoPlayer extended via `AudioProcessor` and `PlaybackParameters`.
- **Music sources:** YouTube Music (existing) + Local music folders (with tag and cover editor).
- **Explicitly deferred / out of scope:** Companion platform apps (Android TV, Wear OS, Android Auto, browser extension), hardware-exclusive outputs (USB DAC, WASAPI exclusive), live Spotify OAuth/sync, Subsonic/Navidrome, external backup/lossless audio add-ons, and UI localization (i18n).

---

## Wave 1 — Finish Half-Ported Core Modules (Current)

Ships the three Rust modules already started in `crates/spotibai-core/src/` end-to-end across core, Tauri backend, and Svelte 5 UI.

### 1A. Listening Stats, Replay, Wrapped & Streaks

- **Core (`crates/spotibai-core/src/stats/`):** Export `stats` in `lib.rs`; complete `recorder.rs` (30s listen threshold, skip live radio), `replay.rs` (Weekly/Monthly/Yearly/Lifetime rankings, member since), `streaks.rs` (day streak, new artists, artist hour milestones), and `wrapped.rs` (clock personality, 24-hour distribution, 12-month history, busiest day, longest streak, on-repeat track).
- **Storage (`crates/spotibai-core/src/library/mod.rs`):** Migration v7 adding `listened_ms`, `completed`, and `context` columns to `play_history` plus query methods returning `Vec<PlayRecord>`.
- **Backend (`apps/app/src-tauri/src/`):** Wire `ListenRecorder` into `PlaybackController` so actual listened duration and completion are persisted; expose `stats_get_replay`, `stats_get_wrapped`, and `stats_get_badges` commands.
- **UI (`apps/app/src/`):** Add `/stats` route (Replay ranges, Wrapped summary cards, 24-hour & monthly charts, streak badges) and navigation link in Sidebar/Library.

### 1B. Casting (Chromecast & DLNA)

- **Core (`crates/spotibai-core/src/cast/`):** Export `cast` in `lib.rs`; keep existing `frames.rs` (CASTV2 protobuf codec) and add:
  - `discovery.rs`: LAN mDNS query (`_googlecast._tcp.local`) and SSDP M-SEARCH (`urn:schemas-upnp-org:device:MediaRenderer:1`) + UPnP XML description parser.
  - `chromecast.rs`: CASTV2 TLS client (`tokio-rustls`, accepting self-signed device certs), Default Media Receiver launch, LOAD/PLAY/PAUSE/SEEK/SET_VOLUME/STOP, heartbeat, and media status tracking.
  - `dlna.rs`: UPnP AVTransport + RenderingControl SOAP client with DIDL-Lite metadata and status polling.
  - `server.rs`: Ephemeral local HTTP range-serving audio proxy (forwards local files or remote YouTube/radio URLs with required headers so LAN renderers can play and seek).
- **Backend (`apps/app/src-tauri/src/cast.rs`, `playback.rs`, `lib.rs`):** `CastController` implementing `OutputRoute`, hooked into `PlaybackController` to mirror/route playback while muting local audio; commands for scan, connect, disconnect, volume, and live `cast-state` events.
- **UI (`apps/app/src/`):** Cast state store and Cast device picker sheet accessible from PlayerSheet and PlayerBar, showing active cast target and remote volume control.

### 1C. Song Recognition ("Name that song")

- **Core (`crates/spotibai-core/src/recognize/`):** Export `recognize` in `lib.rs`; keep existing `resample.rs` and `signature.rs`; add `shazam.rs` (Shazam discovery v5 signature lookup + JSON parser) and helper to fingerprint arbitrary sample-rate PCM into a Shazam signature.
- **Backend (`apps/app/src-tauri/src/`):** Command `recognize_audio(samples, sample_rate)` that resamples, fingerprints, queries Shazam, persists recent recognitions in SQLite (or local history), and optionally searches YouTube Music for the matched track.
- **UI (`apps/app/src/`):** `/recognize` route (linked from Search & Sidebar) capturing microphone audio via Web Audio API (`getUserMedia`), streaming/accumulating ~6s chunks, running recognition, and displaying matched track with one-click Play / Open in Spotibai plus recent recognition history.

---

## Wave 2 — Desktop Rust PCM Audio Engine, DSP & Local Music

- **Desktop Native Audio Engine (`crates/spotibai-audio/`):** `symphonia` decoder + `cpal` output + ring buffer replacing `HTMLAudioElement` on desktop, exposing uniform `plugins/player` transport events.
- **DSP Pipeline (Desktop Rust + Android Media3 bridge):**
  - 10/15-band Graphic Equalizer + presets + Space3D
  - AutoEq headphone database + ParametricEQ / Equalizer APO file import + per-output profiles
  - Loudness normalization (EBU R128 / replaygain)
  - Pitch-preserving playback speed control
  - Smart Crossfade & AutoMix (beat/tempo/phrase transitions, silence trimming)
  - Podcast Voice Boost & Silence Trim
  - Real-time FFT Visualizer (Spectrum, Ring, Wave, Aurora)
- **Local Music Library:** Folder scanner (MP3, FLAC, M4A/ALAC, AAC, WAV), SQLite index, folder browser, batch metadata tag & cover art editor (`lofty`).
- **Desktop System Audio Loopback:** Add loopback capture option to Wave 1's Song Recognition.

---

## Wave 3 — Daily-Driver Playback, Filters, Imports & Desktop Shell

- **Playback & Queue Utilities:** Sleep Timer, SponsorBlock segment skipping, Multiple Named Queues, Private Session (incognito), Hold-to-Preview (20s).
- **Content Controls:** Blocklist (songs/artists), Snooze (30 days), AI-artist filter, Skip Explicit toggle.
- **Import / Export & Links:** Paste Link / Deep Links (YouTube, Spotify, MusicBrainz), Playlist Export/Import (M3U8, CSV, XSPF, YouTube URLs), History Import (Spotify ZIP, Last.fm, ListenBrainz, YTM history).
- **Desktop Shell UX:** Command Palette (`Ctrl+K`), customizable shortcuts & global hotkeys, Drag & Drop (songs & folders), System Tray, Start on Boot, desktop track notifications.

---

## Wave 4 — External Integrations, Remote & Network

- **Scrobbling & Presence:** Last.fm, ListenBrainz, Discord Rich Presence (optional, private-session aware).
- **LAN Phone / Web Remote:** Embedded HTTP + WebSocket remote server with QR pairing for controlling playback, volume, queue, and search from any browser on the LAN.
- **Proxy:** HTTP / SOCKS5 proxy configuration (with auth) applied across InnerTube/HTTP clients + Test Connection action.

---

## Wave 5 — Lyrics Power-Tools & Visual Customization

- **Lyrics:** Additional providers (KuGou, NetEase, LyricsPlus, Paxsenix, SimpMusic, YouTube Captions, local `.lrc`), Romanization & Translation, Timing Nudge + Tap-to-Sync + LRCLIB publish, Search by Lyric, Wrong-lyrics picker, Shareable Lyric/Playlist/Replay cards.
- **Visuals:** 7 Player Layouts (Full Cover, Vinyl, Cassette, Halo, Landscape, etc.), Theme Studio (presets, custom fonts, corner radius, export/import, UI scale 80–150%, compact rows), Home shelf reordering/hiding & Speed Dial.

---

## Wave 6 — Video Mode & Discovery / DJ Depth

- **Video Mode:** Official music video aligned to playback audio, embedded in Now Playing and optional always-on-top floating window, plus looping canvas artwork.
- **Discovery & DJ Tools:** Smart / Rule-based playlists, Daily Mixes / Daylist / Made For You, BPM & Musical Key (Camelot) detection + Smart Reorder, Custom Radio Builder, Blend (taste-match shared playlist), Song Credits / Genius Facts / YouTube Comments, Artist Concerts & Upcoming Releases, Podcast Chapters / Transcripts / RSS & OPML import, Audiobooks.
