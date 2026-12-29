import { beforeEach, describe, expect, it, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  api: {
    authGetState: vi.fn(),
    authOpenLogin: vi.fn(),
    authCheckLogin: vi.fn(),
    authCancelLogin: vi.fn(),
    authSignOut: vi.fn(),
    onAuthChanged: vi.fn(),
    getLibrary: vi.fn(),
    refreshLibrary: vi.fn(),
    toggleLike: vi.fn(),
    toggleSaveItem: vi.fn(),
    createPlaylist: vi.fn(),
    deletePlaylist: vi.fn(),
    renamePlaylist: vi.fn(),
    addToPlaylist: vi.fn(),
    removeFromPlaylist: vi.fn(),
    onLibraryChanged: vi.fn(),
    playerGetState: vi.fn(),
    playerPlayContext: vi.fn(),
    playerPlayTrack: vi.fn(),
    playerEnqueue: vi.fn(),
    playerJump: vi.fn(),
    playerRemoveQueueItem: vi.fn(),
    playerTogglePlay: vi.fn(),
    playerNext: vi.fn(),
    playerPrevious: vi.fn(),
    playerSeek: vi.fn(),
    playerToggleShuffle: vi.fn(),
    playerCycleRepeat: vi.fn(),
    playerSetVolume: vi.fn().mockResolvedValue(undefined),
    playerToggleMute: vi.fn().mockResolvedValue(undefined),
    onPlayerState: vi.fn(),
    onPlayerQueue: vi.fn(),
  },
  warmPoToken: vi.fn(),
}));

vi.mock("$lib/ipc", () => ({
  api: mocks.api,
  artistLine: (artists: { name: string }[], fallback = "") =>
    artists
      .map((a) => a.name)
      .filter(Boolean)
      .join(", ") || fallback,
}));

vi.mock("$lib/audio/potoken", () => ({
  warmPoToken: mocks.warmPoToken,
}));

import type { LibrarySnapshot, Track } from "$lib/ipc";
import { AuthStore } from "./auth.svelte";
import { LibraryState } from "./library.svelte";
import { formatTime, PlayerState } from "./player.svelte";
import { SettingsState } from "./settings.svelte";

const TRACK: Track = {
  videoId: "abc123",
  title: "Blinding Lights",
  artists: [{ name: "The Weeknd", id: "UC1" }],
  album: { name: "After Hours", id: "MPRE1" },
  durationSec: 200,
  explicit: false,
  thumbnail: null,
  index: 1,
  plays: null,
};

describe("SettingsState", () => {
  const store = new Map<string, string>();
  beforeEach(() => {
    store.clear();
    vi.stubGlobal("localStorage", {
      getItem: (k: string) => store.get(k) ?? null,
      setItem: (k: string, v: string) => store.set(k, v),
      removeItem: (k: string) => store.delete(k),
    });
  });

  it.each([true, false])(
    "defaults Liquid Glass by platform and remembers overrides (mobile=%s)",
    (mobile) => {
      vi.stubGlobal("navigator", { userAgentData: { mobile } });
      try {
        const settings = new SettingsState();
        expect(settings.liquidGlass).toBe(!mobile);
        settings.setLiquidGlass(mobile);
        expect(new SettingsState().liquidGlass).toBe(mobile);
      } finally {
        vi.unstubAllGlobals();
      }
    },
  );

  it("persists appearance toggles and lyrics source ordering", () => {
    const s = new SettingsState();
    s.setPureBlack(false);
    s.setArtworkAccent(false);
    s.setSeedColor("#3478f6");
    s.toggleLyricsSource("lrc-red");
    s.moveLyricsSource("lrclib", -1);

    const reloaded = new SettingsState();
    expect(reloaded.pureBlack).toBe(false);
    expect(reloaded.artworkAccent).toBe(false);
    expect(reloaded.seedColor).toBe("#3478f6");
    expect(reloaded.isLyricsSourceEnabled("lrc-red")).toBe(false);
    expect(reloaded.lyricsOrder.indexOf("lrclib")).toBe(
      reloaded.lyricsOrder.length - 2,
    );

    reloaded.resetLyricsSources();
    expect(reloaded.isLyricsSourceEnabled("lrc-red")).toBe(true);
    expect(reloaded.lyricsOrder[0]).toBe("lrc-red");
  });
});

