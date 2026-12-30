// Persisted user preferences for Appearance, Lyrics, and Playback settings (SPEC §4).

import { isMobileBrowser } from "../platform/platform";

export interface LyricsSourceMeta {
  id: string;
  label: string;
  detail: string;
  wordSynced: boolean;
}

export const LYRICS_SOURCES: readonly LyricsSourceMeta[] = [
  {
    id: "lrc-red",
    label: "lrc.red",
    detail: "Apple timings by recording, syllable by syllable",
    wordSynced: true,
  },
  {
    id: "bini",
    label: "BiniLyrics",
    detail: "Word-by-word timings matched on the recording",
    wordSynced: true,
  },
  {
    id: "better-lyrics",
    label: "BetterLyrics",
    detail: "Word-by-word timings from Apple Music catalogue",
    wordSynced: true,
  },
  {
    id: "better-lyrics-portato",
    label: "BetterLyrics Portato",
    detail: "Karaoke timings through BetterLyrics",
    wordSynced: true,
  },
  {
    id: "unison",
    label: "Unison",
    detail: "Community-contributed synced lyrics",
    wordSynced: true,
  },
  {
    id: "youtube-music",
    label: "YouTube Music",
    detail: "Synced or plain lyrics from the playing video’s Lyrics tab",
    wordSynced: false,
  },
  {
    id: "lrclib",
    label: "LRCLIB",
    detail: "Word- or line-synced fallback, high availability",
    wordSynced: true,
  },
];

export const SEED_COLORS: readonly { name: string; hex: string }[] = [
  { name: "Crimson", hex: "#e53935" },
  { name: "Amber", hex: "#e67e22" },
  { name: "Emerald", hex: "#2fa866" },
  { name: "Ocean", hex: "#3478f6" },
  { name: "Violet", hex: "#8e5bd8" },
  { name: "Rose", hex: "#d6337a" },
];

export type PageTone = "auto" | "dark" | "light";
export type WindowMaterial = "off" | "mica" | "acrylic";
export type ShuffleMode = "balanced" | "random";
export type SpeedPreset =
  "normal" | "slowed" | "daycore" | "nightcore" | "spedup";

export interface SpeedPresetSpec {
  id: SpeedPreset;
  label: string;
  rate: number;
  preservesPitch: boolean;
}

export const SPEED_PRESETS: readonly SpeedPresetSpec[] = [
  { id: "normal", label: "Normal", rate: 1.0, preservesPitch: true },
  { id: "slowed", label: "Slowed", rate: 0.85, preservesPitch: false },
  { id: "daycore", label: "Daycore", rate: 0.85, preservesPitch: true },
  { id: "nightcore", label: "Nightcore", rate: 1.2, preservesPitch: false },
  { id: "spedup", label: "Sped up", rate: 1.2, preservesPitch: true },
];

export const PODCAST_SPEEDS = [0.8, 1, 1.25, 1.5, 2] as const;

export const SPECTRUM_STYLES = ["waves", "bars", "mirror", "dots"] as const;
export type SpectrumStyle = (typeof SPECTRUM_STYLES)[number];
/** How far ahead of the reported position the Android spectrum reads, to cover output latency. */
export const SPECTRUM_LEADS_MS = [0, 150, 300, 450] as const;

export type OnboardingAppearance = Pick<
  PersistedSettings,
  "pureBlack" | "liquidGlass" | "artworkAccent" | "seedColor"
>;

export interface HiddenEntry {
  id: string;
  label: string;
}

