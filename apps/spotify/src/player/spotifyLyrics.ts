// Direct fetcher for Spotify's own official color-lyrics API using Spotify's active web session.
// Never opens Spotify's /lyrics page or right-hand lyrics sidebar.

export interface SpotifySyncedLine {
  id: string;
  startTimeMs: number;
  text: string;
}

export interface SpotifyLyricsResult {
  synced: boolean;
  lines: SpotifySyncedLine[];
  message: string | null;
}

export interface TrackIdentity {
  title?: string;
  artist?: string;
  albumHref?: string | null;
  durationSec?: number;
}

interface EmbedTrack {
  uri?: string;
  title?: string;
  subtitle?: string;
  duration?: number;
}

interface CandidateTrack {
  id: string;
  title: string;
  artist: string;
  durationMs: number;
}

interface RawColorLyrics {
  lyrics?: {
    syncType?: string;
    lines?: Array<{
      startTimeMs?: string | number;
      words?: string;
    }>;
  };
}

const TRACK_ID_RE = /^[A-Za-z0-9]{22}$/;
const DURATION_TOLERANCE_SEC = 8;
const LYRICS_STORAGE_KEY = "spotibai:lyrics-cache:v1";
const MAX_PERSISTED_LYRICS = 60;

const parsedCache = new Map<string, SpotifyLyricsResult>();
const lrclibCache = new Map<string, SpotifyLyricsResult>();
const resolvedIdCache = new Map<string, string>();
const embedAlbumCache = new Map<string, CandidateTrack[]>();
const inflight = new Map<string, Promise<SpotifyLyricsResult>>();
let storageLoaded = false;

function loadPersistedLyrics(): void {
  if (storageLoaded) return;
  storageLoaded = true;
  try {
    const raw = localStorage.getItem(LYRICS_STORAGE_KEY);
    if (!raw) return;
    const entries = JSON.parse(raw) as Array<[string, SpotifyLyricsResult]>;
    if (!Array.isArray(entries)) return;
    for (const [id, result] of entries) {
      if (TRACK_ID_RE.test(id) && result && Array.isArray(result.lines) && result.lines.length > 0) {
        parsedCache.set(id, result);
      }
    }
  } catch {}
}

function savePersistedLyrics(trackId: string, result: SpotifyLyricsResult): void {
  if (result.lines.length === 0) return;
  parsedCache.set(trackId, result);
  try {
    const persisted: Array<[string, SpotifyLyricsResult]> = [];
    for (const [id, val] of parsedCache) {
      if (val.lines.length > 0) persisted.push([id, val]);
    }
    const trimmed = persisted.slice(-MAX_PERSISTED_LYRICS);
    localStorage.setItem(LYRICS_STORAGE_KEY, JSON.stringify(trimmed));
  } catch {}
}

function normalizeText(s: string | null | undefined): string {
  return (s ?? "")
    .toLowerCase()
    .normalize("NFKD")
    .replace(/\p{M}/gu, "")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim();
}

function stripTitleExtras(norm: string): string {
  return norm.replace(/\b(?:feat|ft|with)\b.*$/, "").trim();
}

function titleMatches(candidateTitle: string, expectedTitle: string): boolean {
  const got = normalizeText(candidateTitle);
  const want = normalizeText(expectedTitle);
  if (!got || !want) return false;
  if (got === want) return true;
  const gotBase = stripTitleExtras(got);
  const wantBase = stripTitleExtras(want);
  return Boolean(gotBase && wantBase && gotBase === wantBase);
}

function artistMatches(candidateArtist: string, expectedArtist: string): boolean {
  const want = normalizeText(expectedArtist);
  if (!want) return true;
  const got = normalizeText(candidateArtist);
  if (!got) return false;
  if (got === want || got.includes(want) || want.includes(got)) return true;
  const wantTokens = want.split(" ").filter((t) => t.length >= 2);
  const gotSet = new Set(got.split(" "));
  return wantTokens.length > 0 && wantTokens.every((t) => gotSet.has(t));
}

