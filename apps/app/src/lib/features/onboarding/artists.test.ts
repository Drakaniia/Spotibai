import { describe, expect, it } from "vitest";
import type { SavedItem, Track } from "$lib/ipc";
import { artistShelf } from "./artists";

const pick: SavedItem = {
  kind: "artist",
  id: "a",
  title: "Artist A",
  subtitle: "Artist",
  thumbnail: null,
};

function track(videoId: string): Track {
  return {
    videoId,
    title: videoId,
    artists: [],
    album: null,
    thumbnail: null,
    durationSec: null,
    explicit: false,
    index: null,
    plays: null,
  };
}

describe("artistShelf", () => {
  it("interleaves tracks across artists and deduplicates collaborations", () => {
    const other = { ...pick, id: "b", title: "Artist B" };
    const songs = [
      [track("shared"), track("a2")],
      [track("shared"), track("b2")],
    ];
    const shelf = artistShelf([pick, other], songs);
    expect(shelf?.items.map((item) => item.id)).toEqual(["shared", "a2", "b2"]);
  });

  it("links to the picked artists when their tracks cannot load", () => {
    expect(artistShelf([pick], [[]])).toMatchObject({
      layout: "circle",
      items: [pick],
    });
    expect(artistShelf([], [])).toBeNull();
  });
});