export interface PersistedSettings {
  pureBlack: boolean;
  /** Liquid Glass lens on the floating dock and mini player (Chromium only). */
  liquidGlass: boolean;
  /** Detail-page tint: the artwork's own colour, or always a dark or light shade of it. */
  pageTone: PageTone;
  windowMaterial: WindowMaterial;
  artworkAccent: boolean;
  seedColor: string;
  reducedMotion: boolean;
  seekbarVisualizer: boolean;
  spectrumStyle: SpectrumStyle;
  /** A large, faint spectrum behind the full-screen player. */
  spectrumBackdrop: boolean;
  /** A radial spectrum behind the full-screen artwork. */
  artworkRing: boolean;
  ringStyle: SpectrumStyle;
  spectrumLeadMs: number;
  lyricsOrder: string[];
  lyricsDisabled: string[];
  wordHighlight: boolean;
  lyricsLargeText: boolean;
  hideBarInLyrics: boolean;
  /** Show audio quality pill beside the song title instead of below/above controls. */
  qualityBesideTitle: boolean;
  autoplay: boolean;
  crossfade: boolean;
  crossfadeSec: number;
  shuffleMode: ShuffleMode;
  keepQueueOnPlay: boolean;
  playNextInOrder: boolean;
  showTrackNumbers: boolean;
  compactHeaderActions: boolean;
  doubleClickToPlay: boolean;
  alwaysShowScrollbars: boolean;
  smartShuffleEnabled: boolean;
  smartShuffleInterval: number;
  upNextBesideLyrics: boolean;
  speedPreset: SpeedPreset;
  podcastSpeed: number;
  bassBoostDb: number;
  hideCoverArt: boolean;
  alwaysOnTop: boolean;
  hiddenTracks: HiddenEntry[];
  hiddenArtists: HiddenEntry[];
  lastPlaylistId: string | null;
}

const STORAGE_KEY = "spotibai.settings.v1";

const DEFAULT_ORDER = LYRICS_SOURCES.map((s) => s.id);

export function defaultSettings(): PersistedSettings {
  return {
    pureBlack: true,
    liquidGlass: typeof navigator === "undefined" || !isMobileBrowser(),
    pageTone: "auto",
    windowMaterial: "mica",
    artworkAccent: true,
    seedColor: "#e53935",
    reducedMotion: false,
    seekbarVisualizer: false,
    spectrumStyle: "waves",
    spectrumBackdrop: true,
    artworkRing: true,
    ringStyle: "bars",
    spectrumLeadMs: 300,
    lyricsOrder: [...DEFAULT_ORDER],
    lyricsDisabled: [],
    wordHighlight: true,
    lyricsLargeText: false,
    hideBarInLyrics: false,
    qualityBesideTitle: false,
    autoplay: true,
    crossfade: false,
    crossfadeSec: 6,
    shuffleMode: "balanced",
    keepQueueOnPlay: true,
    playNextInOrder: true,
    showTrackNumbers: false,
    compactHeaderActions: false,
    doubleClickToPlay: false,
    alwaysShowScrollbars: false,
    smartShuffleEnabled: false,
    smartShuffleInterval: 3,
    upNextBesideLyrics: false,
    speedPreset: "normal",
    podcastSpeed: 1,
    bassBoostDb: 0,
    hideCoverArt: false,
    alwaysOnTop: false,
    hiddenTracks: [],
    hiddenArtists: [],
    lastPlaylistId: null,
  };
}

export function clampCrossfadeSec(value: unknown): number {
  return typeof value === "number" && Number.isFinite(value)
    ? Math.min(12, Math.max(1, Math.round(value)))
    : 6;
}

function normalizeOrder(saved: unknown): string[] {
  const valid = new Set(DEFAULT_ORDER);
  const out: string[] = [];
  if (Array.isArray(saved)) {
    for (const id of saved) {
      if (typeof id === "string" && valid.has(id) && !out.includes(id)) {
        out.push(id);
      }
    }
  }
  for (const id of DEFAULT_ORDER) {
    if (!out.includes(id)) out.push(id);
  }
  return out;
}

