import { beforeEach, describe, expect, it, vi } from "vitest";
import type { DownloadsSnapshot, Track } from "$lib/ipc";

const mockState = vi.hoisted(() => ({
  snap: {
    entries: [],
    lists: [],
    settings: {
      quality: "high",
      streamQualityWifi: "highest",
      streamQualityCellular: "medium",
      wifiOnly: false,
      smartDownloads: false,
      smartDownloadLimit: 50,
      smartDownloadMinBattery: 20,
      smartDownloadMixes: false,
      streamDownloadsWhenOnline: false,
      exportCompatibleDownloads: false,
      songCacheLimitMb: 256,
    },
    stats: {
      downloadsBytes: 0,
      downloadsCount: 0,
      cacheBytes: 0,
      cacheCount: 0,
    },
  } as DownloadsSnapshot,
}));

vi.mock("$lib/ipc", () => ({
  api: {
    onDownloadsChanged: vi.fn(async () => () => {}),
    downloadsGetSnapshot: vi.fn(async () => mockState.snap),
    downloadsEnqueueTrack: vi.fn(async (track: Track) => {
      const entry = {
        videoId: track.videoId,
        state: "done" as const,
        bytesDownloaded: 1024,
        totalBytes: 1024,
        filePath: `/tmp/${track.videoId}.m4a`,
        exportedPath: null,
        mimeType: "audio/mp4",
        error: null,
        smartDownload: false,
        addedAt: 1,
        updatedAt: 1,
        track,
      };
      mockState.snap = {
        ...mockState.snap,
        entries: [
          ...mockState.snap.entries.filter((e) => e.videoId !== track.videoId),
          entry,
        ],
      };
      return entry;
    }),
    downloadsEnqueueList: vi.fn(async (list) => {
      mockState.snap = { ...mockState.snap, lists: [list] };
      for (const t of list.tracks) {
        const entry = {
          videoId: t.videoId,
          state: "done" as const,
          bytesDownloaded: 1024,
          totalBytes: 1024,
          filePath: `/tmp/${t.videoId}.m4a`,
          exportedPath: null,
          mimeType: "audio/mp4",
          error: null,
          smartDownload: false,
          addedAt: 1,
          updatedAt: 1,
          track: t,
        };
        mockState.snap.entries = [
          ...mockState.snap.entries.filter((e) => e.videoId !== t.videoId),
          entry,
        ];
      }
    }),
    downloadsSetDeviceConditions: vi.fn(async () => {}),
  },
}));

import { DownloadsState, formatBytes } from "./downloads.svelte";

const sampleTrack = (videoId: string): Track => ({
  videoId,
  title: `Song ${videoId}`,
  artists: [{ name: "Artist", id: null }],
  album: null,
  durationSec: 180,
  explicit: false,
  thumbnail: null,
  index: null,
  plays: null,
});

describe("DownloadsState", () => {
  beforeEach(() => {
    mockState.snap = { ...mockState.snap, entries: [], lists: [] };
  });

  it("enqueues tracks and lists and updates listSummary", async () => {
    const store = new DownloadsState();
    await store.init();
    await store.enqueueTrack(sampleTrack("v1"));
    await store.refresh();
    expect(store.isDone("v1")).toBe(true);

    await store.enqueueList({
      id: "PL1",
      kind: "playlist",
      title: "Offline Mix",
      subtitle: "Playlist",
      thumbnail: null,
      meta: "2 songs",
      tracks: [sampleTrack("v1"), sampleTrack("v2")],
    });
    await store.refresh();
    const summary = store.listSummary([sampleTrack("v1"), sampleTrack("v2")]);
    expect(summary.total).toBe(2);
    expect(summary.done).toBe(2);
    expect(summary.allDone).toBe(true);
    expect(store.listSummaryById("PL1")?.allDone).toBe(true);
    expect(store.listSummaryById("VLPL1")?.allDone).toBe(true);
    expect(store.listSummaryById("missing")).toBeNull();
  });

  it("formats byte counts cleanly", () => {
    expect(formatBytes(512)).toBe("512 B");
    expect(formatBytes(2048)).toBe("2.0 KB");
    expect(formatBytes(3_145_728)).toBe("3.0 MB");
  });
});