function durationClose(durationMs: number, expectedSec: number | undefined): boolean {
  if (!expectedSec || expectedSec <= 0 || !durationMs || durationMs <= 0) return true;
  return Math.abs(durationMs / 1000 - expectedSec) <= DURATION_TOLERANCE_SEC;
}

function matchesExpected(candidate: CandidateTrack, expected?: TrackIdentity): boolean {
  if (!expected?.title) return true;
  if (!titleMatches(candidate.title, expected.title)) return false;
  if (expected.artist && !artistMatches(candidate.artist, expected.artist)) return false;
  return durationClose(candidate.durationMs, expected.durationSec);
}

function pickBestCandidate(
  candidates: CandidateTrack[],
  expected: TrackIdentity,
): string | null {
  const matches = candidates.filter((c) => TRACK_ID_RE.test(c.id) && matchesExpected(c, expected));
  if (matches.length === 0) return null;
  if (expected.durationSec && expected.durationSec > 0) {
    const wantMs = expected.durationSec * 1000;
    matches.sort((a, b) => Math.abs(a.durationMs - wantMs) - Math.abs(b.durationMs - wantMs));
  }
  return matches[0]!.id;
}

function extractTrackIdFromHref(href: string | null | undefined): string | null {
  if (!href) return null;
  const m = href.match(/(?:spotify(?::|%3[aA])track(?::|%3[aA])|\/track\/)([A-Za-z0-9]{22})/);
  return m?.[1] ?? null;
}

function extractAlbumIdFromHref(href: string | null | undefined): string | null {
  if (!href) return null;
  const m = href.match(/(?:spotify(?::|%3[aA])album(?::|%3[aA])|\/album\/)([A-Za-z0-9]{22})/);
  return m?.[1] ?? null;
}

function linkMatchesExpectedTitle(anchor: HTMLAnchorElement, expected?: TrackIdentity): boolean {
  if (!expected?.title) return true;
  const text = anchor.textContent?.trim();
  if (!text) return true;
  return titleMatches(text, expected.title);
}

export function extractCurrentTrackIdFromDom(expected?: TrackIdentity): string | null {
  const fromExpectedHref = extractTrackIdFromHref(expected?.albumHref);
  if (fromExpectedHref) return fromExpectedHref;

  const titleSelectors =
    '[data-testid="context-item-info-title"] a[href], [data-testid="context-item-link"][href]';
  const bar = document.querySelector('[data-testid="now-playing-bar"]');
  if (bar) {
    for (const a of bar.querySelectorAll<HTMLAnchorElement>(titleSelectors)) {
      const id = extractTrackIdFromHref(a.getAttribute("href"));
      if (id && linkMatchesExpectedTitle(a, expected)) return id;
    }
    const widget = bar.querySelector('[data-testid="now-playing-widget"]');
    if (widget) {
      for (const a of widget.querySelectorAll<HTMLAnchorElement>("a[href]")) {
        const id = extractTrackIdFromHref(a.getAttribute("href"));
        if (id && linkMatchesExpectedTitle(a, expected)) return id;
      }
    }
  }

  // Only inspect the panel's now-playing title link — scanning all /track/ links in the panel
  // can match unrelated queue, credits, or recommendation rows.
  const panel = document.getElementById("Desktop_PanelContainer_Id");
  if (panel) {
    for (const a of panel.querySelectorAll<HTMLAnchorElement>(titleSelectors)) {
      const id = extractTrackIdFromHref(a.getAttribute("href"));
      if (id && linkMatchesExpectedTitle(a, expected)) return id;
    }
  }
  return null;
}

function extractCurrentAlbumIdFromDom(expected?: TrackIdentity): string | null {
  const fromExpectedHref = extractAlbumIdFromHref(expected?.albumHref);
  if (fromExpectedHref) return fromExpectedHref;

  const titleSelectors =
    '[data-testid="context-item-info-title"] a[href], [data-testid="context-item-link"][href]';
  for (const root of [
    document.querySelector('[data-testid="now-playing-bar"]'),
    document.getElementById("Desktop_PanelContainer_Id"),
  ]) {
    if (!root) continue;
    for (const a of root.querySelectorAll<HTMLAnchorElement>(titleSelectors)) {
      const id = extractAlbumIdFromHref(a.getAttribute("href"));
      if (id && linkMatchesExpectedTitle(a, expected)) return id;
    }
  }
  return null;
}

