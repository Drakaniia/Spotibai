export type DownloadState = "queued" | "downloading" | "done" | "failed";
export type DownloadQuality = "low" | "medium" | "high" | "highest";

export interface ArtistRef {
  name: string;
  id: string | null;
}

export interface AlbumRef {
  name: string;
  id: string | null;
}

export interface Track {
  videoId: string;
  title: string;
  artists: ArtistRef[];
  album?: AlbumRef | null;
  durationSec?: number | null;
  explicit: boolean;
  thumbnail?: string | null;
  index?: number | null;
  plays?: string | null;
}

export interface MusicItem {
  kind: string;
  id: string;
  title: string;
  subtitle: string;
  artists: ArtistRef[];
  album?: AlbumRef | null;
  thumbnail?: string | null;
  wide: boolean;
  durationSec?: number | null;
  explicit: boolean;
}

export interface DownloadEntry {
  videoId: string;
  state: DownloadState;
  bytesDownloaded: number;
  totalBytes?: number | null;
  filePath?: string | null;
  mimeType?: string | null;
  error?: string | null;
  smartDownload: boolean;
  addedAt: number;
  updatedAt: number;
  track: Track;
}

export interface DownloadedList {
  id: string;
  kind: string;
  title: string;
  subtitle: string;
  thumbnail?: string | null;
  meta: string;
  tracks: Track[];
  addedAt: number;
}

export interface DownloadSettings {
  quality: DownloadQuality;
  saveOpusAsOgg: boolean;
  wifiOnly?: boolean;
  smartDownloads?: boolean;
  smartDownloadLimit?: number;
}

export interface StorageStats {
  downloadsBytes: number;
  downloadsCount: number;
  cacheBytes: number;
  cacheCount: number;
}

export interface DownloadsSnapshot {
  entries: DownloadEntry[];
  lists: DownloadedList[];
  settings: DownloadSettings;
  stats: StorageStats;
  concurrency: number;
  paused?: boolean;
  downloadsDir: string;
  defaultDownloadsDir?: string;
  platform: "desktop" | "android";
  matchingCount: number;
}

export interface PreviewTrack {
  key: string;
  title: string;
  artist: string;
  album?: string | null;
  durationSec?: number | null;
  thumbnail?: string | null;
  track?: Track | null;
  source: "spotify" | "youtube";
}

export interface ResolvedPreview {
  kind: string;
  id: string;
  title: string;
  subtitle: string;
  thumbnail?: string | null;
  source: "spotify" | "youtube";
  tracks: PreviewTrack[];
}

export interface SearchResponse {
  songs: MusicItem[];
  albums: MusicItem[];
  playlists: MusicItem[];
}

export type ToastLevel = "ok" | "warn" | "error";

type BridgeEvent =
  | { type: "reply"; id: string; ok: true; data: unknown }
  | { type: "reply"; id: string; ok: false; error: string }
  | { type: "snapshot"; data: DownloadsSnapshot }
  | { type: "toast"; message: string; level: ToastLevel }
  | {
      type: "update_progress";
      progress: number;
      status: "downloading" | "installing";
    };

type PendingCall = {
  resolve: (value: unknown) => void;
  reject: (err: Error) => void;
  timer: number;
};

let seq = 0;
const pending = new Map<string, PendingCall>();
const snapshotListeners = new Set<(snap: DownloadsSnapshot) => void>();
const toastListeners = new Set<(msg: string, level: ToastLevel) => void>();
const updateProgressListeners = new Set<
  (progress: number, status: "downloading" | "installing") => void
>();

function postRaw(payload: string): boolean {
  if (window.chrome?.webview?.postMessage) {
    window.chrome.webview.postMessage(`spotibai:dl:${payload}`);
    return true;
  }
  if (window.SpotibaiDownloadsBridge?.postMessage) {
    window.SpotibaiDownloadsBridge.postMessage(payload);
    return true;
  }
  return false;
}