describe("PlayerState", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("mirrors state snapshots, bumps discontinuity on seek/track change, and formats time", () => {
    mocks.api.playerSeek.mockResolvedValue(undefined);
    const p = new PlayerState();
    p.applyState({
      currentTrack: TRACK,
      currentIndex: 0,
      playing: true,
      buffering: false,
      positionMs: 12_000,
      durationMs: 200_000,
      sourceTitle: "After Hours",
      shuffle: false,
      repeat: "off",
      error: null,
      volume: 1,
      muted: false,
      streamInfo: null,
      live: false,
      shuffleMode: "off",
      smartShuffleAvailable: false,
      autoplay: false,
      sleepTimer: {
        mode: "off",
        endsAtMs: null,
        remainingMs: null,
        windDown: 0,
      },
      loudnessGainDb: null,
    });
    expect(p.track?.videoId).toBe("abc123");
    expect(p.artistText).toBe("The Weeknd");
    expect(p.discontinuity).toBe(1);

    p.seek(42);
    expect(p.positionMs).toBe(42_000);
    expect(p.discontinuity).toBe(2);
    expect(mocks.api.playerSeek).toHaveBeenCalledWith(42_000);

    expect(formatTime(0)).toBe("0:00");
    expect(formatTime(125.9)).toBe("2:05");
    expect(formatTime(4500)).toBe("1:15:00");

    p.setVolume(0.4, { muted: false, persist: false });
    expect(p.volume).toBe(0.4);
    expect(p.effectiveVolume).toBe(0.4);
    expect(mocks.api.playerSetVolume).toHaveBeenCalledWith(0.4, false, false);

    p.toggleMute();
    expect(p.muted).toBe(true);
    expect(p.effectiveVolume).toBe(0);
    expect(mocks.api.playerToggleMute).toHaveBeenCalledTimes(1);

    p.setVolume(0, { muted: true, persist: true });
    p.toggleMute();
    expect(p.muted).toBe(false);
    expect(p.volume).toBe(0.5);
  });

  it("formats audio quality badges for lossless FLAC and compressed streams", () => {
    const p = new PlayerState();
    p.audioInfo = {
      codec: "FLAC",
      kbps: 1411,
      sampleRate: 44100,
      bitDepth: 24,
      lossless: true,
      sourceLabel: "Local file",
    };
    expect(p.audioBadge).toEqual({
      label: "FLAC · 24-bit/44.1 kHz · Local file",
      lossless: true,
    });

    p.audioInfo = {
      codec: "OPUS",
      kbps: 160,
      sampleRate: 48000,
      bitDepth: null,
      lossless: false,
      sourceLabel: "Stream",
    };
    expect(p.audioBadge).toEqual({
      label: "OPUS · 160 kbps · 48 kHz",
      lossless: false,
    });
  });
});

describe("AuthStore", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("hydrates auth state and clears account on sign out", async () => {
    mocks.api.onAuthChanged.mockResolvedValue(() => {});
    mocks.api.authGetState.mockResolvedValue({
      signedIn: true,
      account: { name: "Tester", email: "t@example.com", thumbnail: null },
      loginInProgress: false,
      error: null,
    });
    mocks.api.authSignOut.mockResolvedValue({
      signedIn: false,
      account: null,
      loginInProgress: false,
      error: null,
    });

    const auth = new AuthStore();
    await auth.init();
    expect(auth.signedIn).toBe(true);
    expect(auth.account?.name).toBe("Tester");

    await auth.signOut();
    expect(auth.signedIn).toBe(false);
    expect(auth.account).toBeNull();
  });
});

