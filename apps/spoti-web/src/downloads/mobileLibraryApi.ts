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

export async function resolveAuthHeader(): Promise<Record<
  string,
  string
> | null> {
  const s = window.__spotibaiSpotifySession;
  if (s?.auth) {
    const headers: Record<string, string> = {
      authorization: s.auth,
      accept: "application/json",
    };
    if (s.clientToken) headers["client-token"] = s.clientToken;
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
    return {
      authorization: `Bearer ${data.accessToken}`,
      accept: "application/json",
    };
  } catch {
    return null;
  }
}

async function fetchJson<T>(
  url: string,
  headers: Record<string, string>,
): Promise<{ data: T | null; status: number }> {
  try {
    const resp = await fetch(url, { headers });
    if (!resp.ok) return { data: null, status: resp.status };
    return { data: (await resp.json()) as T, status: resp.status };
  } catch {
    return { data: null, status: 0 };
  }
}

export type LibraryLoadResult =
  | {
      ok: true;
      items: LibraryItem[];
      likedTracks: LikedTrack[];
      likedTotal: number;
      likedNextUrl: string | null;
    }
  | { ok: false; error: string };

export async function fetchLibraryData(): Promise<LibraryLoadResult> {
  const headers = await resolveAuthHeader();
  if (!headers) {
    return {
      ok: false,
      error: "Waiting for Spotify session. Tap Refresh in a moment.",
    };
  }

  const [playlistsRes, albumsRes, artistsRes, likedRes] = await Promise.all([
    fetchJson<{
      items?: Array<{
        id?: string;
        name?: string;
        owner?: { display_name?: string };
        tracks?: { total?: number };
        images?: Array<{ url?: string }>;
      }>;
    }>("https://api.spotify.com/v1/me/playlists?limit=50", headers),
    fetchJson<{
      items?: Array<{
        album?: {
          id?: string;
          name?: string;
          artists?: Array<{ name?: string }>;
          images?: Array<{ url?: string }>;
        };
      }>;
    }>("https://api.spotify.com/v1/me/albums?limit=50", headers),
    fetchJson<{
      artists?: {
        items?: Array<{
          id?: string;
          name?: string;
          images?: Array<{ url?: string }>;
        }>;
      };
    }>("https://api.spotify.com/v1/me/following?type=artist&limit=50", headers),
    fetchJson<{
      total?: number;
      next?: string | null;
      items?: RawLikedEntry[];
    }>("https://api.spotify.com/v1/me/tracks?limit=50", headers),
  ]);

  if (
    !playlistsRes.data &&
    !albumsRes.data &&
    !artistsRes.data &&
    !likedRes.data
  ) {
    const rateLimited =
      playlistsRes.status === 429 ||
      albumsRes.status === 429 ||
      artistsRes.status === 429 ||
      likedRes.status === 429;
    return {
      ok: false,
      error: rateLimited
        ? "Spotify temporarily rate-limited library requests. Wait a few seconds and tap Try again."
        : "Couldn't load your Spotify library. Make sure you're signed in.",
    };
  }

  const items: LibraryItem[] = [];
  for (const p of playlistsRes.data?.items ?? []) {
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
  for (const entry of albumsRes.data?.items ?? []) {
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
  for (const art of artistsRes.data?.artists?.items ?? []) {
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

  const likedTracks = mapLikedEntries(likedRes.data?.items);
  return {
    ok: true,
    items,
    likedTracks,
    likedTotal:
      typeof likedRes.data?.total === "number"
        ? likedRes.data.total
        : likedTracks.length,
    likedNextUrl: likedRes.data?.next ?? null,
  };
}

export async function fetchMoreLiked(
  nextUrl: string,
): Promise<{ tracks: LikedTrack[]; nextUrl: string | null } | null> {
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