function parseColorLyrics(raw: unknown): SpotifyLyricsResult {
  const data = raw as RawColorLyrics | null | undefined;
  const rawLines = data?.lyrics?.lines;
  if (!Array.isArray(rawLines) || rawLines.length === 0) {
    return {
      synced: false,
      lines: [],
      message: "No lyrics available for this song on Spotify.",
    };
  }
  const synced = data?.lyrics?.syncType === "LINE_SYNCED";
  const lines: SpotifySyncedLine[] = rawLines.map((line, i) => {
    const ms = Number.parseInt(String(line.startTimeMs ?? "0"), 10);
    const text = (line.words ?? "").trim();
    return {
      id: `${i}-${ms}`,
      startTimeMs: Number.isFinite(ms) ? ms : 0,
      text: text || "♪",
    };
  });
  return { synced, lines, message: null };
}

function buildSessionHeaders(): Record<string, string> | null {
  const s = window.__spotibaiSpotifySession;
  if (!s?.auth) return null;
  const headers: Record<string, string> = {
    authorization: s.auth,
    accept: "application/json",
    "app-platform": "WebPlayer",
  };
  if (s.clientToken) headers["client-token"] = s.clientToken;
  if (s.appVersion) headers["spotify-app-version"] = s.appVersion;
  return headers;
}

async function resolveTrackIdFromEmbedAlbum(
  albumId: string,
  expected: TrackIdentity,
  signal?: AbortSignal,
): Promise<string | null> {
  let tracks = embedAlbumCache.get(albumId);
  if (!tracks) {
    try {
      const resp = await fetch(`https://open.spotify.com/embed/album/${albumId}`, {
        credentials: "omit",
        signal,
      });
      if (!resp.ok) return null;
      const html = await resp.text();
      const m = html.match(/<script id="__NEXT_DATA__"[^>]*>([\s\S]*?)<\/script>/);
      if (!m?.[1]) return null;
      const nextData = JSON.parse(m[1]) as {
        props?: { pageProps?: { state?: { data?: { entity?: { trackList?: EmbedTrack[] } } } } };
      };
      const rawList = nextData?.props?.pageProps?.state?.data?.entity?.trackList;
      if (!Array.isArray(rawList)) return null;
      tracks = [];
      for (const item of rawList) {
        const id = extractTrackIdFromHref(item.uri);
        if (!id || !item.title) continue;
        tracks.push({
          id,
          title: item.title,
          artist: item.subtitle ?? "",
          durationMs: typeof item.duration === "number" ? item.duration : 0,
        });
      }
      embedAlbumCache.set(albumId, tracks);
    } catch {
      return null;
    }
  }
  return pickBestCandidate(tracks, expected);
}

function buildIdentityCacheKey(expected?: TrackIdentity, albumId?: string | null): string | null {
  if (!expected?.title) return null;
  const title = normalizeText(expected.title);
  if (!title) return null;
  const artist = normalizeText(expected.artist);
  return `${title}|${artist}|${albumId ?? ""}`;
}

interface RawLrclibResponse {
  trackName?: string;
  artistName?: string;
  duration?: number;
  syncedLyrics?: string | null;
  plainLyrics?: string | null;
}

const LRC_OFFSET_RE = /^\[offset:\s*([+-]?\d+)\s*\]$/i;
const LRC_LINE_RE = /^((?:\[\d{1,3}:\d{2}(?:\.\d{1,3})?\])+)\s*(.*)$/;
const LRC_STAMP_RE = /\[(\d{1,3}):(\d{2})(?:\.(\d{1,3}))?\]/g;

