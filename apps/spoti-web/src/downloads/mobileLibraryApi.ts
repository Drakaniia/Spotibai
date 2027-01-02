export interface LibraryItem {
  id: string;
  kind: "playlist" | "album" | "artist";
  title: string;
  subtitle: string;
  imageUrl: string | null;
  href: string;
}

export interface LikedTrack {
  id: string;
  uri: string;
  title: string;
  artist: string;
  imageUrl: string | null;
  href: string;
}

interface RawLikedEntry {
  track?: {
    id?: string;
    uri?: string;
    name?: string;
    artists?: Array<{ name?: string }>;
    album?: { images?: Array<{ url?: string }> };
  };
}

interface CachedLibrary {
  items: LibraryItem[];
  likedTotal: number | null;
  savedAt: number;
}

const CACHE_KEY = "spotibai:mobile-library:v1";
const COOLDOWN_KEY = "spotibai:mobile-library:cooldown";
const CACHE_TTL_MS = 15 * 60 * 1000;
const REQUEST_GAP_MS = 180;
const DEFAULT_RETRY_AFTER_SEC = 15;
const MAX_RETRY_AFTER_SEC = 120;

function pickImage(images?: Array<{ url?: string }>): string | null {
  if (!Array.isArray(images) || images.length === 0) return null;
  return images[images.length - 1]?.url ?? images[0]?.url ?? null;
}

function mapLikedEntries(entries?: RawLikedEntry[]): LikedTrack[] {
  const out: LikedTrack[] = [];
  for (const entry of entries ?? []) {
    const t = entry?.track;
    if (!t?.id || !t.name) continue;
    out.push({
      id: t.id,
      uri: t.uri || `spotify:track:${t.id}`,
      title: t.name,
      artist: (t.artists ?? [])
        .map((x) => x.name)
        .filter(Boolean)
        .join(", "),
      imageUrl: pickImage(t.album?.images),
      href: `/track/${t.id}`,
    });
  }
  return out;
}

function delay(ms: number): Promise<void> {
  return new Promise((resolve) => window.setTimeout(resolve, ms));
}

function readCachedLibrary(): CachedLibrary | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<CachedLibrary>;
    if (!Array.isArray(parsed.items) || typeof parsed.savedAt !== "number") {
      return null;
    }
    return {
      items: parsed.items,
      likedTotal:
        typeof parsed.likedTotal === "number" ? parsed.likedTotal : null,
      savedAt: parsed.savedAt,
    };
  } catch {
    return null;
  }
}

function writeCachedLibrary(items: LibraryItem[], likedTotal: number | null) {
  try {
    const payload: CachedLibrary = { items, likedTotal, savedAt: Date.now() };
    localStorage.setItem(CACHE_KEY, JSON.stringify(payload));
  } catch {}
}

function getCooldownRemainingSec(): number {
  try {
    const raw = sessionStorage.getItem(COOLDOWN_KEY);
    if (!raw) return 0;
    const until = Number(raw);
    if (!Number.isFinite(until)) return 0;
    return Math.max(0, Math.ceil((until - Date.now()) / 1000));
  } catch {
    return 0;
  }
}

function setCooldown(retryAfterHeader: string | null): number {
  const parsed = Number.parseInt(retryAfterHeader ?? "", 10);
  const sec = Number.isFinite(parsed)
    ? Math.min(MAX_RETRY_AFTER_SEC, Math.max(1, parsed))
    : DEFAULT_RETRY_AFTER_SEC;
  try {
    sessionStorage.setItem(COOLDOWN_KEY, String(Date.now() + sec * 1000));
  } catch {}
  return sec;
}

function spotifyIdFromUri(uri: string | undefined): string | null {
  if (!uri) return null;
  const parts = uri.split(":");
  return parts.length >= 3 ? parts[parts.length - 1] || null : null;
}

