import {
  callBackend,
  type DownloadEntry,
  type DownloadQuality,
  type DownloadsSnapshot,
  type ToastLevel,
} from "./downloadsBridge";

export type NotifyFn = (message: string, level?: ToastLevel) => void;
export type SnapshotFn = (snap: DownloadsSnapshot) => void;

export interface DownloadSettingsPatch {
  quality?: DownloadQuality;
  saveOpusAsOgg?: boolean;
  wifiOnly?: boolean;
  smartDownloads?: boolean;
  smartDownloadLimit?: number;
  concurrency?: number;
}

export async function setQueuePaused(
  next: boolean,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>("set_paused", {
      paused: next,
    });
    onSnapshotUpdate(snap);
    onNotify(next ? "Downloads paused" : "Downloads resumed", "ok");
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Could not update queue state",
      "error",
    );
  }
}

export async function removeSingleEntry(
  videoId: string,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>("cancel_or_remove", {
      videoId,
    });
    onSnapshotUpdate(snap);
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Remove failed", "error");
  }
}

export async function removeManyEntries(
  videoIds: string[],
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
  onCleared: () => void,
): Promise<void> {
  try {
    const res = await callBackend<{
      removed: number;
      snapshot: DownloadsSnapshot;
    }>("remove_many", { videoIds });
    onSnapshotUpdate(res.snapshot);
    onCleared();
    onNotify(
      `Removed ${res.removed} ${res.removed === 1 ? "item" : "items"}`,
      "ok",
    );
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Bulk remove failed",
      "error",
    );
  }
}

export async function retrySingleEntry(
  videoId: string,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>("retry", { videoId });
    onSnapshotUpdate(snap);
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Retry failed", "error");
  }
}

export async function retryManyEntries(
  videoIds: string[],
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
  onCleared: () => void,
): Promise<void> {
  try {
    const res = await callBackend<{
      retried: number;
      snapshot: DownloadsSnapshot;
    }>("retry_many", { videoIds });
    onSnapshotUpdate(res.snapshot);
    onCleared();
    onNotify(
      res.retried > 0
        ? `Retrying ${res.retried} tracks`
        : "No failed items selected",
      "ok",
    );
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Retry failed", "error");
  }
}

export async function retryAllFailed(onNotify: NotifyFn): Promise<void> {
  try {
    const res = await callBackend<{ retried: number }>("retry_failed");
    onNotify(
      res.retried > 0
        ? `Retrying ${res.retried} tracks`
        : "No failed downloads",
      "ok",
    );
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Retry failed", "error");
  }
}

export async function clearAllFailed(onNotify: NotifyFn): Promise<void> {
  try {
    const res = await callBackend<{ removed: number }>("clear_failed");
    onNotify(`Cleared ${res.removed} failed`, "ok");
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Clear failed error",
      "error",
    );
  }
}

export async function cancelAllActive(onNotify: NotifyFn): Promise<void> {
  try {
    const res = await callBackend<{ cancelled: number }>("cancel_all");
    onNotify(`Cancelled ${res.cancelled} downloads`, "ok");
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Cancel all failed", "error");
  }
}

export async function clearAllCompleted(onNotify: NotifyFn): Promise<void> {
  try {
    const res = await callBackend<{ removed: number }>("clear_completed");
    onNotify(`Cleared ${res.removed} completed`, "ok");
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Clear completed failed",
      "error",
    );
  }
}

export async function removeSavedList(
  id: string,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>("remove_list", { id });
    onSnapshotUpdate(snap);
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Remove list failed",
      "error",
    );
  }
}

export async function saveDownloadSettings(
  patch: DownloadSettingsPatch,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>(
      "update_settings",
      patch as Record<string, unknown>,
    );
    onSnapshotUpdate(snap);
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Failed to save settings",
      "error",
    );
  }
}

export async function clearAudioCache(
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const res = await callBackend<{
      cleared: number;
      snapshot: DownloadsSnapshot;
    }>("clear_cache");
    onSnapshotUpdate(res.snapshot);
    onNotify("Audio cache cleared", "ok");
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Could not clear cache",
      "error",
    );
  }
}

export async function updateDownloadsDir(
  path: string | null,
  onSnapshotUpdate: SnapshotFn,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const snap = await callBackend<DownloadsSnapshot>("set_downloads_dir", {
      path,
    });
    onSnapshotUpdate(snap);
    onNotify(
      path ? "Downloads folder updated" : "Reset to default downloads folder",
      "ok",
    );
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Could not update folder",
      "error",
    );
  }
}

export async function openDownloadsFolder(
  videoId: string | undefined,
  onNotify: NotifyFn,
): Promise<void> {
  try {
    const res = await callBackend<{ opened: boolean; path: string }>(
      "open_folder",
      {
        videoId: videoId ?? null,
      },
    );
    if (!res.opened) {
      onNotify(`Saved in: ${res.path}`, "ok");
    }
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Could not open folder",
      "error",
    );
  }
}

export function progressPct(entry: DownloadEntry): number {
  if (entry.state === "done") return 100;
  if (!entry.totalBytes || entry.totalBytes <= 0) return 0;
  return Math.min(
    100,
    Math.round((entry.bytesDownloaded / entry.totalBytes) * 100),
  );
}