function parseLrcLyrics(raw: RawLrclibResponse): SpotifyLyricsResult | null {
  if (typeof raw.syncedLyrics === "string" && raw.syncedLyrics.trim()) {
    const rows = raw.syncedLyrics.split(/\r?\n/);
    let offsetMs = 0;
    for (const row of rows) {
      const om = row.trim().match(LRC_OFFSET_RE);
      if (om) {
        const parsed = Number.parseInt(om[1]!, 10);
        if (Number.isFinite(parsed)) offsetMs = parsed;
      }
    }
    const entries: Array<{ startTimeMs: number; text: string }> = [];
    for (const row of rows) {
      const m = row.match(LRC_LINE_RE);
      if (!m) continue;
      const text = (m[2] ?? "").trim() || "♪";
      const prefix = m[1]!;
      LRC_STAMP_RE.lastIndex = 0;
      let sm: RegExpExecArray | null;
      while ((sm = LRC_STAMP_RE.exec(prefix)) !== null) {
        const min = Number.parseInt(sm[1]!, 10);
        const sec = Number.parseInt(sm[2]!, 10);
        const fracRaw = sm[3] ?? "0";
        const fracMs = Number.parseInt(fracRaw.padEnd(3, "0").slice(0, 3), 10);
        // LRC spec: positive [offset:+ms] shifts lyrics earlier.
        const startTimeMs = Math.max(0, (min * 60 + sec) * 1000 + fracMs - offsetMs);
        entries.push({ startTimeMs, text });
      }
    }
    if (entries.length > 0) {
      entries.sort((a, b) => a.startTimeMs - b.startTimeMs);
      const lines: SpotifySyncedLine[] = entries.map((e, i) => ({
        id: `lrc-${i}-${e.startTimeMs}`,
        startTimeMs: e.startTimeMs,
        text: e.text,
      }));
      return { synced: true, lines, message: null };
    }
  }
  if (typeof raw.plainLyrics === "string" && raw.plainLyrics.trim()) {
    const lines: SpotifySyncedLine[] = raw.plainLyrics
      .split(/\r?\n/)
      .map((line, i) => ({
        id: `plain-${i}`,
        startTimeMs: 0,
        text: line.trim() || "♪",
      }));
    if (lines.length > 0) {
      return { synced: false, lines, message: null };
    }
  }
  return null;
}

async function resolveTrackIdFromSpotifySearch(
  expected: TrackIdentity,
  headers: Record<string, string>,
  signal?: AbortSignal,
): Promise<string | null> {
  if (!expected.title) return null;
  const queries = [
    expected.artist
      ? `track:${expected.title} artist:${expected.artist}`
      : `track:${expected.title}`,
    expected.artist ? `${expected.title} ${expected.artist}` : expected.title,
  ];
  const seen = new Set<string>();
  for (const q of queries) {
    if (seen.has(q)) continue;
    seen.add(q);
    try {
      const params = new URLSearchParams({ q, type: "track", limit: "5" });
      const resp = await fetch(`https://api.spotify.com/v1/search?${params}`, {
        headers,
        signal,
      });
      if (!resp.ok) continue;
      const json = (await resp.json()) as {
        tracks?: {
          items?: Array<{
            id?: string;
            name?: string;
            artists?: Array<{ name?: string }>;
            duration_ms?: number;
          }>;
        };
      };
      const items = json?.tracks?.items;
      if (!Array.isArray(items) || items.length === 0) continue;
      const candidates: CandidateTrack[] = [];
      for (const item of items) {
        if (!item?.id || !item.name) continue;
        candidates.push({
          id: item.id,
          title: item.name,
          artist: (item.artists ?? []).map((a) => a.name ?? "").filter(Boolean).join(", "),
          durationMs: typeof item.duration_ms === "number" ? item.duration_ms : 0,
        });
      }
      const match = pickBestCandidate(candidates, expected);
      if (match) return match;
    } catch {}
  }
  return null;
}

