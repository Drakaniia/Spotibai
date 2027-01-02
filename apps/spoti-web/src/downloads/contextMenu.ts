import {
  callBackend,
  type ResolvedPreview,
  type ToastLevel,
  type Track,
} from "./downloadsBridge";

export const CONTEXT_DL_ITEM_ATTR = "data-spotibai-context-dl";
const CONTEXT_DL_ROW_ATTR = "data-spotibai-context-dl-row";

export type SpotifyTargetKind = "track" | "album" | "playlist";

export interface SpotifyContextTarget {
  kind: SpotifyTargetKind;
  id: string;
  url: string;
  title?: string;
  artist?: string;
  album?: string | null;
  durationSec?: number | null;
  thumbnail?: string | null;
  capturedAt: number;
}

let lastTarget: SpotifyContextTarget | null = null;

export function parseSpotifyHref(
  href: string | null | undefined,
): { kind: SpotifyTargetKind; id: string } | null {
  if (!href) return null;
  const match = href.match(/\/(track|album|playlist)\/([A-Za-z0-9]+)/);
  if (!match) return null;
  return {
    kind: match[1] as SpotifyTargetKind,
    id: match[2],
  };
}

function parseDurationText(raw: string | null | undefined): number | null {
  if (!raw) return null;
  const m = raw.trim().match(/^(?:(\d+):)?(\d{1,2}):(\d{2})$/);
  if (!m) return null;
  const h = m[1] ? Number(m[1]) : 0;
  const min = Number(m[2]);
  const sec = Number(m[3]);
  if (!Number.isFinite(h) || !Number.isFinite(min) || !Number.isFinite(sec)) {
    return null;
  }
  return h * 3600 + min * 60 + sec;
}

function extractTrackMetadata(
  container: Element,
): Pick<
  SpotifyContextTarget,
  "title" | "artist" | "album" | "durationSec" | "thumbnail"
> {
  const titleEl =
    container.querySelector('[data-testid="internal-track-link"]') ??
    container.querySelector('a[href*="/track/"]') ??
    container.querySelector('[data-testid="context-item-link"]');
  const title = titleEl?.textContent?.trim() || undefined;

  const artistLinks = Array.from(
    container.querySelectorAll('a[href*="/artist/"]'),
  )
    .map((el) => el.textContent?.trim() || "")
    .filter(Boolean);
  const uniqueArtists = Array.from(new Set(artistLinks));
  const artist =
    uniqueArtists.length > 0 ? uniqueArtists.join(", ") : undefined;

  const albumEl = container.querySelector('a[href*="/album/"]');
  const albumText = albumEl?.textContent?.trim();
  const album = albumText && albumText !== title ? albumText : null;

  let durationSec: number | null = null;
  const durCandidates = container.querySelectorAll(
    '[aria-colindex="4"], [aria-colindex="5"], div',
  );
  for (const el of durCandidates) {
    if (el.children.length > 0) continue;
    const parsed = parseDurationText(el.textContent);
    if (parsed !== null) {
      durationSec = parsed;
      break;
    }
  }

  const img =
    container.querySelector<HTMLImageElement>("img[src]") ??
    document.querySelector<HTMLImageElement>(
      '[data-testid="cover-art-image"][src]',
    );
  const thumbnail = img?.src || null;

  return { title, artist, album, durationSec, thumbnail };
}

function findTargetFromElement(el: Element): SpotifyContextTarget | null {
  const row = el.closest(
    '[data-testid="tracklist-row"], [data-testid="now-playing-widget"], [data-testid="now-playing-bar"], [data-testid="card"], [role="row"], [role="group"]',
  );
  const scope = row ?? el;

  const linkEl =
    el.closest(
      'a[href*="/track/"], a[href*="/album/"], a[href*="/playlist/"]',
    ) ??
    scope.querySelector(
      'a[href*="/track/"], [data-testid="internal-track-link"][href*="/track/"], a[href*="/album/"], a[href*="/playlist/"]',
    );

  let parsed = parseSpotifyHref(linkEl?.getAttribute("href"));

  // On album/playlist/track detail pages, right-clicking the header or row may lack an inline track href.
  if (!parsed && row) {
    parsed = parseSpotifyHref(window.location.pathname);
  }
  if (!parsed) {
    return null;
  }

  const meta = parsed.kind === "track" ? extractTrackMetadata(scope) : {};

  return {
    kind: parsed.kind,
    id: parsed.id,
    url: `https://open.spotify.com/${parsed.kind}/${parsed.id}`,
    ...meta,
    capturedAt: Date.now(),
  };
}

