// Mirrors `player://state` and `player://queue` from the Rust playback controller (SPEC §5.1).
// The UI holds no source of truth for playback or queue state.

import {
  fallbackAccentForId,
  measureArtworkTheme,
  themeFromColor,
  type ArtworkTheme,
} from "$lib/visual/artworkColor";
import {
  api,
  artistLine,
  type AudioInfo,
  type PlayerStateSnapshot,
  type PodcastEpisode,
  type QueueEntry,
  type QueueSnapshot,
  type RadioChip,
  type RadioStation,
  type RepeatMode,
  type Track,
} from "$lib/ipc";
import {
  setDesktopAudioEffects,
  startDesktopAudio,
} from "$lib/audio/desktopAudio";
import { warmPoToken } from "$lib/audio/potoken";
import { SPEED_PRESETS, settings, type SpeedPreset } from "./settings.svelte";

export class PlayerState {
  queueEntries = $state<QueueEntry[]>([]);
  currentTrack = $state<Track | null>(null);
  index = $state(-1);
  playing = $state(false);
  buffering = $state(false);
  positionMs = $state(0);
  durationMs = $state(0);
  sampledAtMs = $state(Number.NaN);
  discontinuity = $state(0);
  expanded = $state(false);
  sourceTitle = $state("");
  sourceHref = $state<string | null>(null);
  shuffle = $state(false);
  smartShuffle = $state(false);
  radioChips = $state<RadioChip[]>([]);
  repeat = $state<RepeatMode>("off");
  autoplay = $state(true);
  volume = $state(1);
  muted = $state(false);
  isPodcast = $state(false);
  live = $state(false);
  audioInfo = $state<AudioInfo | null>(null);
  error = $state<string | null>(null);
  #measuredTheme = $state<ArtworkTheme | null>(null);
  #measuredUrl = "";

  #initialized = false;
  #crossfadeHeld = false;

  get queue(): Track[] {
    return this.queueEntries.map((e) => e.track);
  }

  get track(): Track | null {
    return this.currentTrack;
  }

  get positionSec(): number {
    return this.positionMs / 1000;
  }

  get durationSec(): number {
    if (this.durationMs > 0) return this.durationMs / 1000;
    return this.currentTrack?.durationSec ?? 0;
  }

  get artistText(): string {
    return this.currentTrack
      ? artistLine(this.currentTrack.artists, "Unknown artist")
      : "";
  }

  get effectiveVolume(): number {
    return this.muted ? 0 : this.volume;
  }

  get audioBadge(): { label: string; lossless: boolean } | null {
    const info = this.audioInfo;
    if (!info) return null;
    const parts: string[] = [];
    if (info.codec) parts.push(info.codec);
    if (info.bitDepth && info.sampleRate) {
      const khz = Number((info.sampleRate / 1000).toFixed(1));
      parts.push(`${info.bitDepth}-bit/${khz} kHz`);
    } else {
      if (info.kbps) parts.push(`${info.kbps} kbps`);
      if (info.sampleRate) {
        const khz = Number((info.sampleRate / 1000).toFixed(1));
        parts.push(`${khz} kHz`);
      }
    }
    if (info.sourceLabel && info.sourceLabel !== "Stream") {
      parts.push(info.sourceLabel);
    }
    if (parts.length === 0) return null;
    return { label: parts.join(" · "), lossless: info.lossless };
  }

  get theme(): ArtworkTheme {
    if (!settings.artworkAccent) {
      return themeFromColor(settings.seedColor);
    }
    if (
      this.#measuredTheme &&
      this.currentTrack?.thumbnail === this.#measuredUrl
    ) {
      return this.#measuredTheme;
    }
    const fallback = this.currentTrack
      ? fallbackAccentForId(this.currentTrack.videoId)
      : settings.seedColor;
    return themeFromColor(fallback);
  }

  get accent(): string {
    return this.theme.accent;
  }

  get backdrop(): string {
    return this.theme.backdrop;
  }

  get miniGlow(): string {
    return this.theme.miniGlow;
  }