async function fetchLrclibLyrics(
  expected?: TrackIdentity,
  signal?: AbortSignal,
): Promise<SpotifyLyricsResult | null> {
  if (!expected?.title || !expected?.artist) return null;
  const cacheKey = buildIdentityCacheKey(expected, null);
  if (cacheKey) {
    const cached = lrclibCache.get(cacheKey);
    if (cached) return cached.lines.length > 0 ? cached : null;
  }
  try {
    const params = new URLSearchParams({
      track_name: expected.title,
      artist_name: expected.artist,
    });
    if (expected.durationSec && expected.durationSec > 0) {
      params.set("duration", String(Math.round(expected.durationSec)));
    }
    const resp = await fetch(`https://lrclib.net/api/get?${params}`, {
      credentials: "omit",
      signal,
    });
    if (!resp.ok) return null;
    const raw = (await resp.json()) as RawLrclibResponse;
    // Strict match verification so a mismatched track's lyrics are never shown.
    const candidate: CandidateTrack = {
      id: "lrclib",
      title: raw.trackName ?? "",
      artist: raw.artistName ?? "",
      durationMs: typeof raw.duration === "number" ? raw.duration * 1000 : 0,
    };
    if (!matchesExpected(candidate, expected)) return null;
    const parsed = parseLrcLyrics(raw);
    if (!parsed) return null;
    if (cacheKey) lrclibCache.set(cacheKey, parsed);
    return parsed;
  } catch {
    return null;
  }
}

export function getCachedSpotifyLyrics(expected?: TrackIdentity): SpotifyLyricsResult | null {
  loadPersistedLyrics();
  const domId = extractCurrentTrackIdFromDom(expected);
  const albumId = domId ? null : extractCurrentAlbumIdFromDom(expected);
  const idCacheKey = domId ? null : buildIdentityCacheKey(expected, albumId);
  const baseKey = domId ? null : buildIdentityCacheKey(expected, null);
  const trackId =
    domId ??
    (idCacheKey ? resolvedIdCache.get(idCacheKey) : undefined) ??
    (baseKey ? resolvedIdCache.get(baseKey) : undefined) ??
    null;
  if (trackId) {
    const memCached = parsedCache.get(trackId);
    if (memCached && memCached.lines.length > 0) return memCached;

    const sessionRaw = window.__spotibaiSpotifySession?.lyricsCache.get(trackId);
    if (sessionRaw) {
      const parsed = parseColorLyrics(sessionRaw);
      if (parsed.lines.length > 0) {
        savePersistedLyrics(trackId, parsed);
        return parsed;
      }
    }
  }
  if (baseKey) {
    const lrcCached = lrclibCache.get(baseKey);
    if (lrcCached && lrcCached.lines.length > 0) return lrcCached;
  }
  return null;
}

async function resolveCurrentTrackId(
  expected?: TrackIdentity,
  signal?: AbortSignal,
): Promise<string | null> {
  const domId = extractCurrentTrackIdFromDom(expected);
  if (domId) return domId;

  const albumId = extractCurrentAlbumIdFromDom(expected);
  const idCacheKey = buildIdentityCacheKey(expected, albumId);
  const baseKey = buildIdentityCacheKey(expected, null);
  if (idCacheKey) {
    const cachedId = resolvedIdCache.get(idCacheKey);
    if (cachedId) return cachedId;
  }
  if (baseKey && baseKey !== idCacheKey) {
    const cachedId = resolvedIdCache.get(baseKey);
    if (cachedId) return cachedId;
  }

  const remember = (id: string): string => {
    if (idCacheKey) resolvedIdCache.set(idCacheKey, id);
    if (baseKey) resolvedIdCache.set(baseKey, id);
    return id;
  };

  const headers = buildSessionHeaders();
  if (headers) {
    try {
      const resp = await fetch(
        "https://api.spotify.com/v1/me/player/currently-playing",
        { headers, signal },
      );
      if (resp.ok && resp.status !== 204) {
        const json = (await resp.json()) as {
          item?: {
            id?: string;
            name?: string;
            artists?: Array<{ name?: string }>;
            duration_ms?: number;
          };
        };
        const item = json?.item;
        if (item?.id && TRACK_ID_RE.test(item.id)) {
          const candidate: CandidateTrack = {
            id: item.id,
            title: item.name ?? "",
            artist: (item.artists ?? []).map((a) => a.name ?? "").filter(Boolean).join(", "),
            durationMs: typeof item.duration_ms === "number" ? item.duration_ms : 0,
          };
          if (matchesExpected(candidate, expected)) {
            return remember(item.id);
          }
        }
      }
    } catch {}
  }

  if (albumId && expected?.title) {
    const embedId = await resolveTrackIdFromEmbedAlbum(albumId, expected, signal);
    if (embedId) return remember(embedId);
  }

  if (headers && expected?.title) {
    const searchId = await resolveTrackIdFromSpotifySearch(expected, headers, signal);
    if (searchId) return remember(searchId);
  }

  // Never fall back to an unverified session.currentTrackId when we know the playing track,
  // as it can hold a stale or prefetched song and display another song's lyrics.
  if (!expected?.title) {
    return window.__spotibaiSpotifySession?.currentTrackId ?? null;
  }
  return null;
}