export function installContextTargetCapture(): () => void {
  const onContext = (e: Event) => {
    if (!(e.target instanceof Element)) return;
    const target = findTargetFromElement(e.target);
    if (target) lastTarget = target;
  };

  const onPointerDown = (e: Event) => {
    if (!(e.target instanceof Element)) return;
    const moreBtn = e.target.closest(
      '[data-testid="more-button"], button[aria-label*="More options"]',
    );
    if (!moreBtn) return;
    const target = findTargetFromElement(moreBtn);
    if (target) lastTarget = target;
  };

  window.addEventListener("contextmenu", onContext, { capture: true });
  window.addEventListener("pointerdown", onPointerDown, { capture: true });
  return () => {
    window.removeEventListener("contextmenu", onContext, { capture: true });
    window.removeEventListener("pointerdown", onPointerDown, { capture: true });
  };
}

function normalizeMenuLabel(el: Element): string {
  return (el.textContent || "")
    .replace(/\s+[a-z]$/i, "")
    .replace(/\s+/g, " ")
    .trim()
    .toLowerCase();
}

function isMediaContextMenu(
  menu: Element,
  isProfileMenu: (m: Element) => boolean,
): boolean {
  if (menu.id === "spotibai-profile-tooltip") return false;
  if (isProfileMenu(menu)) return false;
  const items = Array.from(
    menu.querySelectorAll('[role="menuitem"], ul li button, ul li a'),
  );
  if (items.length < 2) return false;
  const labels = items.map(normalizeMenuLabel);
  return labels.some(
    (l) =>
      l.includes("add to queue") ||
      l.includes("add to playlist") ||
      l.includes("go to song radio") ||
      l.includes("go to radio") ||
      l.includes("go to album") ||
      l.includes("view credits") ||
      l.includes("remove from liked songs") ||
      l.includes("save to your liked songs") ||
      l.includes("copy link"),
  );
}

function createDownloadIcon(): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "16");
  svg.setAttribute("height", "16");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.8");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  svg.style.flexShrink = "0";

  const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
  path.setAttribute(
    "d",
    "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
  );
  svg.appendChild(path);
  return svg;
}

function resolveCurrentTarget(): SpotifyContextTarget | null {
  if (lastTarget && Date.now() - lastTarget.capturedAt < 15_000) {
    return lastTarget;
  }
  const fromUrl = parseSpotifyHref(window.location.pathname);
  if (fromUrl) {
    return {
      kind: fromUrl.kind,
      id: fromUrl.id,
      url: `https://open.spotify.com/${fromUrl.kind}/${fromUrl.id}`,
      capturedAt: Date.now(),
    };
  }
  return null;
}

async function enqueueResolvedPreview(
  resolved: ResolvedPreview,
  notify: (msg: string, level?: ToastLevel) => void,
): Promise<void> {
  if (resolved.tracks.length === 0) {
    throw new Error("No tracks found for this link");
  }
  const ytTracks = resolved.tracks
    .filter((t) => !!t.track)
    .map((t) => t.track as Track);
  const spTracks = resolved.tracks
    .filter((t) => !t.track)
    .map((t) => ({
      key: t.key,
      title: t.title,
      artist: t.artist,
      album: t.album ?? null,
      durationSec: t.durationSec ?? null,
      thumbnail: t.thumbnail ?? null,
    }));
  const list =
    resolved.kind !== "track"
      ? {
          id: `${resolved.source}:${resolved.kind}:${resolved.id}`,
          kind: resolved.kind,
          title: resolved.title,
          subtitle: resolved.subtitle,
          thumbnail: resolved.thumbnail ?? null,
          meta: `${resolved.tracks.length} tracks`,
        }
      : undefined;

  await callBackend("enqueue_batch", {
    list,
    tracks: ytTracks,
    spotifyTracks: spTracks,
  });

  notify(
    spTracks.length > 0
      ? `Matching and queueing ${resolved.tracks.length} track${resolved.tracks.length === 1 ? "" : "s"}`
      : `Queued ${ytTracks.length} track${ytTracks.length === 1 ? "" : "s"}`,
    "ok",
  );
}