  async init() {
    if (this.#initialized) return;
    this.#initialized = true;
    try {
      await Promise.all([
        startDesktopAudio(),
        api.onPlayerState((snap) => this.applyState(snap)),
        api.onPlayerQueue((snap) => this.applyQueue(snap)),
      ]);
      const hydrated = await api.playerGetState();
      this.applyQueue(hydrated.queue);
      this.applyState(hydrated.state);
      if (hydrated.state.autoplay !== settings.autoplay) {
        void api.playerSetAutoplay(settings.autoplay).catch(() => {});
      }
      this.#syncCrossfade();
      this.#syncQueuePrefs();
      this.#syncAudioEffects();
      void warmPoToken();
    } catch (e) {
      this.#initialized = false;
      this.error = String(e);
    }
  }

  applyState(snap: PlayerStateSnapshot) {
    const prevId = this.currentTrack?.videoId ?? null;
    const nextId = snap.currentTrack?.videoId ?? null;
    if (prevId !== nextId) {
      this.discontinuity += 1;
      this.#refreshArtworkTheme(snap.currentTrack);
    }
    this.currentTrack = snap.currentTrack;
    this.index = snap.currentIndex ?? -1;
    this.playing = snap.playing;
    this.buffering = snap.buffering;
    this.positionMs = snap.positionMs;
    this.durationMs = snap.durationMs;
    this.sampledAtMs =
      typeof performance !== "undefined" ? performance.now() : Date.now();
    this.sourceTitle = snap.sourceTitle;
    this.sourceHref = snap.sourceHref ?? null;
    this.shuffle = snap.shuffle;
    this.smartShuffle = Boolean(snap.smartShuffle);
    if (Array.isArray(snap.radioChips)) {
      this.radioChips = snap.radioChips;
    }
    this.repeat = snap.repeat;
    if (typeof snap.autoplay === "boolean") {
      this.autoplay = snap.autoplay;
    }
    if (typeof snap.volume === "number" && Number.isFinite(snap.volume)) {
      this.volume = Math.min(1, Math.max(0, snap.volume));
    }
    if (typeof snap.muted === "boolean") {
      this.muted = snap.muted;
    }
    this.isPodcast = Boolean(snap.isPodcast);
    this.live = Boolean(snap.live);
    this.#syncAudioEffects();
    this.audioInfo = snap.audioInfo ?? null;
    this.error = snap.error;
  }

  applyQueue(snap: QueueSnapshot) {
    const prevId = this.currentTrack?.videoId ?? null;
    this.queueEntries = snap.entries;
    this.index = snap.currentIndex ?? -1;
    this.sourceTitle = snap.sourceTitle;
    this.sourceHref = snap.sourceHref ?? null;
    this.shuffle = snap.shuffle;
    if (typeof snap.smartShuffle === "boolean") {
      this.smartShuffle = snap.smartShuffle;
    }
    this.repeat = snap.repeat;
    if (snap.currentIndex !== null && snap.entries[snap.currentIndex]) {
      const next = snap.entries[snap.currentIndex]!.track;
      this.currentTrack = next;
      if (next.videoId !== prevId) {
        this.discontinuity += 1;
        this.#refreshArtworkTheme(next);
      }
    } else if (snap.entries.length === 0) {
      this.currentTrack = null;
      this.#measuredTheme = null;
      this.#measuredUrl = "";
    }
  }

  #refreshArtworkTheme(track: Track | null) {
    const url = track?.thumbnail ?? "";
    if (!url) {
      this.#measuredTheme = null;
      this.#measuredUrl = "";
      return;
    }
    if (url === this.#measuredUrl && this.#measuredTheme) return;
    this.#measuredUrl = url;
    const fallback = fallbackAccentForId(track!.videoId);
    void measureArtworkTheme(url, fallback)
      .then((theme) => {
        if (this.#measuredUrl === url) {
          this.#measuredTheme = theme;
        }
      })
      .catch(() => {
        // Keep fallback gradient when artwork cannot be sampled on canvas.
      });
  }

  toggle() {
    if (!this.currentTrack) return;
    void api.playerTogglePlay().catch((e) => (this.error = String(e)));
  }

  pause() {
    if (!this.playing) return;
    void api.playerPause().catch((e) => (this.error = String(e)));
  }

  resume() {
    if (!this.currentTrack || this.playing) return;
    void api.playerResume().catch((e) => (this.error = String(e)));
  }

  play(
    track: Track,
    list?: Track[],
    sourceTitle?: string,
    sourceHref?: string | null,
  ) {
    const title = sourceTitle ?? track.album?.name ?? "Queue";
    const href =
      sourceHref ??
      (track.album?.id && !sourceTitle
        ? `/album/${encodeURIComponent(track.album.id)}`
        : null);
    if (list && list.length) {
      const idx = list.findIndex((t) => t.videoId === track.videoId);
      void api
        .playerPlayContext(list, idx >= 0 ? idx : 0, title, href)
        .catch((e) => {
          this.error = String(e);
        });
    } else {
      void api.playerPlayTrack(track, title, href).catch((e) => {
        this.error = String(e);
      });
    }
  }

  /** Shuffle (detail pages): a random first track, with shuffle on for the rest. */
  shufflePlay(list: Track[], sourceTitle: string, sourceHref?: string | null) {
    if (!list.length) return;
    this.play(
      list[Math.floor(Math.random() * list.length)]!,
      list,
      sourceTitle,
      sourceHref,
    );
    if (!this.shuffle) this.toggleShuffle();
  }

  enqueue(track: Track, playNext = true) {
    void api
      .playerEnqueue(track, playNext)
      .catch((e) => (this.error = String(e)));
  }

  jump(index: number) {
    void api.playerJump(index).catch((e) => (this.error = String(e)));
  }

  removeFromQueue(index: number) {
    void api
      .playerRemoveQueueItem(index)
      .catch((e) => (this.error = String(e)));
  }

  skip(by: 1 | -1) {
    const req = by === 1 ? api.playerNext() : api.playerPrevious();
    void req.catch((e) => (this.error = String(e)));
  }

  seek(sec: number) {
    if (!this.currentTrack) return;
    const ms = Math.max(0, Math.round(sec * 1000));
    this.positionMs = ms;
    this.sampledAtMs =
      typeof performance !== "undefined" ? performance.now() : Date.now();
    this.discontinuity += 1;
    void api.playerSeek(ms).catch((e) => (this.error = String(e)));
  }

  seekBy(deltaSec: number) {
    if (!this.currentTrack || this.live) return;
    const max =
      this.durationSec > 0 ? this.durationSec : Number.POSITIVE_INFINITY;
    this.seek(Math.min(max, Math.max(0, this.positionSec + deltaSec)));
  }

  playPodcastEpisode(episode: PodcastEpisode) {
    this.error = null;
    void api.playPodcastEpisode(episode).catch((e) => {
      this.error = String(e);
    });
  }

  playRadioStation(station: RadioStation) {
    this.error = null;
    void api.playRadioStation(station).catch((e) => {
      this.error = String(e);
    });
  }

  async startSongRadio(track: Track) {
    this.error = null;
    try {
      const mix = await api.getSongRadio(track.videoId);
      const list = mix.length > 0 ? mix : [track];
      this.play(list[0]!, list, `Radio · ${track.title}`);
    } catch (e) {
      this.error = String(e);
    }
  }

  toggleShuffle() {
    void api.playerToggleShuffle().catch((e) => (this.error = String(e)));
  }

  cycleRepeat() {
    void api.playerCycleRepeat().catch((e) => (this.error = String(e)));
  }

  setAutoplay(enabled: boolean) {
    this.autoplay = enabled;
    settings.setAutoplay(enabled);
    void api.playerSetAutoplay(enabled).catch((e) => (this.error = String(e)));
  }

  setCrossfade(enabled: boolean, sec?: number) {
    settings.setCrossfade(enabled, sec);
    this.#syncCrossfade();
  }

  setShuffleMode(mode: "balanced" | "random") {
    settings.setShuffleMode(mode);
    void api.playerSetShuffleMode(mode).catch((e) => (this.error = String(e)));
  }

  setKeepQueueOnPlay(enabled: boolean) {
    settings.setKeepQueueOnPlay(enabled);
    void api
      .playerSetKeepQueued(enabled)
      .catch((e) => (this.error = String(e)));
  }

  setPlayNextInOrder(enabled: boolean) {
    settings.setPlayNextInOrder(enabled);
    void api
      .playerSetPlayNextInOrder(enabled)
      .catch((e) => (this.error = String(e)));
  }

  reshuffle() {
    void api.playerReshuffle().catch((e) => (this.error = String(e)));
  }

  setSmartShuffleEnabled(enabled: boolean) {
    settings.setSmartShuffleEnabled(enabled);
    void api
      .playerSetSmartShuffleEnabled(enabled)
      .catch((e) => (this.error = String(e)));
  }

  setSmartShuffleInterval(interval: number) {
    settings.setSmartShuffleInterval(interval);
    void api
      .playerSetSmartShuffleInterval(settings.smartShuffleInterval)
      .catch((e) => (this.error = String(e)));
  }

  selectRadioChip(playlistId: string) {
    void api
      .playerSelectRadioChip(playlistId)
      .catch((e) => (this.error = String(e)));
  }

  setSpeedPreset(preset: SpeedPreset) {
    settings.setSpeedPreset(preset);
    this.#syncAudioEffects();
  }

  setPodcastSpeed(speed: number) {
    settings.setPodcastSpeed(speed);
    this.#syncAudioEffects();
  }

  setBassBoostDb(db: number) {
    settings.setBassBoostDb(db);
    this.#syncAudioEffects();
  }

  #syncAudioEffects() {
    if (this.isPodcast) {
      setDesktopAudioEffects({
        rate: settings.podcastSpeed,
        preservesPitch: true,
        bassBoostDb: settings.bassBoostDb,
      });
      return;
    }
    const spec =
      SPEED_PRESETS.find((p) => p.id === settings.speedPreset) ??
      SPEED_PRESETS[0]!;
    setDesktopAudioEffects({
      rate: spec.rate,
      preservesPitch: spec.preservesPitch,
      bassBoostDb: settings.bassBoostDb,
    });
  }