export async function fetchSpotifyLyrics(
  expected?: TrackIdentity,
  signal?: AbortSignal,
): Promise<SpotifyLyricsResult> {
  loadPersistedLyrics();
  const trackId = await resolveCurrentTrackId(expected, signal);
  if (!trackId) {
    const fallback = await fetchLrclibLyrics(expected, signal);
    if (fallback) return fallback;
    return {
      synced: false,
      lines: [],
      message: "Couldn't identify this track for Spotify lyrics.",
    };
  }

  const memCached = parsedCache.get(trackId);
  if (memCached) {
    if (memCached.lines.length > 0) return memCached;
    const fallback = await fetchLrclibLyrics(expected, signal);
    return fallback ?? memCached;
  }

  const sessionRaw = window.__spotibaiSpotifySession?.lyricsCache.get(trackId);
  if (sessionRaw) {
    const parsed = parseColorLyrics(sessionRaw);
    if (parsed.lines.length > 0) {
      savePersistedLyrics(trackId, parsed);
      return parsed;
    }
    const fallback = await fetchLrclibLyrics(expected, signal);
    return fallback ?? parsed;
  }

  const existing = inflight.get(trackId);
  if (existing) return existing;

  const task = (async (): Promise<SpotifyLyricsResult> => {
    const headers = buildSessionHeaders();
    if (!headers) {
      const fallback = await fetchLrclibLyrics(expected, signal);
      if (fallback) return fallback;
      return {
        synced: false,
        lines: [],
        message: "Waiting for Spotify session to load lyrics…",
      };
    }

    const url = `https://spclient.wg.spotify.com/color-lyrics/v2/track/${trackId}?format=json&vocalRemoval=false&market=from_token`;
    try {
      const resp = await fetch(url, { headers });
      if (resp.status === 404) {
        const empty: SpotifyLyricsResult = {
          synced: false,
          lines: [],
          message: "No lyrics available for this song on Spotify.",
        };
        parsedCache.set(trackId, empty);
        const fallback = await fetchLrclibLyrics(expected, signal);
        return fallback ?? empty;
      }
      if (!resp.ok) {
        const fallback = await fetchLrclibLyrics(expected, signal);
        if (fallback) return fallback;
        return {
          synced: false,
          lines: [],
          message: "Spotify lyrics unavailable for this account or track.",
        };
      }
      const raw = await resp.json();
      const parsed = parseColorLyrics(raw);
      if (parsed.lines.length > 0) {
        savePersistedLyrics(trackId, parsed);
        return parsed;
      }
      const fallback = await fetchLrclibLyrics(expected, signal);
      return fallback ?? parsed;
    } catch {
      const fallback = await fetchLrclibLyrics(expected, signal);
      if (fallback) return fallback;
      return {
        synced: false,
        lines: [],
        message: "Could not load Spotify lyrics.",
      };
    } finally {
      inflight.delete(trackId);
    }
  })();

  inflight.set(trackId, task);
  return task;
}

export function findActiveSyncedLine(
  lines: SpotifySyncedLine[],
  positionMs: number,
): number {
  if (lines.length === 0) return -1;
  const target = positionMs;
  let lo = 0;
  let hi = lines.length - 1;
  let ans = -1;
  while (lo <= hi) {
    const mid = (lo + hi) >> 1;
    if (lines[mid]!.startTimeMs <= target) {
      ans = mid;
      lo = mid + 1;
    } else {
      hi = mid - 1;
    }
  }
  return ans;
}
