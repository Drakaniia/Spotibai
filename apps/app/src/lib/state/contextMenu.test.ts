import { beforeEach, describe, expect, it } from "vitest";
import type { MusicItem, Track } from "$lib/ipc";
import { contextMenu, resolveTrackShortcut } from "./contextMenu.svelte";

const sampleTrack: Track = {
  videoId: "vid-1",
  title: "Song One",
  artists: [{ id: "art-1", name: "Artist One" }],
  album: { id: "alb-1", name: "Album One" },
  durationSec: 180,
  explicit: false,
  thumbnail: null,
  index: null,
  plays: null,
};

const sampleSongItem: MusicItem = {
  kind: "song",
  id: "vid-2",
  title: "Song Two",
  subtitle: "Artist Two",
  artists: [{ id: "art-2", name: "Artist Two" }],
  album: null,
  thumbnail: null,
  wide: false,
  durationSec: 200,
  explicit: false,
};

const sampleAlbumItem: MusicItem = {
  ...sampleSongItem,
  kind: "album",
  id: "alb-2",
  title: "Album Two",
};

describe("contextMenu", () => {
  beforeEach(() => {
    contextMenu.close();
  });

  it("opens and closes for a track", () => {
    contextMenu.openTrack(sampleTrack, {
      type: "contextmenu",
      clientX: 100,
      clientY: 200,
    } as MouseEvent);
    expect(contextMenu.target?.kind).toBe("track");
    expect(contextMenu.isOpen("track:vid-1")).toBe(true);
    expect(contextMenu.anchor).toEqual({ x: 100, y: 200 });

    contextMenu.close();
    expect(contextMenu.target).toBeNull();
    expect(contextMenu.isOpen("track:vid-1")).toBe(false);
  });

  it("normalizes song and video MusicItems into track targets", () => {
    contextMenu.openItem(
      sampleSongItem,
      { type: "contextmenu", clientX: 10, clientY: 20 } as MouseEvent,
      "k1",
    );
    expect(contextMenu.target?.kind).toBe("track");
    if (contextMenu.target?.kind === "track") {
      expect(contextMenu.target.track.videoId).toBe("vid-2");
    }
    expect(contextMenu.isOpen("k1")).toBe(true);

    contextMenu.openItem(
      sampleAlbumItem,
      { type: "contextmenu", clientX: 30, clientY: 40 } as MouseEvent,
      "k2",
    );
    expect(contextMenu.target?.kind).toBe("item");
    expect(contextMenu.isOpen("k2")).toBe(true);
  });

  it("resolves track menu shortcuts and respects modifiers and missing targets", () => {
    const ev = (
      key: string,
      mods: Partial<Pick<KeyboardEvent, "altKey" | "ctrlKey" | "metaKey">> = {},
    ) => ({
      key,
      altKey: false,
      ctrlKey: false,
      metaKey: false,
      ...mods,
    });
    expect(resolveTrackShortcut(ev("p"), sampleTrack)).toBe("playlist");
    expect(resolveTrackShortcut(ev("L"), sampleTrack)).toBe("like");
    expect(resolveTrackShortcut(ev("q"), sampleTrack)).toBe("queue");
    expect(resolveTrackShortcut(ev("r"), sampleTrack)).toBe("radio");
    expect(resolveTrackShortcut(ev("a", { altKey: true }), sampleTrack)).toBe(
      "artist",
    );
    expect(resolveTrackShortcut(ev("a"), sampleTrack)).toBe("album");
    expect(
      resolveTrackShortcut(ev("a", { ctrlKey: true }), sampleTrack),
    ).toBeNull();
    expect(
      resolveTrackShortcut(ev("a"), { ...sampleTrack, album: null }),
    ).toBeNull();
    expect(
      resolveTrackShortcut(ev("a", { altKey: true }), {
        ...sampleTrack,
        artists: [{ id: null, name: "X" }],
      }),
    ).toBeNull();
  });
});