function loadFromStorage(): PersistedSettings {
  const base = defaultSettings();
  if (typeof localStorage === "undefined") return base;
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return base;
    const parsed = JSON.parse(raw) as Partial<PersistedSettings>;
    const valid = new Set(DEFAULT_ORDER);
    return {
      pureBlack:
        typeof parsed.pureBlack === "boolean"
          ? parsed.pureBlack
          : base.pureBlack,
      liquidGlass:
        typeof parsed.liquidGlass === "boolean"
          ? parsed.liquidGlass
          : base.liquidGlass,
      pageTone: (["auto", "dark", "light"] as const).includes(
        parsed.pageTone as PageTone,
      )
        ? (parsed.pageTone as PageTone)
        : base.pageTone,
      windowMaterial: (["off", "mica", "acrylic"] as const).includes(
        parsed.windowMaterial as WindowMaterial,
      )
        ? (parsed.windowMaterial as WindowMaterial)
        : base.windowMaterial,
      artworkAccent:
        typeof parsed.artworkAccent === "boolean"
          ? parsed.artworkAccent
          : base.artworkAccent,
      seedColor:
        typeof parsed.seedColor === "string" &&
        /^#[0-9a-f]{6}$/i.test(parsed.seedColor)
          ? parsed.seedColor
          : base.seedColor,
      reducedMotion:
        typeof parsed.reducedMotion === "boolean"
          ? parsed.reducedMotion
          : base.reducedMotion,
      seekbarVisualizer:
        typeof parsed.seekbarVisualizer === "boolean"
          ? parsed.seekbarVisualizer
          : base.seekbarVisualizer,
      spectrumStyle: SPECTRUM_STYLES.includes(
        parsed.spectrumStyle as SpectrumStyle,
      )
        ? (parsed.spectrumStyle as SpectrumStyle)
        : base.spectrumStyle,
      spectrumBackdrop:
        typeof parsed.spectrumBackdrop === "boolean"
          ? parsed.spectrumBackdrop
          : base.spectrumBackdrop,
      artworkRing:
        typeof parsed.artworkRing === "boolean"
          ? parsed.artworkRing
          : base.artworkRing,
      ringStyle: SPECTRUM_STYLES.includes(parsed.ringStyle as SpectrumStyle)
        ? (parsed.ringStyle as SpectrumStyle)
        : base.ringStyle,
      spectrumLeadMs: SPECTRUM_LEADS_MS.includes(
        parsed.spectrumLeadMs as (typeof SPECTRUM_LEADS_MS)[number],
      )
        ? (parsed.spectrumLeadMs as number)
        : base.spectrumLeadMs,
      lyricsOrder: normalizeOrder(parsed.lyricsOrder),
      lyricsDisabled: Array.isArray(parsed.lyricsDisabled)
        ? parsed.lyricsDisabled.filter(
            (id): id is string => typeof id === "string" && valid.has(id),
          )
        : [],
      wordHighlight:
        typeof parsed.wordHighlight === "boolean"
          ? parsed.wordHighlight
          : base.wordHighlight,
      lyricsLargeText:
        typeof parsed.lyricsLargeText === "boolean"
          ? parsed.lyricsLargeText
          : base.lyricsLargeText,
      hideBarInLyrics:
        typeof parsed.hideBarInLyrics === "boolean"
          ? parsed.hideBarInLyrics
          : base.hideBarInLyrics,
      qualityBesideTitle:
        typeof parsed.qualityBesideTitle === "boolean"
          ? parsed.qualityBesideTitle
          : base.qualityBesideTitle,
      autoplay:
        typeof parsed.autoplay === "boolean" ? parsed.autoplay : base.autoplay,
      crossfade:
        typeof parsed.crossfade === "boolean"
          ? parsed.crossfade
          : base.crossfade,
      crossfadeSec: clampCrossfadeSec(parsed.crossfadeSec),
      shuffleMode: parsed.shuffleMode === "random" ? "random" : "balanced",
      keepQueueOnPlay:
        typeof parsed.keepQueueOnPlay === "boolean"
          ? parsed.keepQueueOnPlay
          : base.keepQueueOnPlay,
      playNextInOrder:
        typeof parsed.playNextInOrder === "boolean"
          ? parsed.playNextInOrder
          : base.playNextInOrder,
      showTrackNumbers:
        typeof parsed.showTrackNumbers === "boolean"
          ? parsed.showTrackNumbers
          : base.showTrackNumbers,
      compactHeaderActions:
        typeof parsed.compactHeaderActions === "boolean"
          ? parsed.compactHeaderActions
          : base.compactHeaderActions,
      doubleClickToPlay:
        typeof parsed.doubleClickToPlay === "boolean"
          ? parsed.doubleClickToPlay
          : base.doubleClickToPlay,
      alwaysShowScrollbars:
        typeof parsed.alwaysShowScrollbars === "boolean"
          ? parsed.alwaysShowScrollbars
          : base.alwaysShowScrollbars,
      smartShuffleEnabled:
        typeof parsed.smartShuffleEnabled === "boolean"
          ? parsed.smartShuffleEnabled
          : base.smartShuffleEnabled,
      smartShuffleInterval:
        typeof parsed.smartShuffleInterval === "number" &&
        Number.isFinite(parsed.smartShuffleInterval)
          ? Math.min(10, Math.max(1, Math.round(parsed.smartShuffleInterval)))
          : base.smartShuffleInterval,
      upNextBesideLyrics:
        typeof parsed.upNextBesideLyrics === "boolean"
          ? parsed.upNextBesideLyrics
          : base.upNextBesideLyrics,
      speedPreset: SPEED_PRESETS.some((p) => p.id === parsed.speedPreset)
        ? (parsed.speedPreset as SpeedPreset)
        : base.speedPreset,
      podcastSpeed:
        typeof parsed.podcastSpeed === "number" &&
        Number.isFinite(parsed.podcastSpeed)
          ? Math.min(3, Math.max(0.5, parsed.podcastSpeed))
          : base.podcastSpeed,
      bassBoostDb:
        typeof parsed.bassBoostDb === "number" &&
        Number.isFinite(parsed.bassBoostDb)
          ? Math.min(12, Math.max(0, Math.round(parsed.bassBoostDb)))
          : base.bassBoostDb,
      hideCoverArt:
        typeof parsed.hideCoverArt === "boolean"
          ? parsed.hideCoverArt
          : base.hideCoverArt,
      alwaysOnTop:
        typeof parsed.alwaysOnTop === "boolean"
          ? parsed.alwaysOnTop
          : base.alwaysOnTop,
      hiddenTracks: Array.isArray(parsed.hiddenTracks)
        ? parsed.hiddenTracks.filter((x): x is HiddenEntry =>
            Boolean(
              x && typeof x.id === "string" && typeof x.label === "string",
            ),
          )
        : [],
      hiddenArtists: Array.isArray(parsed.hiddenArtists)
        ? parsed.hiddenArtists.filter((x): x is HiddenEntry =>
            Boolean(
              x && typeof x.id === "string" && typeof x.label === "string",
            ),
          )
        : [],
      lastPlaylistId:
        typeof parsed.lastPlaylistId === "string" &&
        parsed.lastPlaylistId.trim()
          ? parsed.lastPlaylistId
          : null,
    };
  } catch {
    return base;
  }
}

