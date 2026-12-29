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
  snapshot = $state<LibrarySnapshot>(
    cacheGet<LibrarySnapshot>("library", { persist: true })?.data ?? EMPTY,
  );
  loaded = $state(
    cacheGet<LibrarySnapshot>("library", { persist: true }) !== null,
  );
  refreshing = $state(false);
  error = $state<string | null>(null);
  #listening = false;
  #likedIds = $derived(
    new Set(this.snapshot.likedSongs.map((track) => track.videoId)),
  );

  #setSnapshot(snap: LibrarySnapshot) {
    this.snapshot = snap;
    cacheSet("library", snap, { persist: true });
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

  async toggleLike(track: Track): Promise<boolean> {
    const liked = await api.toggleLike(track);
    await this.refresh();
    return liked;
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