function parseLibraryV3(raw: unknown): {
  items: LibraryItem[];
  likedTotal: number | null;
} | null {
  const root = raw as {
    data?: {
      me?: {
        libraryV3?: {
          items?: Array<{
            item?: {
              data?: {
                __typename?: string;
                uri?: string;
                name?: string;
                ownerV2?: { data?: { name?: string } };
                artists?: { items?: Array<{ profile?: { name?: string } }> };
                profile?: { name?: string };
                images?: { items?: Array<{ sources?: Array<{ url?: string }> }> };
                coverArt?: { sources?: Array<{ url?: string }> };
                visuals?: {
                  avatarImage?: { sources?: Array<{ url?: string }> };
                };
              };
            };
          }>;
        };
      };
    };
  };
  const entries = root?.data?.me?.libraryV3?.items;
  if (!Array.isArray(entries) || entries.length === 0) return null;
  const items: LibraryItem[] = [];
  for (const entry of entries) {
    const d = entry?.item?.data;
    if (!d?.__typename) continue;
    const id = spotifyIdFromUri(d.uri);
    if (!id) continue;
    if (d.__typename === "PlaylistResponseWrapper" && d.name) {
      const owner = d.ownerV2?.data?.name?.trim();
      items.push({
        id,
        kind: "playlist",
        title: d.name,
        subtitle: ["Playlist", owner].filter(Boolean).join(" · "),
        imageUrl: pickImage(d.images?.items?.[0]?.sources),
        href: `/playlist/${id}`,
      });
    } else if (d.__typename === "AlbumResponseWrapper" && d.name) {
      const artists = (d.artists?.items ?? [])
        .map((a) => a.profile?.name)
        .filter(Boolean)
        .join(", ");
      items.push({
        id,
        kind: "album",
        title: d.name,
        subtitle: ["Album", artists].filter(Boolean).join(" · "),
        imageUrl: pickImage(d.coverArt?.sources),
        href: `/album/${id}`,
      });
    } else if (d.__typename === "ArtistResponseWrapper") {
      const name = d.profile?.name || d.name;
      if (!name) continue;
      items.push({
        id,
        kind: "artist",
        title: name,
        subtitle: "Artist",
        imageUrl: pickImage(d.visuals?.avatarImage?.sources),
        href: `/artist/${id}`,
      });
    }
  }
  return items.length > 0 ? { items, likedTotal: null } : null;
}

export async function resolveAuthHeader(): Promise<Record<
  string,
  string
> | null> {
  const s = window.__spotibaiSpotifySession;
  if (s?.auth) {
    const headers: Record<string, string> = {
      authorization: s.auth,
      accept: "application/json",
      "app-platform": s.appPlatform || "WebPlayer",
    };
    if (s.clientToken) headers["client-token"] = s.clientToken;
    if (s.appVersion) headers["spotify-app-version"] = s.appVersion;
    return headers;
  }
  try {
    const resp = await fetch(
      "https://open.spotify.com/get_access_token?reason=transport&productType=web_player",
      { credentials: "include" },
    );
    if (!resp.ok) return null;
    const data = (await resp.json()) as { accessToken?: string };
    if (!data.accessToken) return null;
    if (window.__spotibaiSpotifySession) {
      window.__spotibaiSpotifySession.auth = `Bearer ${data.accessToken}`;
    }
    const headers: Record<string, string> = {
      authorization: `Bearer ${data.accessToken}`,
      accept: "application/json",
      "app-platform": s?.appPlatform || "WebPlayer",
    };
    if (s?.clientToken) headers["client-token"] = s.clientToken;
    if (s?.appVersion) headers["spotify-app-version"] = s.appVersion;
    return headers;
  } catch {
    return null;
  }
}

async function fetchJson<T>(
  url: string,
  headers: Record<string, string>,
): Promise<{ data: T | null; status: number; retryAfterSec: number }> {
  try {
    const resp = await fetch(url, { headers });
    if (resp.status === 429) {
      return {
        data: null,
        status: 429,
        retryAfterSec: setCooldown(resp.headers.get("retry-after")),
      };
    }
    if (!resp.ok) return { data: null, status: resp.status, retryAfterSec: 0 };
    return {
      data: (await resp.json()) as T,
      status: resp.status,
      retryAfterSec: 0,
    };
  } catch {
    return { data: null, status: 0, retryAfterSec: 0 };
  }
}

async function fetchLibraryViaPathfinder(
  headers: Record<string, string>,
): Promise<{ items: LibraryItem[]; likedTotal: number | null } | null> {
  const s = window.__spotibaiSpotifySession;
  if (s?.libraryV3Cache) {
    const cached = parseLibraryV3(s.libraryV3Cache);
    if (cached) return cached;
  }
  if (!s?.libraryV3Hash) return null;
  const endpoint =
    s.libraryV3Url || "https://api-partner.spotify.com/pathfinder/v1/query";
  try {
    const resp = await fetch(endpoint, {
      method: "POST",
      headers: { ...headers, "content-type": "application/json" },
      body: JSON.stringify({
        operationName: "libraryV3",
        variables: {
          filters: [],
          order: null,
          textFilter: "",
          features: [
            "LIKED_SONGS",
            "YOUR_EPISODES_V2",
            "PRERELEASES",
            "EVENTS",
          ],
          limit: 50,
          offset: 0,
          flatten: false,
          expandedFolders: [],
          folderUri: null,
          includeFoldersWhenFlattening: true,
        },
        extensions: {
          persistedQuery: { version: 1, sha256Hash: s.libraryV3Hash },
        },
      }),
    });
    if (!resp.ok) return null;
    const json = await resp.json();
    return parseLibraryV3(json);
  } catch {
    return null;
  }
}