export class SettingsState {
  pureBlack = $state(true);
  liquidGlass = $state(true);
  pageTone = $state<PageTone>("auto");
  windowMaterial = $state<WindowMaterial>("mica");
  artworkAccent = $state(true);
  seedColor = $state("#e53935");
  reducedMotion = $state(false);
  seekbarVisualizer = $state(false);
  spectrumStyle = $state<SpectrumStyle>("waves");
  spectrumBackdrop = $state(true);
  artworkRing = $state(true);
  ringStyle = $state<SpectrumStyle>("bars");
  spectrumLeadMs = $state(300);
  lyricsOrder = $state<string[]>([...DEFAULT_ORDER]);
  lyricsDisabled = $state<string[]>([]);
  wordHighlight = $state(true);
  lyricsLargeText = $state(false);
  hideBarInLyrics = $state(false);
  qualityBesideTitle = $state(false);
  autoplay = $state(true);
  crossfade = $state(false);
  crossfadeSec = $state(6);
  shuffleMode = $state<ShuffleMode>("balanced");
  keepQueueOnPlay = $state(true);
  playNextInOrder = $state(true);
  showTrackNumbers = $state(false);
  compactHeaderActions = $state(false);
  doubleClickToPlay = $state(false);
  alwaysShowScrollbars = $state(false);
  smartShuffleEnabled = $state(false);
  smartShuffleInterval = $state(3);
  upNextBesideLyrics = $state(false);
  speedPreset = $state<SpeedPreset>("normal");
  podcastSpeed = $state(1);
  bassBoostDb = $state(0);
  hideCoverArt = $state(false);
  alwaysOnTop = $state(false);
  hiddenTracks = $state<HiddenEntry[]>([]);
  hiddenArtists = $state<HiddenEntry[]>([]);
  lastPlaylistId = $state<string | null>(null);