async function resolveSpotifyPlaylistViaSession(
  id: string,
): Promise<ResolvedPreview | null> {
  const s = window.__spotibaiSpotifySession;
  if (!s?.auth) return null;
  const headers: Record<string, string> = {
    authorization: s.auth,
    accept: "application/json",
    "app-platform": "WebPlayer",
  };
  if (s.clientToken) headers["client-token"] = s.clientToken;
  if (s.appVersion) headers["spotify-app-version"] = s.appVersion;

  type SpotifyImg = { url?: string };
  type SpotifyArtist = { name?: string };
  type SpotifyTrackItem = {
    track?: {
      id?: string;
      name?: string;
      duration_ms?: number;
      artists?: SpotifyArtist[];
      album?: { name?: string; images?: SpotifyImg[] };
    } | null;
  };
  type SpotifyPlaylistResp = {
    name?: string;
    owner?: { display_name?: string };
    images?: SpotifyImg[];
    tracks?: {
      items?: SpotifyTrackItem[];
      next?: string | null;
    };
  };

  try {
    const firstResp = await fetch(
      `https://api.spotify.com/v1/playlists/${encodeURIComponent(id)}?market=from_token`,
      { headers },
    );
    if (!firstResp.ok) return null;
    const data = (await firstResp.json()) as SpotifyPlaylistResp;
    const playlistThumb = data.images?.[0]?.url ?? null;
    const collected: ResolvedPreview["tracks"] = [];

    const appendItems = (items: SpotifyTrackItem[] | undefined) => {
      if (!Array.isArray(items)) return;
      for (const entry of items) {
        const t = entry?.track;
        if (!t?.name) continue;
        const artist = (t.artists ?? [])
          .map((a) => a.name?.trim() || "")
          .filter(Boolean)
          .join(", ");
        if (!artist) continue;
        const durationSec =
          typeof t.duration_ms === "number" && t.duration_ms > 0
            ? Math.round(t.duration_ms / 1000)
            : null;
        collected.push({
          key: t.id ? `sp:${t.id}` : `sp:${id}:${collected.length}`,
          title: t.name.trim(),
          artist,
          album: t.album?.name ?? null,
          durationSec,
          thumbnail: t.album?.images?.[0]?.url ?? null,
          track: null,
          source: "spotify",
        });
      }
    };

    appendItems(data.tracks?.items);
    let nextUrl = data.tracks?.next ?? null;
    let pages = 0;
    // Cap pagination at 20 extra pages (~2,100 tracks) to guard against unexpected loops.
    while (nextUrl && pages < 20) {
      pages++;
      const pageResp = await fetch(nextUrl, { headers });
      if (!pageResp.ok) break;
      const page = (await pageResp.json()) as {
        items?: SpotifyTrackItem[];
        next?: string | null;
      };
      appendItems(page.items);
      nextUrl = page.next ?? null;
    }

    if (collected.length === 0) return null;
    return {
      kind: "playlist",
      id,
      title: data.name?.trim() || "Playlist",
      subtitle: data.owner?.display_name?.trim() || "Spotify Playlist",
      thumbnail: playlistThumb,
      source: "spotify",
      tracks: collected,
    };
  } catch {
    return null;
  }
}

export async function downloadContextTarget(
  target: SpotifyContextTarget,
  notify: (msg: string, level?: ToastLevel) => void,
): Promise<void> {
  try {
    if (target.kind === "track" && target.title && target.artist) {
      notify(`Matching "${target.title}"…`, "ok");
      await callBackend("enqueue_spotify_track", {
        title: target.title,
        artist: target.artist,
        album: target.album ?? null,
        durationSec: target.durationSec ?? null,
        thumbnail: target.thumbnail ?? null,
      });
      notify(`Queued "${target.title}"`, "ok");
      return;
    }

    notify(`Resolving ${target.kind}…`, "ok");
    const resolved =
      (target.kind === "playlist"
        ? await resolveSpotifyPlaylistViaSession(target.id)
        : null) ??
      (await callBackend<ResolvedPreview>(
        "resolve_url",
        { url: target.url },
        35000,
      ));
    await enqueueResolvedPreview(resolved, notify);
  } catch (err) {
    notify(err instanceof Error ? err.message : "Download failed", "error");
  }
}

export function injectContextMenuDownloadItem(
  isProfileMenu: (m: Element) => boolean,
  onDownload: (target: SpotifyContextTarget) => void,
): void {
  const target = resolveCurrentTarget();
  if (!target) return;

  for (const menu of document.querySelectorAll<HTMLElement>(
    '[role="menu"], [role="dialog"]',
  )) {
    if (menu.id === "spotibai-profile-tooltip") continue;
    if (menu.closest("#spotibai-downloads-host, #spotibai-update-host")) {
      continue;
    }
    if (!isMediaContextMenu(menu, isProfileMenu)) continue;
    if (menu.querySelector(`[${CONTEXT_DL_ITEM_ATTR}]`)) continue;

    const list = menu.querySelector("ul") ?? menu;
    const li = document.createElement("li");
    li.setAttribute("role", "presentation");
    li.setAttribute(CONTEXT_DL_ROW_ATTR, "true");

    const btn = document.createElement("button");
    btn.type = "button";
    btn.setAttribute("role", "menuitem");
    btn.setAttribute(CONTEXT_DL_ITEM_ATTR, "true");

    const left = document.createElement("span");
    left.className = "spotibai-ctx-dl-left";
    left.appendChild(createDownloadIcon());

    const label = document.createElement("span");
    label.textContent =
      target.kind === "album"
        ? "Download album"
        : target.kind === "playlist"
          ? "Download playlist"
          : "Download";
    left.appendChild(label);
    btn.appendChild(left);

    const captured = target;
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      onDownload(captured);
    });

    li.appendChild(btn);

    const rows = Array.from(list.children);
    const queueRow = rows.find((r) =>
      normalizeMenuLabel(r).includes("add to queue"),
    );
    const radioRow = rows.find((r) =>
      normalizeMenuLabel(r).includes("go to song radio"),
    );
    if (queueRow && queueRow.nextSibling) {
      list.insertBefore(li, queueRow.nextSibling);
    } else if (radioRow) {
      list.insertBefore(li, radioRow);
    } else {
      list.appendChild(li);
    }
  }
}
