// Pins up to 5 playlists or albums to the top of Library.

export const MAX_PINS = 5;
const STORAGE_KEY = "spotibai.pins.v1";

export interface PinnedItem {
  kind: "album" | "playlist";
  id: string;
  title: string;
  subtitle: string;
  thumbnail: string | null;
}

function normId(id: string): string {
  return id.replace(/^VL/, "");
}

function matches(
  a: Pick<PinnedItem, "kind" | "id">,
  b: Pick<PinnedItem, "kind" | "id">,
): boolean {
  return a.kind === b.kind && normId(a.id) === normId(b.id);
}

function loadPins(): PinnedItem[] {
  if (typeof localStorage === "undefined") return [];
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter(
        (x): x is PinnedItem =>
          x &&
          (x.kind === "album" || x.kind === "playlist") &&
          typeof x.id === "string" &&
          typeof x.title === "string",
      )
      .slice(0, MAX_PINS);
  } catch {
    return [];
  }
}

function savePins(items: PinnedItem[]): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    // Ignore unavailable storage.
  }
}

export class PinsState {
  items = $state<PinnedItem[]>(loadPins());
  notice = $state<string | null>(null);
  #timer: ReturnType<typeof setTimeout> | null = null;

  isPinned(kind: "album" | "playlist", id: string): boolean {
    return this.items.some((p) => matches(p, { kind, id }));
  }

  rank(kind: "album" | "playlist", id: string): number {
    return this.items.findIndex((p) => matches(p, { kind, id }));
  }

  toggle(item: PinnedItem): { pinned: boolean; limitReached: boolean } {
    const idx = this.items.findIndex((p) => matches(p, item));
    if (idx >= 0) {
      this.items = this.items.filter((_, i) => i !== idx);
      savePins(this.items);
      return { pinned: false, limitReached: false };
    }
    if (this.items.length >= MAX_PINS) {
      this.#flash(`Up to ${MAX_PINS} items can be pinned. Unpin one first.`);
      return { pinned: false, limitReached: true };
    }
    this.items = [...this.items, item];
    savePins(this.items);
    return { pinned: true, limitReached: false };
  }

  clear() {
    this.items = [];
    savePins(this.items);
  }

  #flash(msg: string) {
    this.notice = msg;
    if (this.#timer) clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.notice = null;
    }, 3000);
  }
}

export const pins = new PinsState();