describe("LibraryState", () => {
  beforeEach(() => {
    vi.clearAllMocks();
  });

  it("normalizes VL playlist ids and tracks liked songs", async () => {
    const snap: LibrarySnapshot = {
      isRemote: true,
      likedSongs: [TRACK],
      savedAlbums: [],
      savedArtists: [],
      savedPlaylists: [
        {
          kind: "playlist",
          id: "VLPL999",
          title: "Mix",
          subtitle: "",
          thumbnail: null,
        },
      ],
      localPlaylists: [],
    };
    mocks.api.onLibraryChanged.mockResolvedValue(() => {});
    mocks.api.getLibrary.mockResolvedValue(snap);

    const lib = new LibraryState();
    await lib.init();
    expect(lib.isLiked("abc123")).toBe(true);
    expect(lib.isLiked("other")).toBe(false);
    expect(lib.isSaved("playlist", "PL999")).toBe(true);
    expect(lib.isSaved("playlist", "VLPL999")).toBe(true);

    mocks.api.getLibrary.mockResolvedValue({
      ...snap,
      likedSongs: [{ ...TRACK, videoId: "other" }],
    });
    await lib.refresh();
    expect(lib.isLiked("abc123")).toBe(false);
    expect(lib.isLiked("other")).toBe(true);
  });

  it("toggles likes optimistically without refetching the library", async () => {
    const snap: LibrarySnapshot = {
      isRemote: true,
      likedSongs: [],
      savedAlbums: [],
      savedArtists: [],
      savedPlaylists: [],
      localPlaylists: [],
    };
    const listener: { cb?: (s: LibrarySnapshot) => void } = {};
    mocks.api.onLibraryChanged.mockImplementation(async (cb) => {
      listener.cb = cb;
      return () => {};
    });
    mocks.api.getLibrary.mockResolvedValue(snap);

    let resolveLike!: (v: boolean) => void;
    mocks.api.toggleLike.mockImplementation(
      () => new Promise<boolean>((r) => (resolveLike = r)),
    );

    const lib = new LibraryState();
    await lib.init();
    expect(lib.isLiked(TRACK.videoId)).toBe(false);

    const pending = lib.toggleLike(TRACK);
    expect(lib.isLiked(TRACK.videoId)).toBe(true);
    expect(mocks.api.getLibrary).toHaveBeenCalledTimes(1);

    // A stale server snapshot while in flight must not revert the optimistic like.
    listener.cb?.(snap);
    expect(lib.isLiked(TRACK.videoId)).toBe(true);

    resolveLike(true);
    await expect(pending).resolves.toBe(true);
    expect(lib.isLiked(TRACK.videoId)).toBe(true);
    expect(mocks.api.getLibrary).toHaveBeenCalledTimes(1);
  });

  it("rolls back optimistic like on error", async () => {
    const snap: LibrarySnapshot = {
      isRemote: true,
      likedSongs: [],
      savedAlbums: [],
      savedArtists: [],
      savedPlaylists: [],
      localPlaylists: [],
    };
    mocks.api.onLibraryChanged.mockResolvedValue(() => {});
    mocks.api.getLibrary.mockResolvedValue(snap);
    mocks.api.toggleLike.mockRejectedValue(new Error("offline"));

    const lib = new LibraryState();
    await lib.init();

    const pending = lib.toggleLike(TRACK);
    expect(lib.isLiked(TRACK.videoId)).toBe(true);

    await expect(pending).rejects.toThrow("offline");
    expect(lib.isLiked(TRACK.videoId)).toBe(false);
  });

  it("serializes rapid toggles for the same track", async () => {
    const snap: LibrarySnapshot = {
      isRemote: true,
      likedSongs: [],
      savedAlbums: [],
      savedArtists: [],
      savedPlaylists: [],
      localPlaylists: [],
    };
    mocks.api.onLibraryChanged.mockResolvedValue(() => {});
    mocks.api.getLibrary.mockResolvedValue(snap);

    const resolvers: Array<(v: boolean) => void> = [];
    mocks.api.toggleLike.mockImplementation(
      () => new Promise<boolean>((r) => resolvers.push(r)),
    );

    const lib = new LibraryState();
    await lib.init();

    const first = lib.toggleLike(TRACK);
    expect(lib.isLiked(TRACK.videoId)).toBe(true);
    const second = lib.toggleLike(TRACK);
    expect(lib.isLiked(TRACK.videoId)).toBe(false);
    expect(mocks.api.toggleLike).toHaveBeenCalledTimes(1);

    resolvers[0]!(true);
    await Promise.resolve();
    await Promise.resolve();
    expect(mocks.api.toggleLike).toHaveBeenCalledTimes(2);

    resolvers[1]!(false);
    await expect(first).resolves.toBe(false);
    await expect(second).resolves.toBe(false);
    expect(lib.isLiked(TRACK.videoId)).toBe(false);
  });
});
