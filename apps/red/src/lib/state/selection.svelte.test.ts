import { describe, expect, it, vi } from "vitest";
import type { Track } from "$lib/ipc";
import { SelectionState } from "./selection.svelte";

const sampleTrack: Track = {
  videoId: "vid1",
  setVideoId: "set1",
  title: "Song",
  artists: [],
  album: null,
  durationSec: 180,
  thumbnail: null,
  explicit: false,
  index: 1,
  plays: null,
};

describe("SelectionState", () => {
  it("registers and unregisters removers in place without replacing the map", () => {
    const state = new SelectionState();
    const onremove = vi.fn();
    const mapRef = state.listRemovers;

    const cleanup = state.registerRemover("set1", onremove);
    expect(state.listRemovers).toBe(mapRef);
    state.toggle(sampleTrack);
    expect(state.canRemoveAll).toBe(true);

    const newer = vi.fn();
    state.registerRemover("set1", newer);
    cleanup?.();
    expect(state.listRemovers.get("set1")).toBe(newer);

    state.clear();
    state.listRemovers.delete("set1");
    state.toggle(sampleTrack);
    expect(state.canRemoveAll).toBe(false);
  });
});
