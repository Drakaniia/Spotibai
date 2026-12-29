import {
  api,
  type DownloadEntry,
  type DownloadSettings,
  type DownloadedList,
  type DownloadsSnapshot,
  type Track,
} from "$lib/ipc";

const DEFAULT_SETTINGS: DownloadSettings = {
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

const EMPTY: DownloadsSnapshot = {
  entries: [],
  lists: [],
  settings: DEFAULT_SETTINGS,
  stats: {
    downloadsBytes: 0,
    downloadsCount: 0,
    cacheBytes: 0,
    cacheCount: 0,
  },
};

export interface ListDownloadSummary {
  total: number;
  done: number;
  active: number;
  failed: number;
  allDone: boolean;
  anyActive: boolean;
}

export class DownloadsState {
  snapshot = $state<DownloadsSnapshot>(EMPTY);
  loaded = $state(false);
  #listening = false;
  #conditionsBound = false;

  readonly entriesById = $derived(
    new Map<string, DownloadEntry>(
      this.snapshot.entries.map((e) => [e.videoId, e]),
    ),
  );
  readonly listsById = $derived(
    new Map<string, DownloadedList>(this.snapshot.lists.map((l) => [l.id, l])),
  );
  readonly doneEntries = $derived(
    this.snapshot.entries.filter((e) => e.state === "done"),
  );
  readonly activeEntries = $derived(
    this.snapshot.entries.filter(
      (e) => e.state === "queued" || e.state === "downloading",
    ),
  );
  readonly failedEntries = $derived(
    this.snapshot.entries.filter((e) => e.state === "failed"),
  );

  async init() {
    if (!this.#listening) {
      this.#listening = true;
      try {
        await api.onDownloadsChanged((snap) => {
          this.snapshot = snap;
          this.loaded = true;
        });
      } catch {
        // Browser preview without Tauri runtime.
      }
    }
    this.bindDeviceConditions();
    await this.refresh();
  }

  async refresh() {
    try {
      this.snapshot = await api.downloadsGetSnapshot();
    } catch {
      // Keep empty state in non-Tauri environments.
    } finally {
      this.loaded = true;
    }
  }

  entry(videoId: string): DownloadEntry | undefined {
    return this.entriesById.get(videoId);
  }

  isDone(videoId: string): boolean {
    return this.entriesById.get(videoId)?.state === "done";
  }

  list(id: string): DownloadedList | undefined {
    return this.listsById.get(id) ?? this.listsById.get(id.replace(/^VL/, ""));
  }

  listSummaryById(id: string): ListDownloadSummary | null {
    const found = this.list(id);
    return found ? this.listSummary(found.tracks) : null;
  }

  listSummary(tracks: Track[]): ListDownloadSummary {
    let total = 0;
    let done = 0;
    let active = 0;
    let failed = 0;
    const seen = new Set<string>();
    for (const t of tracks) {
      if (!t.videoId || seen.has(t.videoId)) continue;
      seen.add(t.videoId);
      total += 1;
      const st = this.entriesById.get(t.videoId)?.state;
      if (st === "done") done += 1;
      else if (st === "queued" || st === "downloading") active += 1;
      else if (st === "failed") failed += 1;
    }
    return {
      total,
      done,
      active,
      failed,
      allDone: total > 0 && done === total,
      anyActive: active > 0,
    };
  }

  async enqueueTrack(track: Track) {
    await api.downloadsEnqueueTrack(track);
  }

  async enqueueList(list: Omit<DownloadedList, "addedAt">) {
    await api.downloadsEnqueueList({ ...list, addedAt: Date.now() });
  }

  async retryTrack(videoId: string) {
    await api.downloadsRetryTrack(videoId);
  }

  async removeTrack(videoId: string) {
    await api.downloadsRemoveTrack(videoId);
  }

  async removeList(id: string) {
    await api.downloadsRemoveList(id);
  }

  async updateSettings(patch: Partial<DownloadSettings>) {
    const next: DownloadSettings = { ...this.snapshot.settings, ...patch };
    const saved = await api.downloadsUpdateSettings(next);
    this.snapshot = { ...this.snapshot, settings: saved };
    return saved;
  }

  async runSmartNow() {
    return await api.downloadsRunSmartNow();
  }

  async clearCache() {
    const stats = await api.downloadsClearCache();
    this.snapshot = { ...this.snapshot, stats };
    return stats;
  }

  private bindDeviceConditions() {
    if (this.#conditionsBound || typeof window === "undefined") return;
    this.#conditionsBound = true;
    const sync = async () => {
      try {
        const nav = navigator as Navigator & {
          connection?: {
            type?: string;
            saveData?: boolean;
            addEventListener?: (t: string, cb: () => void) => void;
          };
          getBattery?: () => Promise<{
            level: number;
            charging: boolean;
            addEventListener?: (t: string, cb: () => void) => void;
          }>;
        };
        const connType = nav.connection?.type;
        const onWifi =
          connType === undefined ||
          connType === "wifi" ||
          connType === "ethernet";
        let batteryPct = 100;
        let charging = true;
        if (nav.getBattery) {
          const bat = await nav.getBattery();
          batteryPct = Math.round(bat.level * 100);
          charging = bat.charging;
        }
        await api.downloadsSetDeviceConditions(onWifi, batteryPct, charging);
      } catch {
        // Desktop / unsupported navigator APIs default to allowed.
      }
    };
    void sync();
    window.addEventListener("online", () => void sync());
  }
}

export const downloads = new DownloadsState();

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(1)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}