  #syncQueuePrefs() {
    void api.playerSetShuffleMode(settings.shuffleMode).catch(() => {});
    void api.playerSetKeepQueued(settings.keepQueueOnPlay).catch(() => {});
    void api.playerSetPlayNextInOrder(settings.playNextInOrder).catch(() => {});
    void api
      .playerSetSmartShuffleEnabled(settings.smartShuffleEnabled)
      .catch(() => {});
    void api
      .playerSetSmartShuffleInterval(settings.smartShuffleInterval)
      .catch(() => {});
  }

  /** The sleep timer's "end of song" needs the song to finish, so it holds crossfade off. */
  holdCrossfade(held: boolean) {
    this.#crossfadeHeld = held;
    this.#syncCrossfade();
  }

  #syncCrossfade() {
    const ms = this.#crossfadeHeld ? 0 : settings.crossfadeMs;
    void api.playerSetCrossfade(ms).catch((e) => (this.error = String(e)));
  }

  toggleAutoplay() {
    this.setAutoplay(!this.autoplay);
  }

  setVolume(volume: number, options?: { muted?: boolean; persist?: boolean }) {
    const clamped = Number.isFinite(volume)
      ? Math.min(1, Math.max(0, volume))
      : 1;
    this.volume = clamped;
    if (options?.muted !== undefined) {
      this.muted = options.muted;
    }
    void api
      .playerSetVolume(clamped, options?.muted, options?.persist)
      .catch((e) => (this.error = String(e)));
  }

  toggleMute() {
    if (this.muted) {
      this.muted = false;
      if (this.volume <= 0) this.volume = 0.5;
    } else {
      this.muted = true;
    }
    void api.playerToggleMute().catch((e) => (this.error = String(e)));
  }
}

export const player = new PlayerState();

export function formatTime(sec: number): string {
  const s = Math.max(0, Math.floor(sec));
  const sec2 = String(s % 60).padStart(2, "0");
  if (s < 3600) return `${Math.floor(s / 60)}:${sec2}`;
  return `${Math.floor(s / 3600)}:${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}:${sec2}`;
}
