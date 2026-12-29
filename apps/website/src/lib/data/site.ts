export interface DemoTrack {
  id: string;
  title: string;
  artist: string;
  source: string;
  quality: string;
  duration: number;
  startAt: number;
  colors: [string, string, string];
  accentShape: "rings" | "waves" | "prism" | "orb";
}

export const DEMO_TRACKS: DemoTrack[] = [
  {
    id: "emerald-pulse",
    title: "Midnight Signal",
    artist: "Kaito & The Neon Tide",
    source: "Quick picks",
    quality: "Native Opus · 160 kbps",
    duration: 214,
    startAt: 64,
    colors: ["#1db954", "#0f766e", "#092e1c"],
    accentShape: "rings",
  },
  {
    id: "velvet-horizon",
    title: "Velvet Horizon",
    artist: "Sora Takahashi",
    source: "New releases",
    quality: "Native Opus · 160 kbps",
    duration: 198,
    startAt: 42,
    colors: ["#d97706", "#dc2626", "#451a03"],
    accentShape: "orb",
  },
  {
    id: "indigo-drift",
    title: "Paper Satellites",
    artist: "Glass Harbor",
    source: "Moods & Genres",
    quality: "Cached stream · 160 kbps",
    duration: 226,
    startAt: 88,
    colors: ["#4f46e5", "#06b6d4", "#1e1b4b"],
    accentShape: "waves",
  },
  {
    id: "crimson-echo",
    title: "Afterglow Avenue",
    artist: "Mina & Sol",
    source: "Your library",
    quality: "Native Opus · 160 kbps",
    duration: 185,
    startAt: 51,
    colors: ["#be123c", "#f59e0b", "#4c0519"],
    accentShape: "prism",
  },
];

export interface ScreenshotItem {
  file:
    "img/home.jpg" | "img/player.jpg" | "img/lyrics.jpg" | "img/explore.jpg";
  title: string;
  caption: string;
  alt: string;
}

export const SCREENSHOTS: ScreenshotItem[] = [
  {
    file: "img/home.jpg",
    title: "Home",
    caption: "Quick picks, mood chips, and new releases",
    alt: "Spotibai Home screen with Quick picks and New releases",
  },
  {
    file: "img/player.jpg",
    title: "Now Playing",
    caption: "Artwork-reactive gradient, queue, and controls",
    alt: "Spotibai Now Playing screen with artwork-reactive gradient",
  },
  {
    file: "img/lyrics.jpg",
    title: "Synced Lyrics",
    caption: "Word-by-word highlight and source switcher",
    alt: "Spotibai Synced Lyrics view with word-by-word highlight",
  },
  {
    file: "img/explore.jpg",
    title: "Explore",
    caption: "New releases, charts, and moods & genres",
    alt: "Spotibai Explore screen with Moods and Genres",
  },
];

export interface SpecItem {
  term: string;
  detail: string;
}

export const SPECS: SpecItem[] = [
  {
    term: "Native playback engine",
    detail:
      "Media3 / ExoPlayer on Android and AVPlayer on iOS with background audio and lock-screen controls.",
  },
  {
    term: "Rust-managed queue",
    detail:
      "Shuffle, repeat, gapless-ready queue state, and a 100 MB on-device stream cache in spotibai-core.",
  },
  {
    term: "Full YouTube Music catalogue",
    detail:
      "Home shelves, Explore charts, Moods & Genres, local recent search history, Album, Artist, and Playlist views.",
  },
  {
    term: "Anonymous or signed-in",
    detail:
      "Play straight away with a local SQLite library, or sign in via Google WebView for your remote library.",
  },
  {
    term: "Artwork-reactive theming",
    detail:
      "Dynamic palette extraction, pure black OLED mode, custom accent picker, and Liquid Glass dock.",
  },
  {
    term: "Private by default",
    detail:
      "Zero telemetry and zero ads. Session cookies live in OS secure storage and wipe cleanly on sign-out.",
  },
];

export interface ChipItem {
  bold: string;
  rest: string;
  soon?: boolean;
}

export const FEATURE_CHIPS: ChipItem[] = [
  { bold: "LRC & TTML", rest: "synced lyrics" },
  { bold: "Large-text", rest: "lyrics mode" },
  { bold: "Local", rest: "lyrics cache" },
  { bold: "SQLite", rest: "on-device library" },
  { bold: "Light / Dark", rest: "and OLED black" },
  { bold: "Reduced", rest: "motion support" },
  { bold: "Tauri 2", rest: "auto-updater" },
  { bold: "Android Keystore", rest: "& iOS Keychain" },
  { bold: "Offline downloads", rest: "Phase 2", soon: true },
  { bold: "Listen Together", rest: "Phase 2", soon: true },
  { bold: "Spotify import", rest: "Phase 2", soon: true },
  { bold: "Radio & podcasts", rest: "Phase 2", soon: true },
];

export interface FaqItem {
  question: string;
  answer: string;
  link?: { label: string; href: string };
}

export const FAQ_ITEMS: FaqItem[] = [
  {
    question: "Is Spotibai free and open source?",
    answer:
      "Yes. Spotibai is free, ad-free, open-source software licensed under GPL-3.0-or-later. Every line of the Rust core, Svelte 5 UI, and native plugins is on GitHub.",
    link: {
      label: "View source on GitHub",
      href: "https://github.com/Drakaniia/Spotibai",
    },
  },
  {
    question: "Do I need a Google or YouTube Music account?",
    answer:
      "No. Spotibai works anonymously out of the box using a local SQLite library. Sign in under Settings only if you want your remote YouTube Music library and personalized Home shelves.",
  },
  {
    question: "Where is my session stored?",
    answer:
      "When you choose to sign in via Google WebView, your session cookie is stored in OS secure storage (Android Keystore or iOS Keychain) and removed immediately when you sign out.",
  },
  {
    question: "Which platforms are supported?",
    answer:
      "Android is the primary target via APK releases on GitHub. Windows, macOS, and Linux desktop preview installers are built in CI via Tauri. iOS build verification is planned for Phase 2.",
  },
  {
    question: "How do I clear cached data?",
    answer:
      "Open Settings → Playback & Storage inside the app to clear cached lyrics, recent searches, or local play history on your device.",
  },
  {
    question: "What is coming in Phase 2?",
    answer:
      "Phase 2 on the roadmap adds verified iOS packaging, offline downloads, podcasts, radio, Listen Together rooms, Spotify playlist import, and full desktop release support.",
  },
];

export const REPO_URL = "https://github.com/Drakaniia/Spotibai";
export const RELEASES_URL = `${REPO_URL}/releases`;
export const LATEST_RELEASE_URL = `${REPO_URL}/releases/latest`;
export const ISSUES_URL = `${REPO_URL}/issues/new`;
