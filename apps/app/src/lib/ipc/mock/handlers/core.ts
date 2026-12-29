// Browser-dev handlers for every command in `src/lib/ipc/index.ts` `api`.
import type {
  AlbumPage,
  ArtistPage,
  AuthState,
  BrowsePage,
  ExplorePage,
  ForYouPage,
  HomePage,
  LibrarySnapshot,
  LocalPlaylistSummary,
  LyricsResult,
  PlayerHydration,
  PlayerStateSnapshot,
  PlaylistPage,
  QueueEntry,
  QueueSnapshot,
  QueueTier,
  RepeatMode,
  SavedItem,
  SearchResults,
  SpotifyImportRequest,
  Suggestions,
  Track,
} from "$lib/ipc";
import { plural } from "$lib/format";
import { emit } from "../bus";
import home from "../fixtures/home.json";
import homeContinuation from "../fixtures/home_continuation.json";
import explore from "../fixtures/explore.json";
import browse from "../fixtures/browse.json";
import search from "../fixtures/search.json";
import suggestions from "../fixtures/suggestions.json";
import album from "../fixtures/album.json";
import artist from "../fixtures/artist.json";
import playlist from "../fixtures/playlist.json";
import lyrics from "../fixtures/lyrics.json";

const clone = <T>(v: unknown): T => structuredClone(v) as T;

// ---------- catalog ----------

const catalog = {
  getHome: () => clone<HomePage>(home),
  getHomeContinuation: () => ({
    ...clone<HomePage>(homeContinuation),
    continuation: null,
  }),
  getExplore: () => clone<ExplorePage>(explore),
  getBrowse: (fallbackTitle: string | null) => {
    const page = clone<BrowsePage>(browse);
    if (fallbackTitle) page.title = fallbackTitle;
    return page;
  },
};

// ---------- persisted library state ----------

interface LocalPlaylist extends LocalPlaylistSummary {
  tracks: Track[];
  spotifySource?: string;
}

interface Persisted {
  likedSongs: Track[];
  saved: SavedItem[];
  playlists: LocalPlaylist[];
  recentSearches: string[];
  history: Track[];
  onboardingArtists?: string[];
}

const STORE_KEY = "spotibai:mock-library";
const SIGNED_IN_KEY = "spotibai:mock-signed-in";

function load(): Persisted {
  const empty: Persisted = {
    likedSongs: [],
    saved: [],
    playlists: [],
    recentSearches: [],
    history: [],
  };
  try {
    const raw = localStorage.getItem(STORE_KEY);
    return raw
      ? { ...empty, ...(JSON.parse(raw) as Partial<Persisted>) }
      : empty;
  } catch {
    return empty;
  }
}

const db = load();
let onboardingPending =
  localStorage.getItem(STORE_KEY) === null &&
  localStorage.getItem("spotibai.settings.v1") === null &&
  !isSignedIn();

function persist(): void {
  localStorage.setItem(STORE_KEY, JSON.stringify(db));
}

function summary(p: LocalPlaylist): LocalPlaylistSummary {
  const { tracks, ...rest } = p;
  return {
    ...rest,
    trackCount: tracks.length,
    thumbnail: tracks[0]?.thumbnail ?? null,
  };
}

function snapshot(): LibrarySnapshot {
  const byKind = (kind: string) => db.saved.filter((s) => s.kind === kind);
  const signedIn = isSignedIn();
  const youtubeImports: SavedItem[] = signedIn
    ? db.playlists
        .filter((p) => p.id.startsWith("VLmock_"))
        .map((p) => ({
          kind: "playlist",
          id: p.id,
          title: p.title,
          subtitle: "YouTube Music",
          thumbnail: p.tracks[0]?.thumbnail ?? null,
        }))
    : [];
  return {
    isRemote: signedIn,
    likedSongs: clone(db.likedSongs),
    savedAlbums: byKind("album"),
    savedArtists: byKind("artist"),
    savedPlaylists: [...youtubeImports, ...byKind("playlist")],
    localPlaylists: db.playlists
      .filter((p) => p.id.startsWith("local_"))
      .map(summary),
  };
}

function libraryChanged(): void {
  persist();
  emit("library://changed", snapshot());
}

function findPlaylist(id: string): LocalPlaylist {
  const p = db.playlists.find((x) => x.id === id);
  if (!p) throw new Error(`playlist not found: ${id}`);
  return p;
}

function localPlaylistPage(p: LocalPlaylist): PlaylistPage {
  return {
    id: p.id,
    title: p.title,
    subtitle: "Playlist",
    meta: plural(p.tracks.length, "song"),
    description: p.description,
    thumbnail: p.tracks[0]?.thumbnail ?? null,
    artists: [],
    explicit: false,
    library: null,
    tracks: clone(p.tracks),
    continuation: null,
    isLocal: p.id.startsWith("local_"),
  };
}