export function initBridgeReceiver(): void {
  window.__spotibaiDownloadsEvent = (raw: unknown) => {
    if (!raw || typeof raw !== "object") return;
    const evt = raw as BridgeEvent;
    if (evt.type === "reply") {
      const p = pending.get(evt.id);
      if (!p) return;
      pending.delete(evt.id);
      window.clearTimeout(p.timer);
      if (evt.ok) p.resolve(evt.data);
      else p.reject(new Error(evt.error || "Request failed"));
      return;
    }
    if (evt.type === "snapshot") {
      for (const fn of snapshotListeners) fn(evt.data);
      return;
    }
    if (evt.type === "toast") {
      for (const fn of toastListeners) fn(evt.message, evt.level || "ok");
      return;
    }
    if (evt.type === "update_progress") {
      for (const fn of updateProgressListeners) fn(evt.progress, evt.status);
    }
  };
}

export function onSnapshot(fn: (snap: DownloadsSnapshot) => void): () => void {
  snapshotListeners.add(fn);
  return () => snapshotListeners.delete(fn);
}

export function onToast(
  fn: (msg: string, level: ToastLevel) => void,
): () => void {
  toastListeners.add(fn);
  return () => toastListeners.delete(fn);
}

export function onUpdateProgress(
  fn: (progress: number, status: "downloading" | "installing") => void,
): () => void {
  updateProgressListeners.add(fn);
  return () => updateProgressListeners.delete(fn);
}

export function callBackend<T>(
  action: string,
  params: Record<string, unknown> = {},
  timeoutMs = 25000,
): Promise<T> {
  const id = `dl_${++seq}_${Date.now()}`;
  const payload = JSON.stringify({ id, action, ...params });
  return new Promise<T>((resolve, reject) => {
    const timer = window.setTimeout(() => {
      pending.delete(id);
      reject(new Error("Request timed out"));
    }, timeoutMs);
    pending.set(id, {
      resolve: (v) => resolve(v as T),
      reject,
      timer,
    });
    if (!postRaw(payload)) {
      window.clearTimeout(timer);
      pending.delete(id);
      reject(new Error("Download bridge unavailable"));
    }
  });
}

export function musicItemToTrack(item: MusicItem): Track {
  return {
    videoId: item.id,
    title: item.title,
    artists: item.artists,
    album: item.album ?? null,
    durationSec: item.durationSec ?? null,
    explicit: item.explicit,
    thumbnail: item.thumbnail ?? null,
  };
}

export function localAudioUrl(videoId: string): string {
  return `https://open.spotify.com/__spotibai_audio/${encodeURIComponent(videoId)}`;
}

export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return "0 B";
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(kb < 10 ? 1 : 0)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(mb < 10 ? 1 : 0)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

export function formatDuration(sec?: number | null): string {
  if (!sec || !Number.isFinite(sec) || sec <= 0) return "--:--";
  const whole = Math.floor(sec);
  const m = Math.floor(whole / 60);
  const s = whole % 60;
  return `${m}:${s.toString().padStart(2, "0")}`;
}

export function formatArtists(artists: ArtistRef[]): string {
  return artists
    .map((a) => a.name)
    .filter(Boolean)
    .join(", ");
}

export function formatExtension(
  filePath?: string | null,
  mimeType?: string | null,
): string {
  if (filePath) {
    const idx = filePath.lastIndexOf(".");
    if (idx > -1) {
      const ext = filePath.slice(idx + 1).toUpperCase();
      if (ext.length <= 5) return ext;
    }
  }
  const m = (mimeType || "").toLowerCase();
  if (m.includes("webm")) return "WEBM";
  if (m.includes("ogg") || m.includes("opus")) return "OGG";
  if (m.includes("mpeg") || m.includes("mp3")) return "MP3";
  if (m.includes("flac")) return "FLAC";
  return "M4A";
}

export function looksLikeUrl(input: string): boolean {
  const s = input.trim();
  return (
    s.startsWith("https://") ||
    s.startsWith("http://") ||
    s.startsWith("spotify:") ||
    s.startsWith("MPREb_")
  );
}
