import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  items,
  parseLink,
  type Item,
  type ResponseData,
} from "../../player/media";
import type {
  AuthState,
  LibrarySnapshot,
  MusicItem,
  SavedItem,
  SearchResults,
  Shelf,
  SpotifyAccount,
  Track,
} from "./index";

export async function request(
  action: string,
  args: Record<string, unknown> = {},
  offset = 0,
) {
  if (!isTauri())
    throw new Error(
      "Use the installed app to connect Spotify, or paste a Spotify link.",
    );
  return (
    (await invoke<ResponseData>("spotify_request", {
      request: { action, ...args },
      offset,
    })) ?? {}
  );
}

export function account() {
  return isTauri()
    ? invoke<SpotifyAccount>("spotify_account")
    : Promise.resolve<SpotifyAccount>({
        configured: false,
        profile: null,
        error: null,
        connecting: false,
      });
}
export function authState(a: SpotifyAccount): AuthState {
  return {
    signedIn: !!a.profile,
    loginInProgress: a.connecting,
    error: a.error,
    account: a.profile
      ? {
          name: a.profile.display_name || "Spotify",
          email: "Spotify",
          thumbnail: null,
        }
      : null,
  };
}
export function redirectOptions() {
  return {
    desktopRedirect: localStorage.getItem("spotibai:desktopRedirect") || null,
  };
}
export async function login(action: string) {
  if (!isTauri())
    throw new Error("Open the installed Spotibai app to sign in.");
  return authState(
    await invoke<SpotifyAccount>(
      "spotify_" + action,
      action === "connect" ? redirectOptions() : {},
    ),
  );
}

const known = new Map<string, Item>();
export function music(m: Item): MusicItem {
  known.set(m.id, m);
  return {
    id: m.id,
    title: m.name,
    subtitle: m.detail,
    thumbnail: m.image ?? null,
    kind: m.type === "track" ? "song" : m.type === "show" ? "podcast" : m.type,
    artists: m.type === "track" ? [{ name: m.detail, id: null }] : [],
    album: null,
    durationSec: null,
    explicit: false,
    wide: false,
  };
}
export function track(m: Item): Track {
  return { ...music(m), videoId: m.id, index: null, plays: null };
}
export async function search(query: string): Promise<SearchResults> {
  const link = parseLink(query);
  const list = (link ? [link] : items(await request("search", { query }))).map(
    music,
  );
  return {
    top: list.slice(0, 1),
    songs: list.filter((m) => m.kind === "song"),
    artists: list.filter((m) => m.kind === "artist"),
    albums: list.filter((m) => m.kind === "album"),
    playlists: list.filter((m) => m.kind === "playlist"),
    videos: [],
  };
}
export async function home() {
  const shelves: Shelf[] = [];
  if ((await account()).profile) {
    const sections = [
      ["recent", "Recently played"],
      ["playlists", "Your playlists"],
      ["liked", "Liked songs"],
      ["albums", "Saved albums"],
    ];
    const data = await Promise.allSettled(
      sections.map(([action]) => request(action)),
    );
    data.forEach((result, i) => {
      if (result.status !== "fulfilled") return;
      const list = items(result.value).map(music);
      if (list.length)
        shelves.push({
          title: sections[i][1],
          strapline: "Spotify",
          layout: i % 2 ? "square" : "tracks",
          items: list,
          seeAll: null,
        });
    });
    if (data.every((r) => r.status === "rejected")) throw data[0].reason;
  }
  return { shelves, continuation: null };
}
export function onboarding() {
  const stored = localStorage.getItem("spotibai:setup");
  return {
    pending: stored === null,
    artists: JSON.parse(stored || "[]") as SavedItem[],
  };
}
export async function library(): Promise<LibrarySnapshot> {
  const signed = !!(await account()).profile;
  const result: LibrarySnapshot = {
    isRemote: signed,
    likedSongs: [],
    savedArtists: onboarding().artists,
    savedAlbums: [],
    savedPlaylists: [],
    localPlaylists: [],
  };
  if (signed) {
    const [liked, albums, lists] = await Promise.all(
      ["liked", "albums", "playlists"].map((action) => request(action)),
    );
    result.likedSongs = items(liked).map(track);
    result.savedAlbums = items(albums).map(music);
    result.savedPlaylists = items(lists).map(music);
  }
  return result;
}
export async function artist(id: string) {
  const saved = onboarding().artists.find((a) => a.id === id);
  const name = known.get(id)?.name ?? saved?.title ?? "Artist";
  const matches = await search('artist:"' + name + '"');
  return {
    id,
    name,
    description: null,
    heroImage: known.get(id)?.image ?? null,
    audience: null,
    subscription: null,
    topSongs: matches.songs.map((song) => ({
      ...song,
      videoId: song.id,
      index: null,
      plays: null,
    })),
    topSongsSeeAll: null,
    shelves: [],
  };
}

export async function collection(action: string, id: string) {
  const info = known.get(id);
  const page = await request(action, { id });
  return {
    id,
    title: info?.name || "Spotify " + action,
    subtitle: info?.detail || "Spotify",
    meta: "Spotify",
    description: null,
    thumbnail: info?.image ?? null,
    artists: [],
    explicit: false,
    library: null,
    tracks: items(page).map(track),
    playlistId: null,
    more: [],
    continuation: null,
    isLocal: false,
  };
}
export async function recent(add?: string, remove?: string) {
  const key = "spotibai:search";
  const list: string[] = JSON.parse(localStorage.getItem(key) || "[]");
  const next = [
    ...(add ? [add] : []),
    ...list.filter((q) => q !== add && q !== remove),
  ].slice(0, 20);
  localStorage.setItem(key, JSON.stringify(next));
  return next;
}
