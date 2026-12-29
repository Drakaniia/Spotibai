import { beforeEach, describe, expect, it } from "vitest";
import { MAX_PINS, PinsState } from "./pins.svelte";

describe("PinsState", () => {
  beforeEach(() => {
    const store = new Map<string, string>();
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      value: {
        getItem: (k: string) => store.get(k) ?? null,
        setItem: (k: string, v: string) => store.set(k, v),
        removeItem: (k: string) => store.delete(k),
        clear: () => store.clear(),
      },
    });
  });

  it("pins, unpins, normalizes VL prefix, and enforces MAX_PINS", () => {
    const state = new PinsState();
    for (let i = 0; i < MAX_PINS; i++) {
      const res = state.toggle({
        kind: "playlist",
        id: `PL${i}`,
        title: `List ${i}`,
        subtitle: "Playlist",
        thumbnail: null,
      });
      expect(res).toEqual({ pinned: true, limitReached: false });
    }

    expect(state.isPinned("playlist", "VLPL0")).toBe(true);
    expect(state.rank("playlist", "VLPL2")).toBe(2);

    const over = state.toggle({
      kind: "album",
      id: "ALB_EXTRA",
      title: "Extra",
      subtitle: "Album",
      thumbnail: null,
    });
    expect(over).toEqual({ pinned: false, limitReached: true });
    expect(state.items).toHaveLength(MAX_PINS);

    const removed = state.toggle({
      kind: "playlist",
      id: "VLPL0",
      title: "List 0",
      subtitle: "Playlist",
      thumbnail: null,
    });
    expect(removed).toEqual({ pinned: false, limitReached: false });
    expect(state.isPinned("playlist", "PL0")).toBe(false);
  });
});
