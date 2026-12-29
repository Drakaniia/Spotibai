import { trackFromMusicItem, type MusicItem, type Track } from "$lib/ipc";

export type ContextMenuTarget =
  | {
      kind: "track";
      track: Track;
      removable?: boolean;
      onremove?: () => void;
      nowPlaying?: boolean;
      triggerKey: string;
    }
  | {
      kind: "item";
      item: MusicItem;
      triggerKey: string;
    };

export interface MenuAnchor {
  x: number;
  y: number;
  rect?: { top: number; bottom: number; left: number; right: number };
  trigger?: HTMLElement;
}

function anchorFrom(eventOrEl: MouseEvent | HTMLElement): MenuAnchor {
  const event = "getBoundingClientRect" in eventOrEl ? null : eventOrEl;
  const candidate = event ? event.currentTarget : eventOrEl;
  if (
    candidate &&
    "getBoundingClientRect" in candidate &&
    event?.type !== "contextmenu"
  ) {
    const trigger = candidate as HTMLElement;
    const { top, bottom, left, right } = trigger.getBoundingClientRect();
    return { x: right, y: bottom, rect: { top, bottom, left, right }, trigger };
  }
  return { x: event?.clientX ?? 0, y: event?.clientY ?? 0 };
}

class ContextMenuState {
  target = $state<ContextMenuTarget | null>(null);
  anchor = $state<MenuAnchor | null>(null);

  openTrack(
    track: Track,
    eventOrEl: MouseEvent | HTMLElement,
    opts?: {
      removable?: boolean;
      onremove?: () => void;
      nowPlaying?: boolean;
      key?: string;
    },
  ) {
    const triggerKey =
      opts?.key ?? `track:${track.setVideoId ?? track.videoId}`;
    this.target = {
      kind: "track",
      track,
      removable: opts?.removable,
      onremove: opts?.onremove,
      nowPlaying: opts?.nowPlaying,
      triggerKey,
    };
    this.anchor = anchorFrom(eventOrEl);
  }

  openItem(item: MusicItem, eventOrEl: MouseEvent | HTMLElement, key?: string) {
    const triggerKey = key ?? `item:${item.kind}:${item.id}`;
    if (item.kind === "song" || item.kind === "video") {
      this.target = {
        kind: "track",
        track: trackFromMusicItem(item),
        triggerKey,
      };
    } else {
      this.target = {
        kind: "item",
        item,
        triggerKey,
      };
    }
    this.anchor = anchorFrom(eventOrEl);
  }

  close() {
    this.target = null;
    this.anchor = null;
  }

  isOpen(key: string): boolean {
    return this.target?.triggerKey === key;
  }
}

export type TrackShortcutAction =
  "playlist" | "like" | "queue" | "radio" | "artist" | "album";

export function resolveTrackShortcut(
  e: Pick<KeyboardEvent, "key" | "altKey" | "ctrlKey" | "metaKey">,
  track: Track,
): TrackShortcutAction | null {
  if (e.ctrlKey || e.metaKey) return null;
  const key = e.key.toLowerCase();
  if (e.altKey) {
    if (key === "a" && track.artists.some((a) => a.id)) return "artist";
    return null;
  }
  if (key === "p") return "playlist";
  if (key === "l") return "like";
  if (key === "q") return "queue";
  if (key === "r") return "radio";
  if (key === "a" && track.album?.id) return "album";
  return null;
}

export const contextMenu = new ContextMenuState();