export type LibraryLoadResult =
  | {
      ok: true;
      items: LibraryItem[];
      likedTotal: number | null;
      stale?: boolean;
      warning?: string;
    }
  | { ok: false; error: string; retryAfterSec?: number };

export async function fetchLibraryData(
  force = false,
): Promise<LibraryLoadResult> {
  const cached = readCachedLibrary();
  if (!force && cached && Date.now() - cached.savedAt < CACHE_TTL_MS) {
    return { ok: true, items: cached.items, likedTotal: cached.likedTotal };
  }

  const headers = await resolveAuthHeader();
  if (!headers) {
    if (cached) {
      return {
        ok: true,
        items: cached.items,
        likedTotal: cached.likedTotal,
        stale: true,
        warning: "Showing saved library while connecting to Spotify.",
      };
    }
    return {
      ok: false,
      error: "Waiting for Spotify session. Tap Refresh in a moment.",
    };
  }

  const pf = await fetchLibraryViaPathfinder(headers);
  if (pf) {
    const likedTotal = pf.likedTotal ?? cached?.likedTotal ?? null;
    writeCachedLibrary(pf.items, likedTotal);
    return { ok: true, items: pf.items, likedTotal };
  }

  const cooldownSec = getCooldownRemainingSec();
  if (cooldownSec > 0) {
    if (cached) {
      return {
        ok: true,
        items: cached.items,
        likedTotal: cached.likedTotal,
        stale: true,
        warning: `Spotify rate-limited library requests — showing saved copy. Try again in ${cooldownSec}s.`,
      };
    }
    return {
      ok: false,
      error: `Spotify temporarily rate-limited library requests. Try again in ${cooldownSec}s.`,
      retryAfterSec: cooldownSec,
    };
  }

  // Fetch sequentially with a short gap to avoid tripping Spotify's burst limiter on web-player tokens.
  const items: LibraryItem[] = [];
  let loadedAny = false;
  let retryAfterSec = 0;

  const playlistsRes = await fetchJson<{
    items?: Array<{
      id?: string;
      name?: string;
      owner?: { display_name?: string };
      tracks?: { total?: number };
      images?: Array<{ url?: string }>;
    }>;
  }>("https://api.spotify.com/v1/me/playlists?limit=50", headers);
  if (playlistsRes.data) {
    loadedAny = true;
    for (const p of playlistsRes.data.items ?? []) {
      if (!p?.id || !p.name) continue;
      const owner = p.owner?.display_name?.trim();
      const count =
        typeof p.tracks?.total === "number" ? `${p.tracks.total} songs` : "";
      items.push({
        id: p.id,
        kind: "playlist",
        title: p.name,
        subtitle: ["Playlist", owner || count].filter(Boolean).join(" · "),
        imageUrl: pickImage(p.images),
        href: `/playlist/${p.id}`,
      });
    }
  } else if (playlistsRes.status === 429) {
    retryAfterSec = playlistsRes.retryAfterSec;
  }

  if (retryAfterSec === 0) {
    await delay(REQUEST_GAP_MS);
    const albumsRes = await fetchJson<{
      items?: Array<{
        album?: {
          id?: string;
          name?: string;
          artists?: Array<{ name?: string }>;
          images?: Array<{ url?: string }>;
        };
      }>;
    }>("https://api.spotify.com/v1/me/albums?limit=50", headers);
    if (albumsRes.data) {
      loadedAny = true;
      for (const entry of albumsRes.data.items ?? []) {
        const a = entry?.album;
        if (!a?.id || !a.name) continue;
        const artistNames = (a.artists ?? [])
          .map((x) => x.name)
          .filter(Boolean)
          .join(", ");
        items.push({
          id: a.id,
          kind: "album",
          title: a.name,
          subtitle: ["Album", artistNames].filter(Boolean).join(" · "),
          imageUrl: pickImage(a.images),
          href: `/album/${a.id}`,
        });
      }
    } else if (albumsRes.status === 429) {
      retryAfterSec = albumsRes.retryAfterSec;
    }
  }

  if (retryAfterSec === 0) {
    await delay(REQUEST_GAP_MS);
    const artistsRes = await fetchJson<{
      artists?: {
        items?: Array<{
          id?: string;
          name?: string;
          images?: Array<{ url?: string }>;
        }>;
      };
    }>("https://api.spotify.com/v1/me/following?type=artist&limit=50", headers);
    if (artistsRes.data) {
      loadedAny = true;
      for (const art of artistsRes.data.artists?.items ?? []) {
        if (!art?.id || !art.name) continue;
        items.push({
          id: art.id,
          kind: "artist",
          title: art.name,
          subtitle: "Artist",
          imageUrl: pickImage(art.images),
          href: `/artist/${art.id}`,
        });
      }
    } else if (artistsRes.status === 429) {
      retryAfterSec = artistsRes.retryAfterSec;
    }
  }

  if (!loadedAny) {
    if (cached) {
      return {
        ok: true,
        items: cached.items,
        likedTotal: cached.likedTotal,
        stale: true,
        warning:
          retryAfterSec > 0
            ? `Spotify rate-limited library requests — showing saved copy. Try again in ${retryAfterSec}s.`
            : "Couldn't refresh library — showing saved copy.",
      };
    }
    return {
      ok: false,
      error:
        retryAfterSec > 0
          ? `Spotify temporarily rate-limited library requests. Try again in ${retryAfterSec}s.`
          : "Couldn't load your Spotify library. Make sure you're signed in.",
      retryAfterSec: retryAfterSec || undefined,
    };
  }

  const likedTotal = cached?.likedTotal ?? null;
  writeCachedLibrary(items, likedTotal);
  return {
    ok: true,
    items,
    likedTotal,
    warning:
      retryAfterSec > 0
        ? `Some sections were rate-limited by Spotify. Try refreshing in ${retryAfterSec}s.`
        : undefined,
  };
}

