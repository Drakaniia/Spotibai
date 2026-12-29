import type {
  DownloadEntry,
  DownloadSettings,
  DownloadedList,
  DownloadsSnapshot,
  Track,
} from "../../index";
import { emit as emitMockEvent } from "../bus";

let settings: DownloadSettings = {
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
};

const entries = new Map<string, DownloadEntry>();
const lists = new Map<string, DownloadedList>();

function snapshot(): DownloadsSnapshot {
  const list = [...entries.values()].sort((a, b) => b.addedAt - a.addedAt);
  const done = list.filter((e) => e.state === "done");
  return {
    entries: list,
    lists: [...lists.values()].sort((a, b) => b.addedAt - a.addedAt),
    settings,
    stats: {
      downloadsBytes: done.reduce((acc, e) => acc + e.bytesDownloaded, 0),
      downloadsCount: done.length,
      cacheBytes: 0,
      cacheCount: 0,
    },
  };
}

function makeDoneEntry(track: Track): DownloadEntry {
  const now = Date.now();
  return {
    videoId: track.videoId,
    state: "done",
    bytesDownloaded: 3_400_000,
    totalBytes: 3_400_000,
    filePath: `/mock/downloads/${track.videoId}.m4a`,
    exportedPath: null,
    mimeType: "audio/mp4",
    error: null,
    smartDownload: false,
    addedAt: now,
    updatedAt: now,
    track,
  };
}

export const handlers = {
  downloads_get_snapshot: () => snapshot(),
  downloads_enqueue_track: ({ track }: { track: Track }) => {
    const entry = makeDoneEntry(track);
    entries.set(track.videoId, entry);
    emitMockEvent("downloads://changed", snapshot());
    return entry;
  },
  downloads_enqueue_list: ({ list }: { list: DownloadedList }) => {
    lists.set(list.id, list);
    for (const track of list.tracks) {
      if (track.videoId) entries.set(track.videoId, makeDoneEntry(track));
    }
    emitMockEvent("downloads://changed", snapshot());
  },
  downloads_retry_track: ({ videoId }: { videoId: string }) => {
    const existing = entries.get(videoId);
    if (existing) {
      entries.set(videoId, makeDoneEntry(existing.track));
      emitMockEvent("downloads://changed", snapshot());
    }
  },
  downloads_remove_track: ({ videoId }: { videoId: string }) => {
    entries.delete(videoId);
    emitMockEvent("downloads://changed", snapshot());
  },
  downloads_remove_list: ({ id }: { id: string }) => {
    const list = lists.get(id);
    lists.delete(id);
    if (list) {
      const referenced = new Set(
        [...lists.values()].flatMap((l) => l.tracks.map((t) => t.videoId)),
      );
      for (const track of list.tracks) {
        if (!referenced.has(track.videoId)) entries.delete(track.videoId);
      }
    }
    emitMockEvent("downloads://changed", snapshot());
  },
  downloads_get_list: ({ id }: { id: string }) => lists.get(id) ?? null,
  downloads_update_settings: ({
    settings: next,
  }: {
    settings: DownloadSettings;
  }) => {
    settings = { ...next };
    emitMockEvent("downloads://changed", snapshot());
    return settings;
  },
  downloads_run_smart_now: () => 0,
  downloads_clear_cache: () => {
    const snap = snapshot();
    emitMockEvent("downloads://changed", snap);
    return snap.stats;
  },
  downloads_set_device_conditions: () => {},
};
