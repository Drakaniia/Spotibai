import { cacheGet, cacheSet } from "$lib/platform/cache";
import {
  api,
  type LibrarySnapshot,
  type SavedItem,
  type Track,
} from "$lib/ipc";

const EMPTY: LibrarySnapshot = {
  isRemote: false,
  likedSongs: [],
  savedAlbums: [],
  savedArtists: [],
  savedPlaylists: [],
  localPlaylists: [],
};

function sameId(a: string, b: string): boolean {
  return a === b || a.replace(/^VL/, "") === b.replace(/^VL/, "");
}

export class LibraryState {
  #serverSnapshot: LibrarySnapshot;
  snapshot = $state<LibrarySnapshot>(EMPTY);
  loaded = $state(false);
  refreshing = $state(false);
  error = $state<string | null>(null);
  #listening = false;
  #pendingLikes = new Map<string, { liked: boolean; track: Track }>();
  #likeLoops = new Map<string, Promise<boolean>>();
  #likedIds = $derived(
    new Set(this.snapshot.likedSongs.map((track) => track.videoId)),
  );

  constructor() {
    const cached = cacheGet<LibrarySnapshot>("library", { persist: true });
    this.#serverSnapshot = cached?.data ?? EMPTY;
    this.snapshot = this.#serverSnapshot;
    this.loaded = cached !== null;
  }

  #setSnapshot(snap: LibrarySnapshot) {
    this.#serverSnapshot = snap;
    this.snapshot = this.#withPendingLikes(snap);
    cacheSet("library", this.#serverSnapshot, { persist: true });
  }

  #applyLike(
    snap: LibrarySnapshot,
    track: Track,
    liked: boolean,
  ): LibrarySnapshot {
    const rest = snap.likedSongs.filter((t) => t.videoId !== track.videoId);
    return { ...snap, likedSongs: liked ? [track, ...rest] : rest };
  }

  #withPendingLikes(snap: LibrarySnapshot): LibrarySnapshot {
    if (this.#pendingLikes.size === 0) return snap;
    const rest = snap.likedSongs.filter(
      (t) => !this.#pendingLikes.has(t.videoId),
    );
    const added: Track[] = [];
    for (const entry of this.#pendingLikes.values()) {
      if (entry.liked) added.unshift(entry.track);
    }
    return { ...snap, likedSongs: [...added, ...rest] };
  }

  async init() {
    if (!this.#listening) {
      this.#listening = true;
      try {
        await api.onLibraryChanged((snap) => {
          this.#setSnapshot(snap);
          this.error = null;
          this.loaded = true;
        });
      } catch {
        // Running in plain browser preview without Tauri runtime.
      }
    }
    await this.refresh();
  }

  async refresh() {
    try {
      this.#setSnapshot(await api.getLibrary());
      this.error = null;
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loaded = true;
    }
  }

  async forceRefresh() {
    this.refreshing = true;
    try {
      this.#setSnapshot(await api.refreshLibrary());
      this.error = null;
    } catch (e) {
      this.error = String(e);
    } finally {
      this.loaded = true;
      this.refreshing = false;
    }
  }

  isLiked(videoId: string): boolean {
    return this.#likedIds.has(videoId);
  }

  isSaved(kind: "album" | "artist" | "playlist", id: string): boolean {
    const list =
      kind === "album"
        ? this.snapshot.savedAlbums
        : kind === "artist"
          ? this.snapshot.savedArtists
          : this.snapshot.savedPlaylists;
    return list.some((i) => sameId(i.id, id));
  }

  toggleLike(track: Track): Promise<boolean> {
    const id = track.videoId;
    const nextLiked = !this.#likedIds.has(id);
    this.#pendingLikes.set(id, { liked: nextLiked, track });
    this.snapshot = this.#withPendingLikes(this.#serverSnapshot);

    const existing = this.#likeLoops.get(id);
    if (existing) return existing;

    const loop = (async () => {
      let lastLiked = nextLiked;
      try {
        while (true) {
          const target = this.#pendingLikes.get(id);
          if (!target) return lastLiked;
          const desired = target.liked;
          const serverLiked = this.#serverSnapshot.likedSongs.some(
            (t) => t.videoId === id,
          );
          if (serverLiked === desired) {
            this.#pendingLikes.delete(id);
            this.snapshot = this.#withPendingLikes(this.#serverSnapshot);
            return desired;
          }
          const liked = await api.toggleLike(target.track);
          lastLiked = liked;
          const alreadySynced =
            this.#serverSnapshot.likedSongs.some((t) => t.videoId === id) ===
            liked;
          if (!alreadySynced) {
            this.#serverSnapshot = this.#applyLike(
              this.#serverSnapshot,
              target.track,
              liked,
            );
          }
          if (this.#pendingLikes.get(id)?.liked === desired) {
            this.#pendingLikes.delete(id);
            if (alreadySynced) {
              this.snapshot = this.#withPendingLikes(this.#serverSnapshot);
            } else {
              this.#setSnapshot(this.#serverSnapshot);
            }
            return liked;
          }
        }
      } catch (err) {
        this.#pendingLikes.delete(id);
        this.snapshot = this.#withPendingLikes(this.#serverSnapshot);
        throw err;
      } finally {
        this.#likeLoops.delete(id);
      }
    })();
    this.#likeLoops.set(id, loop);
    return loop;
  }

  async toggleSave(item: SavedItem): Promise<boolean> {
    const saved = await api.toggleSaveItem(item);
    await this.refresh();
    return saved;
  }

  async createPlaylist(title: string, description?: string) {
    const created = await api.createPlaylist(title, description);
    await this.refresh();
    return created;
  }

  async deletePlaylist(id: string) {
    await api.deletePlaylist(id);
    await this.refresh();
  }

  async renamePlaylist(id: string, title: string) {
    await api.renamePlaylist(id, title);
    await this.refresh();
  }

  async addToPlaylist(playlistId: string, track: Track) {
    await api.addToPlaylist(playlistId, track);
    await this.refresh();
  }

  async removeFromPlaylist(
    playlistId: string,
    videoId: string,
    setVideoId?: string | null,
  ) {
    await api.removeFromPlaylist(playlistId, videoId, setVideoId);
    await this.refresh();
  }
}

export const library = new LibraryState();