  constructor() {
    this.hydrate();
  }

  hydrate() {
    const s = loadFromStorage();
    this.pureBlack = s.pureBlack;
    this.liquidGlass = s.liquidGlass;
    this.pageTone = s.pageTone;
    this.windowMaterial = s.windowMaterial;
    this.artworkAccent = s.artworkAccent;
    this.seedColor = s.seedColor;
    this.reducedMotion = s.reducedMotion;
    this.seekbarVisualizer = s.seekbarVisualizer;
    this.spectrumStyle = s.spectrumStyle;
    this.spectrumBackdrop = s.spectrumBackdrop;
    this.artworkRing = s.artworkRing;
    this.ringStyle = s.ringStyle;
    this.spectrumLeadMs = s.spectrumLeadMs;
    this.lyricsOrder = s.lyricsOrder;
    this.lyricsDisabled = s.lyricsDisabled;
    this.wordHighlight = s.wordHighlight;
    this.lyricsLargeText = s.lyricsLargeText;
    this.hideBarInLyrics = s.hideBarInLyrics;
    this.qualityBesideTitle = s.qualityBesideTitle;
    this.autoplay = s.autoplay;
    this.crossfade = s.crossfade;
    this.crossfadeSec = s.crossfadeSec;
    this.shuffleMode = s.shuffleMode;
    this.keepQueueOnPlay = s.keepQueueOnPlay;
    this.playNextInOrder = s.playNextInOrder;
    this.showTrackNumbers = s.showTrackNumbers;
    this.compactHeaderActions = s.compactHeaderActions;
    this.doubleClickToPlay = s.doubleClickToPlay;
    this.alwaysShowScrollbars = s.alwaysShowScrollbars;
    this.smartShuffleEnabled = s.smartShuffleEnabled;
    this.smartShuffleInterval = s.smartShuffleInterval;
    this.upNextBesideLyrics = s.upNextBesideLyrics;
    this.speedPreset = s.speedPreset;
    this.podcastSpeed = s.podcastSpeed;
    this.bassBoostDb = s.bassBoostDb;
    this.hideCoverArt = s.hideCoverArt;
    this.alwaysOnTop = s.alwaysOnTop;
    this.hiddenTracks = s.hiddenTracks;
    this.hiddenArtists = s.hiddenArtists;
    this.lastPlaylistId = s.lastPlaylistId;
  }

