// Multi-select track state for desktop TrackList / SelectionBar (OpenTune SelectionBar.kt).

import type { Track } from "$lib/ipc";

export interface SelectedEntry {
  key: string;
  track: Track;
  onremove?: () => void;
}

export const trackKey = (track: Track): string =>
  track.setVideoId ?? track.videoId;

export class SelectionState {
  entries = $state<Map<string, SelectedEntry>>(new Map());
  anchorKey = $state<string | null>(null);
  listTracks = $state<Track[]>([]);
  listRemovers = new Map<string, () => void>();

  get count(): number {
    return this.entries.size;
  }

  get active(): boolean {
    return this.entries.size > 0;
  }

  get list(): SelectedEntry[] {
    return Array.from(this.entries.values());
  }

  get tracks(): Track[] {
    return this.list.map((e) => e.track);
  }

  get canRemoveAll(): boolean {
    const vals = this.list;
    return (
      vals.length > 0 && vals.every((e) => typeof e.onremove === "function")
    );
  }

  has(key: string): boolean {
    return this.entries.has(key);
  }

  registerList(tracks: Track[]) {
    this.listTracks = tracks;
  }

  registerRemover(
    key: string,
    onremove?: () => void,
  ): (() => void) | undefined {
    if (!onremove) return;
    this.listRemovers.set(key, onremove);
    return () => {
      if (this.listRemovers.get(key) === onremove)
        this.listRemovers.delete(key);
    };
  }

  toggle(track: Track, onremove?: () => void) {
    const key = trackKey(track);
    const next = new Map(this.entries);
    if (next.has(key)) {
      next.delete(key);
    } else {
      next.set(key, {
        key,
        track,
        onremove: onremove ?? this.listRemovers.get(key),
      });
      this.anchorKey = key;
    }
    this.entries = next;
  }

  select(track: Track, onremove?: () => void) {
    const key = trackKey(track);
    const next = new Map(this.entries);
    next.set(key, {
      key,
      track,
      onremove: onremove ?? this.listRemovers.get(key),
    });
    this.anchorKey = key;
    this.entries = next;
  }

  rangeTo(targetTrack: Track, tracks?: Track[], onremove?: () => void) {
    const pool = tracks && tracks.length ? tracks : this.listTracks;
    const targetKey = trackKey(targetTrack);
    if (!this.anchorKey || !pool.length) {
      this.select(targetTrack, onremove);
      return;
    }
    const a = pool.findIndex((t) => trackKey(t) === this.anchorKey);
    const b = pool.findIndex((t) => trackKey(t) === targetKey);
    if (a < 0 || b < 0) {
      this.select(targetTrack, onremove);
      return;
    }
    const [start, end] = a <= b ? [a, b] : [b, a];
    const next = new Map(this.entries);
    for (let i = start; i <= end; i++) {
      const t = pool[i]!;
      const k = trackKey(t);
      next.set(k, {
        key: k,
        track: t,
        onremove:
          k === targetKey
            ? (onremove ?? this.listRemovers.get(k))
            : this.listRemovers.get(k),
      });
    }
    this.entries = next;
  }

  selectAll(tracks?: Track[]) {
    const pool = tracks && tracks.length ? tracks : this.listTracks;
    if (!pool.length) return;
    const next = new Map<string, SelectedEntry>();
    for (const t of pool) {
      const k = trackKey(t);
      next.set(k, { key: k, track: t, onremove: this.listRemovers.get(k) });
    }
    this.entries = next;
    this.anchorKey = trackKey(pool[0]!);
  }

  clear() {
    if (this.entries.size === 0 && !this.anchorKey) return;
    this.entries = new Map();
    this.anchorKey = null;
  }
}

export const selection = new SelectionState();