// ---------- auth ----------

const fakeAccount = {
  name: "Spotibai Dev",
  email: "dev@spotibai.local",
  thumbnail: "https://lh3.googleusercontent.com/a/default-user=s120",
};

let loginInProgress = false;

function isSignedIn(): boolean {
  return localStorage.getItem(SIGNED_IN_KEY) === "true";
}

function authState(): AuthState {
  const signedIn = isSignedIn();
  return {
    signedIn,
    account: signedIn ? fakeAccount : null,
    loginInProgress,
    error: null,
  };
}

function setSignedIn(value: boolean): AuthState {
  if (value) localStorage.setItem(SIGNED_IN_KEY, "true");
  else localStorage.removeItem(SIGNED_IN_KEY);
  loginInProgress = false;
  const state = authState();
  emit("auth://changed", state);
  emit("library://changed", snapshot());
  return state;
}

// ---------- simulated player ----------

const TICK_MS = 250;
const DEFAULT_DURATION_MS = 210_000;

let entries: QueueEntry[] = [];
let currentIndex: number | null = null;
let sourceTitle = "";
let shuffle = false;
let repeat: RepeatMode = "off";
let autoplay = true;
let keepQueued = true;
let playNextInOrder = true;
let smartShuffleEnabled = false;
let smartShuffle = false;
let volume = 1;
let muted = false;
let playing = false;
let positionMs = 0;
let entrySeq = 0;
let clock: number | null = null;

function entry(track: Track, tier: QueueTier): QueueEntry {
  return { entryId: `e${++entrySeq}`, track, tier };
}

function current(): Track | null {
  return currentIndex === null ? null : (entries[currentIndex]?.track ?? null);
}

function durationMs(): number {
  const sec = current()?.durationSec;
  return sec ? sec * 1000 : DEFAULT_DURATION_MS;
}

function stateSnap(): PlayerStateSnapshot {
  return {
    currentTrack: current(),
    currentIndex,
    playing,
    buffering: false,
    positionMs,
    durationMs: current() ? durationMs() : 0,
    sourceTitle,
    shuffle,
    smartShuffle,
    repeat,
    error: null,
    volume,
    muted,
    streamInfo: current() ? "YouTube · Opus 160 kbps · 48.0 kHz" : null,
    live: false,
    shuffleMode: shuffle ? "on" : "off",
    smartShuffleAvailable: false,
    autoplay,
    sleepTimer: { mode: "off", endsAtMs: null, remainingMs: null, windDown: 0 },
    loudnessGainDb: null,
  };
}

function queueSnap(): QueueSnapshot {
  return { entries, currentIndex, sourceTitle, shuffle, smartShuffle, repeat };
}

function emitState(): void {
  emit("player://state", stateSnap());
}

function emitBoth(): void {
  emit("player://queue", queueSnap());
  emitState();
}

function setPlaying(value: boolean): void {
  playing = value && current() !== null;
  if (playing && !clock) clock = window.setInterval(tick, TICK_MS);
  if (!playing && clock) {
    clearInterval(clock);
    clock = null;
  }
}

function startAt(index: number | null): void {
  currentIndex = index;
  positionMs = 0;
  const track = current();
  if (track) recordPlay(track);
  setPlaying(track !== null);
  emitBoth();
}

function advance(fromUser: boolean): void {
  if (currentIndex === null) return;
  if (!fromUser && repeat === "one") {
    positionMs = 0;
    emitState();
    return;
  }
  const next = currentIndex + 1;
  if (next < entries.length) startAt(next);
  else if (repeat === "all" && entries.length) startAt(0);
  else {
    positionMs = 0;
    setPlaying(false);
    emitState();
  }
}

function tick(): void {
  positionMs += TICK_MS;
  if (positionMs >= durationMs()) advance(false);
  else emitState();
}

function shuffled<T>(list: T[]): T[] {
  const out = [...list];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j]!, out[i]!];
  }
  return out;
}

function recordPlay(track: Track): void {
  db.history = [
    track,
    ...db.history.filter((t) => t.videoId !== track.videoId),
  ].slice(0, 200);
  persist();
}

function upcomingUserEntries(): QueueEntry[] {
  if (currentIndex === null) return [];
  return entries.slice(currentIndex + 1).filter((e) => e.tier === "user");
}

// ---------- handlers ----------