export type LikedLoadResult =
  | {
      ok: true;
      tracks: LikedTrack[];
      total: number;
      nextUrl: string | null;
    }
  | { ok: false; error: string; retryAfterSec?: number };

export async function fetchLikedTracks(): Promise<LikedLoadResult> {
  const cooldownSec = getCooldownRemainingSec();
  if (cooldownSec > 0) {
    return {
      ok: false,
      error: `Spotify temporarily rate-limited requests. Try again in ${cooldownSec}s.`,
      retryAfterSec: cooldownSec,
    };
  }
  const headers = await resolveAuthHeader();
  if (!headers) {
    return {
      ok: false,
      error: "Waiting for Spotify session. Try again in a moment.",
    };
  }
  const res = await fetchJson<{
    total?: number;
    next?: string | null;
    items?: RawLikedEntry[];
  }>("https://api.spotify.com/v1/me/tracks?limit=50", headers);
  if (!res.data) {
    return {
      ok: false,
      error:
        res.status === 429
          ? `Spotify temporarily rate-limited requests. Try again in ${res.retryAfterSec}s.`
          : "Couldn't load your liked songs.",
      retryAfterSec: res.status === 429 ? res.retryAfterSec : undefined,
    };
  }
  const tracks = mapLikedEntries(res.data.items);
  const total =
    typeof res.data.total === "number" ? res.data.total : tracks.length;
  const cached = readCachedLibrary();
  if (cached) writeCachedLibrary(cached.items, total);
  return { ok: true, tracks, total, nextUrl: res.data.next ?? null };
}

export async function fetchMoreLiked(
  nextUrl: string,
): Promise<{ tracks: LikedTrack[]; nextUrl: string | null } | null> {
  if (getCooldownRemainingSec() > 0) return null;
  const headers = await resolveAuthHeader();
  if (!headers) return null;
  const res = await fetchJson<{
    next?: string | null;
    items?: RawLikedEntry[];
  }>(nextUrl, headers);
  if (!res.data) return null;
  return {
    tracks: mapLikedEntries(res.data.items),
    nextUrl: res.data.next ?? null,
  };
}

export async function playLikedTrackViaApi(
  likedTracks: LikedTrack[],
  track: LikedTrack,
): Promise<boolean> {
  const headers = await resolveAuthHeader();
  if (!headers) return false;
  try {
    const idx = likedTracks.findIndex((t) => t.id === track.id);
    const uris = likedTracks
      .slice(Math.max(0, idx), Math.max(0, idx) + 30)
      .map((t) => t.uri);
    const resp = await fetch("https://api.spotify.com/v1/me/player/play", {
      method: "PUT",
      headers: { ...headers, "content-type": "application/json" },
      body: JSON.stringify({ uris }),
    });
    return resp.ok || resp.status === 204;
  } catch {
    return false;
  }
}