  #save() {
    if (typeof localStorage === "undefined") return;
    const payload: PersistedSettings = {
      pureBlack: this.pureBlack,
      liquidGlass: this.liquidGlass,
      pageTone: this.pageTone,
      windowMaterial: this.windowMaterial,
      artworkAccent: this.artworkAccent,
      seedColor: this.seedColor,
      reducedMotion: this.reducedMotion,
      seekbarVisualizer: this.seekbarVisualizer,
      spectrumStyle: this.spectrumStyle,
      spectrumBackdrop: this.spectrumBackdrop,
      artworkRing: this.artworkRing,
      ringStyle: this.ringStyle,
      spectrumLeadMs: this.spectrumLeadMs,
      lyricsOrder: [...this.lyricsOrder],
      lyricsDisabled: [...this.lyricsDisabled],
      wordHighlight: this.wordHighlight,
      lyricsLargeText: this.lyricsLargeText,
      hideBarInLyrics: this.hideBarInLyrics,
      qualityBesideTitle: this.qualityBesideTitle,
      autoplay: this.autoplay,
      crossfade: this.crossfade,
      crossfadeSec: this.crossfadeSec,
      shuffleMode: this.shuffleMode,
      keepQueueOnPlay: this.keepQueueOnPlay,
      playNextInOrder: this.playNextInOrder,
      showTrackNumbers: this.showTrackNumbers,
      compactHeaderActions: this.compactHeaderActions,
      doubleClickToPlay: this.doubleClickToPlay,
      alwaysShowScrollbars: this.alwaysShowScrollbars,
      smartShuffleEnabled: this.smartShuffleEnabled,
      smartShuffleInterval: this.smartShuffleInterval,
      upNextBesideLyrics: this.upNextBesideLyrics,
      speedPreset: this.speedPreset,
      podcastSpeed: this.podcastSpeed,
      bassBoostDb: this.bassBoostDb,
      hideCoverArt: this.hideCoverArt,
      alwaysOnTop: this.alwaysOnTop,
      hiddenTracks: this.hiddenTracks.map((x) => ({ ...x })),
      hiddenArtists: this.hiddenArtists.map((x) => ({ ...x })),
      lastPlaylistId: this.lastPlaylistId,
    };
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
    } catch {
      // Storage full or unavailable.
    }
  }

  setPureBlack(value: boolean) {
    this.pureBlack = value;
    this.#save();
  }

  setLiquidGlass(value: boolean) {
    this.liquidGlass = value;
    this.#save();
  }

  setPageTone(value: PageTone) {
    this.pageTone = value;
    this.#save();
  }

  setWindowMaterial(value: WindowMaterial) {
    this.windowMaterial = value;
    this.#save();
  }

  setArtworkAccent(value: boolean) {
    this.artworkAccent = value;
    this.#save();
  }

  setSeedColor(hex: string) {
    this.seedColor = hex;
    this.#save();
  }

  applyOnboardingAppearance({
    pureBlack,
    liquidGlass,
    artworkAccent,
    seedColor,
  }: OnboardingAppearance) {
    this.pureBlack = pureBlack;
    this.liquidGlass = liquidGlass;
    this.artworkAccent = artworkAccent;
    this.seedColor = seedColor;
    this.#save();
  }

  setReducedMotion(value: boolean) {
    this.reducedMotion = value;
    this.#save();
  }

  setSeekbarVisualizer(value: boolean) {
    this.seekbarVisualizer = value;
    this.#save();
  }

  setSpectrumStyle(value: SpectrumStyle) {
    this.spectrumStyle = value;
    this.#save();
  }

  setSpectrumBackdrop(value: boolean) {
    this.spectrumBackdrop = value;
    this.#save();
  }

  setArtworkRing(value: boolean) {
    this.artworkRing = value;
    this.#save();
  }

  setRingStyle(value: SpectrumStyle) {
    this.ringStyle = value;
    this.#save();
  }

  setSpectrumLeadMs(value: number) {
    this.spectrumLeadMs = value;
    this.#save();
  }

  setWordHighlight(value: boolean) {
    this.wordHighlight = value;
    this.#save();
  }

  setLyricsLargeText(value: boolean) {
    this.lyricsLargeText = value;
    this.#save();
  }

  setHideBarInLyrics(value: boolean) {
    this.hideBarInLyrics = value;
    this.#save();
  }

  setQualityBesideTitle(value: boolean) {
    this.qualityBesideTitle = value;
    this.#save();
  }

  setAutoplay(value: boolean) {
    this.autoplay = value;
    this.#save();
  }

  setCrossfade(enabled: boolean, sec = this.crossfadeSec) {
    this.crossfade = enabled;
    this.crossfadeSec = clampCrossfadeSec(sec);
    this.#save();
  }

  setShuffleMode(value: ShuffleMode) {
    this.shuffleMode = value;
    this.#save();
  }

  setKeepQueueOnPlay(value: boolean) {
    this.keepQueueOnPlay = value;
    this.#save();
  }

  setPlayNextInOrder(value: boolean) {
    this.playNextInOrder = value;
    this.#save();
  }

  setShowTrackNumbers(value: boolean) {
    this.showTrackNumbers = value;
    this.#save();
  }

  setCompactHeaderActions(value: boolean) {
    this.compactHeaderActions = value;
    this.#save();
  }

  setDoubleClickToPlay(value: boolean) {
    this.doubleClickToPlay = value;
    this.#save();
  }

  setAlwaysShowScrollbars(value: boolean) {
    this.alwaysShowScrollbars = value;
    this.#save();
  }

  setSmartShuffleEnabled(value: boolean) {
    this.smartShuffleEnabled = value;
    this.#save();
  }

  setSmartShuffleInterval(value: number) {
    this.smartShuffleInterval = Math.min(10, Math.max(1, Math.round(value)));
    this.#save();
  }

  setUpNextBesideLyrics(value: boolean) {
    this.upNextBesideLyrics = value;
    this.#save();
  }

  setSpeedPreset(value: SpeedPreset) {
    this.speedPreset = value;
    this.#save();
  }

  setPodcastSpeed(value: number) {
    this.podcastSpeed = Math.min(3, Math.max(0.5, value));
    this.#save();
  }

  setBassBoostDb(value: number) {
    this.bassBoostDb = Math.min(12, Math.max(0, Math.round(value)));
    this.#save();
  }

  setHideCoverArt(value: boolean) {
    this.hideCoverArt = value;
    this.#save();
  }

  setAlwaysOnTop(value: boolean) {
    this.alwaysOnTop = value;
    this.#save();
  }

  setLastPlaylistId(id: string | null) {
    this.lastPlaylistId = id;
    this.#save();
  }

  isTrackHidden(id: string): boolean {
    return this.hiddenTracks.some((t) => t.id === id);
  }

  isArtistHidden(idOrName: string): boolean {
    const norm = idOrName.trim().toLowerCase();
    return this.hiddenArtists.some(
      (a) => a.id === idOrName || a.label.trim().toLowerCase() === norm,
    );
  }

  isHidden(track: {
    videoId: string;
    artists: readonly { id: string | null; name: string }[];
  }): boolean {
    if (this.isTrackHidden(track.videoId)) return true;
    return track.artists.some(
      (a) => (a.id && this.isArtistHidden(a.id)) || this.isArtistHidden(a.name),
    );
  }

  hideTrack(id: string, label: string) {
    if (!this.isTrackHidden(id)) {
      this.hiddenTracks = [...this.hiddenTracks, { id, label }];
      this.#save();
    }
  }

  unhideTrack(id: string) {
    this.hiddenTracks = this.hiddenTracks.filter((t) => t.id !== id);
    this.#save();
  }

  hideArtist(id: string, label: string) {
    if (!this.isArtistHidden(id)) {
      this.hiddenArtists = [...this.hiddenArtists, { id, label }];
      this.#save();
    }
  }

  unhideArtist(id: string) {
    this.hiddenArtists = this.hiddenArtists.filter((a) => a.id !== id);
    this.#save();
  }

  /** Fade length sent to the player; 0 turns crossfade off. */
  get crossfadeMs(): number {
    return this.crossfade ? this.crossfadeSec * 1000 : 0;
  }

  isLyricsSourceEnabled(id: string): boolean {
    return !this.lyricsDisabled.includes(id);
  }

  toggleLyricsSource(id: string) {
    if (this.lyricsDisabled.includes(id)) {
      this.lyricsDisabled = this.lyricsDisabled.filter((x) => x !== id);
    } else {
      this.lyricsDisabled = [...this.lyricsDisabled, id];
    }
    this.#save();
  }

  moveLyricsSource(id: string, delta: -1 | 1) {
    const idx = this.lyricsOrder.indexOf(id);
    const target = idx + delta;
    if (idx < 0 || target < 0 || target >= this.lyricsOrder.length) return;
    const next = [...this.lyricsOrder];
    const [item] = next.splice(idx, 1);
    next.splice(target, 0, item!);
    this.lyricsOrder = next;
    this.#save();
  }

  resetLyricsSources() {
    this.lyricsOrder = [...DEFAULT_ORDER];
    this.lyricsDisabled = [];
    this.#save();
  }

  get enabledLyricsCount(): number {
    return this.lyricsOrder.filter((id) => !this.lyricsDisabled.includes(id))
      .length;
  }

  get orderedLyricsMeta(): LyricsSourceMeta[] {
    const byId = new Map(LYRICS_SOURCES.map((s) => [s.id, s]));
    return this.lyricsOrder
      .map((id) => byId.get(id))
      .filter((m): m is LyricsSourceMeta => Boolean(m));
  }
}

export const settings = new SettingsState();