export const handlers: Record<string, (args: any) => unknown> = {
  get_home: () => catalog.getHome(),
  get_home_continuation: () => catalog.getHomeContinuation(),
  get_for_you: (): ForYouPage => {
    const h = catalog.getHome();
    if (!isSignedIn()) {
      return {
        signedIn: false,
        chips: [],
        recapShelves: [],
        mixedShelves: [],
        homeShelves: [],
        historyShelves: [],
        continuation: null,
      };
    }
    return {
      signedIn: true,
      chips: [
        { title: "Energize", params: "mock_energize", selected: false },
        { title: "Relax", params: "mock_relax", selected: false },
        { title: "Workout", params: "mock_workout", selected: false },
        { title: "Focus", params: "mock_focus", selected: false },
      ],
      recapShelves: [],
      mixedShelves: h.shelves.slice(0, 1),
      homeShelves: h.shelves.slice(1),
      historyShelves: [],
      continuation: null,
    };
  },
  get_charts: () => clone<HomePage>(home).shelves.slice(0, 2),
  get_explore: () => catalog.getExplore(),
  get_browse: ({ fallbackTitle }: { fallbackTitle: string | null }) =>
    catalog.getBrowse(fallbackTitle),
  search_catalog: () => clone<SearchResults>(search),
  search_suggestions: () => clone<Suggestions>(suggestions),
  get_album: () => clone<AlbumPage>(album),
  get_artist: () => clone<ArtistPage>(artist),
  get_playlist: ({ id }: { id: string }) =>
    id.startsWith("local_") || id.startsWith("VLmock_")
      ? localPlaylistPage(findPlaylist(id))
      : clone<PlaylistPage>(playlist),
  search_spotify_import_songs: () => clone<SearchResults>(search).songs,
  spotify_playlist_source: ({ id }: { id: string }) =>
    db.playlists.find(
      (p) => p.id === id && (id.startsWith("local_") || isSignedIn()),
    )?.spotifySource ?? null,
  spotify_refresh_tracks: ({ id }: { id: string }) =>
    clone<Track[]>(findPlaylist(id).tracks),
  apply_spotify_import: ({ request }: { request: SpotifyImportRequest }) => {
    const {
      targetId,
      sourceTitle,
      destination,
      description,
      tracks,
      expected,
    } = request;
    if (destination === "youtube" && !isSignedIn())
      throw new Error("Sign in to YouTube Music first.");
    const now = Date.now();
    if (targetId) {
      const p = findPlaylist(targetId);
      const current = p.tracks.map((track) => [
        track.videoId,
        track.setVideoId ?? null,
      ]);
      if (JSON.stringify(current) !== JSON.stringify(expected))
        throw new Error("The playlist changed. Preview the refresh again.");
      p.tracks = tracks;
      p.spotifySource = sourceTitle;
      p.updatedAt = now;
      libraryChanged();
      return { id: p.id, warning: null };
    }
    const id = `${destination === "device" ? "local" : "VLmock"}_${crypto.randomUUID()}`;
    db.playlists.unshift({
      id,
      title: sourceTitle,
      description,
      trackCount: tracks.length,
      thumbnail: tracks[0]?.thumbnail ?? null,
      updatedAt: now,
      tracks,
      spotifySource: sourceTitle,
    });
    libraryChanged();
    return { id, warning: null };
  },

  get_library: () => snapshot(),
  get_onboarding: () => ({
    pending: onboardingPending,
    artists: (db.onboardingArtists ?? []).flatMap((id) =>
      db.saved.filter((item) => item.kind === "artist" && item.id === id),
    ),
  }),
  finish_onboarding: ({ artists }: { artists: SavedItem[] }) => {
    if (artists.length) {
      db.onboardingArtists = [...new Set(artists.map(({ id }) => id))];
      for (const item of artists) {
        if (
          !db.saved.some(
            (saved) => saved.kind === "artist" && saved.id === item.id,
          )
        )
          db.saved.unshift(item);
      }
    }
    onboardingPending = false;
    libraryChanged();
  },
  refresh_library: () => snapshot(),
  toggle_like: ({ track }: { track: Track }) => {
    const liked = db.likedSongs.some((t) => t.videoId === track.videoId);
    db.likedSongs = liked
      ? db.likedSongs.filter((t) => t.videoId !== track.videoId)
      : [track, ...db.likedSongs];
    libraryChanged();
    return !liked;
  },
  is_liked: ({ videoId }: { videoId: string }) =>
    db.likedSongs.some((t) => t.videoId === videoId),
  toggle_save_item: ({ item }: { item: SavedItem }) => {
    const saved = db.saved.some(
      (s) => s.kind === item.kind && s.id === item.id,
    );
    db.saved = saved
      ? db.saved.filter((s) => !(s.kind === item.kind && s.id === item.id))
      : [item, ...db.saved];
    libraryChanged();
    return !saved;
  },
  is_saved_item: ({ kind, id }: { kind: string; id: string }) =>
    db.saved.some((s) => s.kind === kind && s.id === id),
  create_playlist: ({
    title,
    description,
  }: {
    title: string;
    description: string | null;
  }) => {
    const now = Date.now();
    const p: LocalPlaylist = {
      id: `local_${now}`,
      title,
      description,
      trackCount: 0,
      thumbnail: null,
      updatedAt: now,
      tracks: [],
    };
    db.playlists = [p, ...db.playlists];
    libraryChanged();
    return summary(p);
  },
  rename_playlist: ({ id, title }: { id: string; title: string }) => {
    const p = findPlaylist(id);
    p.title = title;
    p.updatedAt = Date.now();
    libraryChanged();
  },
  delete_playlist: ({ id }: { id: string }) => {
    db.playlists = db.playlists.filter((p) => p.id !== id);
    libraryChanged();
  },
  add_to_playlist: ({
    playlistId,
    track,
  }: {
    playlistId: string;
    track: Track;
  }) => {
    const p = findPlaylist(playlistId);
    p.tracks.push(track);
    p.updatedAt = Date.now();
    libraryChanged();
  },
  remove_from_playlist: ({
    playlistId,
    videoId,
  }: {
    playlistId: string;
    videoId: string;
  }) => {
    const p = findPlaylist(playlistId);
    p.tracks = p.tracks.filter((t) => t.videoId !== videoId);
    p.updatedAt = Date.now();
    libraryChanged();
  },

  auth_get_state: () => authState(),
  auth_open_login: () => {
    loginInProgress = true;
    const state = authState();
    emit("auth://changed", state);
    return state;
  },
  auth_check_login: () => (loginInProgress ? setSignedIn(true) : authState()),
  auth_cancel_login: () => {
    loginInProgress = false;
    const state = authState();
    emit("auth://changed", state);
    return state;
  },
  auth_sign_out: () => setSignedIn(false),

  get_recent_searches: () => [...db.recentSearches],
  add_recent_search: ({ query }: { query: string }) => {
    const q = query.trim();
    if (q)
      db.recentSearches = [
        q,
        ...db.recentSearches.filter((s) => s !== q),
      ].slice(0, 20);
    persist();
    return [...db.recentSearches];
  },
  remove_recent_search: ({ query }: { query: string }) => {
    db.recentSearches = db.recentSearches.filter((s) => s !== query);
    persist();
    return [...db.recentSearches];
  },
  clear_recent_searches: () => {
    db.recentSearches = [];
    persist();
  },
  record_play: ({ track }: { track: Track }) => recordPlay(track),
  get_recent_history: () => clone<Track[]>(db.history),
  clear_play_history: () => {
    db.history = [];
    persist();
  },
  clear_lyrics_cache: () => 0,
  get_lyrics: () => clone<LyricsResult>(lyrics),

  player_get_state: (): PlayerHydration => ({
    state: stateSnap(),
    queue: queueSnap(),
  }),
  player_play_context: ({
    tracks,
    startIndex,
    sourceTitle: title,
  }: {
    tracks: Track[];
    startIndex: number;
    sourceTitle: string;
  }) => {
    const user = keepQueued ? upcomingUserEntries() : [];
    const start = Math.min(
      Math.max(startIndex, 0),
      Math.max(tracks.length - 1, 0),
    );
    let context = tracks.map((t) => entry(t, "context"));
    if (shuffle && context.length) {
      const first = context[start]!;
      context = [first, ...shuffled(context.filter((e) => e !== first))];
      entries = [context[0]!, ...user, ...context.slice(1)];
      sourceTitle = title;
      startAt(0);
      return;
    }
    entries = [
      ...context.slice(0, start + 1),
      ...user,
      ...context.slice(start + 1),
    ];
    sourceTitle = title;
    startAt(context.length ? start : null);
  },
  player_play_track: ({
    track,
    sourceTitle: title,
  }: {
    track: Track;
    sourceTitle: string;
  }) => {
    entries = [
      entry(track, "context"),
      ...(keepQueued ? upcomingUserEntries() : []),
    ];
    sourceTitle = title;
    startAt(0);
  },
  player_enqueue: ({
    track,
    playNext,
  }: {
    track: Track;
    playNext: boolean;
  }) => {
    const e = entry(track, "user");
    if (currentIndex === null) {
      entries = [...entries, e];
      startAt(entries.length - 1);
      return;
    }
    if (playNext) entries.splice(currentIndex + 1, 0, e);
    else if (playNextInOrder) {
      let at = currentIndex + 1;
      while (at < entries.length && entries[at]!.tier === "user") at++;
      entries.splice(at, 0, e);
    } else {
      entries.push(e);
    }
    entries = [...entries];
    emit("player://queue", queueSnap());
  },
  player_jump: ({ index }: { index: number }) => {
    if (index >= 0 && index < entries.length) startAt(index);
  },
  player_remove_queue_item: ({ index }: { index: number }) => {
    if (index < 0 || index >= entries.length) return;
    entries = entries.filter((_, i) => i !== index);
    if (currentIndex === null) return emitBoth();
    if (index < currentIndex) currentIndex--;
    else if (index === currentIndex) {
      if (!entries.length) {
        startAt(null);
        return;
      }
      startAt(Math.min(currentIndex, entries.length - 1));
      return;
    }
    emitBoth();
  },
  player_toggle_play: () => {
    setPlaying(!playing);
    emitState();
  },
  player_pause: () => {
    setPlaying(false);
    emitState();
  },
  player_resume: () => {
    setPlaying(true);
    emitState();
  },
  player_stop: () => {
    setPlaying(false);
    entries = [];
    currentIndex = null;
    positionMs = 0;
    sourceTitle = "";
    emitBoth();
  },
  player_next: () => advance(true),
  player_previous: () => {
    if (currentIndex === null) return;
    if (positionMs > 3000 || currentIndex === 0) {
      positionMs = 0;
      emitState();
    } else startAt(currentIndex - 1);
  },
  player_seek: ({ positionMs: ms }: { positionMs: number }) => {
    positionMs = Math.min(Math.max(ms, 0), durationMs());
    emitState();
  },
  player_toggle_shuffle: () => {
    if (!shuffle) {
      shuffle = true;
      smartShuffle = false;
      if (currentIndex !== null) {
        const head = entries.slice(0, currentIndex + 1);
        entries = [...head, ...shuffled(entries.slice(currentIndex + 1))];
      }
    } else if (!smartShuffle && smartShuffleEnabled) {
      smartShuffle = true;
    } else {
      shuffle = false;
      smartShuffle = false;
    }
    emitBoth();
  },
  player_cycle_repeat: () => {
    repeat = repeat === "off" ? "all" : repeat === "all" ? "one" : "off";
    emitBoth();
  },
  player_set_autoplay: ({ enabled }: { enabled: boolean }) => {
    autoplay = enabled;
    if (!enabled) {
      entries = entries.filter(
        (e, i) =>
          e.tier !== "autoplay" || (currentIndex !== null && i <= currentIndex),
      );
    }
    emitBoth();
  },
  player_set_crossfade: () => {},
  player_set_shuffle_mode: () => {},
  player_set_keep_queued: ({ keep }: { keep: boolean }) => {
    keepQueued = keep;
  },
  player_set_play_next_in_order: ({ enabled }: { enabled: boolean }) => {
    playNextInOrder = enabled;
  },
  player_reshuffle: () => {
    if (!shuffle || currentIndex === null) return;
    const head = entries.slice(0, currentIndex + 1);
    entries = [...head, ...shuffled(entries.slice(currentIndex + 1))];
    emitBoth();
  },
  player_set_smart_shuffle_enabled: ({ enabled }: { enabled: boolean }) => {
    smartShuffleEnabled = enabled;
    if (!enabled && smartShuffle) {
      smartShuffle = false;
      emitBoth();
    }
  },
  player_set_smart_shuffle_interval: () => {},
  player_select_radio_chip: () => {},
  window_set_always_on_top: () => {},
  player_set_volume: ({
    volume: nextVol,
    muted: nextMuted,
  }: {
    volume: number;
    muted?: boolean;
  }) => {
    volume = Number.isFinite(nextVol) ? Math.min(1, Math.max(0, nextVol)) : 1;
    if (typeof nextMuted === "boolean") muted = nextMuted;
    emit("player://state", stateSnap());
  },
  player_toggle_mute: () => {
    if (muted) {
      muted = false;
      if (volume <= 0) volume = 0.5;
    } else {
      muted = true;
    }
    emit("player://state", stateSnap());
  },
  player_set_po_token: () => null,

  // No BotGuard in plain browsers: a null visitor plus a failing challenge makes
  // `warmPoToken` fall into its silent catch.
  ensure_visitor_data: () => null,
  fetch_botguard_challenge: () => {
    throw new Error("BotGuard is unavailable in browser dev");
  },
  generate_integrity_token: () => {
    throw new Error("BotGuard is unavailable in browser dev");
  },
};
