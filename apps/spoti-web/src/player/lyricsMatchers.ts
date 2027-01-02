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

export interface CandidateTrack {
  id: string;
  title: string;
  artist: string;
  durationMs: number;
}

export interface RawColorLyrics {
  lyrics?: {
    syncType?: string;
    lines?: Array<{
      startTimeMs?: string | number;
      words?: string;
    }>;
  };
}

export interface RawLrclibResponse {
  trackName?: string;
  artistName?: string;
  duration?: number;
  syncedLyrics?: string | null;
  plainLyrics?: string | null;
}

export const TRACK_ID_RE = /^[A-Za-z0-9]{22}$/;
const DURATION_TOLERANCE_SEC = 8;
const LRC_OFFSET_RE = /^\[offset:\s*([+-]?\d+)\s*\]$/i;
const LRC_LINE_RE = /^((?:\[\d{1,3}:\d{2}(?:\.\d{1,3})?\])+)\s*(.*)$/;
const LRC_STAMP_RE = /\[(\d{1,3}):(\d{2})(?:\.(\d{1,3}))?\]/g;

export function normalizeText(s: string | null | undefined): string {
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

export function titleMatches(
  candidateTitle: string,
  expectedTitle: string,
): boolean {
  const got = normalizeText(candidateTitle);
  const want = normalizeText(expectedTitle);
  if (!got || !want) return false;
  if (got === want) return true;
  const gotBase = stripTitleExtras(got);
  const wantBase = stripTitleExtras(want);
  return Boolean(gotBase && wantBase && gotBase === wantBase);
}

export function artistMatches(
  candidateArtist: string,
  expectedArtist: string,
): boolean {
  const want = normalizeText(expectedArtist);
  if (!want) return true;
  const got = normalizeText(candidateArtist);
  if (!got) return false;
  if (got === want || got.includes(want) || want.includes(got)) return true;
  const wantTokens = want.split(" ").filter((t) => t.length >= 2);
  const gotSet = new Set(got.split(" "));
  return wantTokens.length > 0 && wantTokens.every((t) => gotSet.has(t));
}

function durationClose(
  durationMs: number,
  expectedSec: number | undefined,
): boolean {
  if (!expectedSec || expectedSec <= 0 || !durationMs || durationMs <= 0)
    return true;
  return Math.abs(durationMs / 1000 - expectedSec) <= DURATION_TOLERANCE_SEC;
}

export function matchesExpected(
  candidate: CandidateTrack,
  expected?: TrackIdentity,
): boolean {
  if (!expected?.title) return true;
  if (!titleMatches(candidate.title, expected.title)) return false;
  if (expected.artist && !artistMatches(candidate.artist, expected.artist))
    return false;
  return durationClose(candidate.durationMs, expected.durationSec);
}

export function pickBestCandidate(
  candidates: CandidateTrack[],
  expected: TrackIdentity,
): string | null {
  const matches = candidates.filter(
    (c) => TRACK_ID_RE.test(c.id) && matchesExpected(c, expected),
  );
  if (matches.length === 0) return null;
  if (expected.durationSec && expected.durationSec > 0) {
    const wantMs = expected.durationSec * 1000;
    matches.sort(
      (a, b) =>
        Math.abs(a.durationMs - wantMs) - Math.abs(b.durationMs - wantMs),
    );
  }
  return matches[0]!.id;
}

export function extractTrackIdFromHref(
  href: string | null | undefined,
): string | null {
  if (!href) return null;
  const m = href.match(
    /(?:spotify(?::|%3[aA])track(?::|%3[aA])|\/track\/)([A-Za-z0-9]{22})/,
  );
  return m?.[1] ?? null;
}

export function extractAlbumIdFromHref(
  href: string | null | undefined,
): string | null {
  if (!href) return null;
  const m = href.match(
    /(?:spotify(?::|%3[aA])album(?::|%3[aA])|\/album\/)([A-Za-z0-9]{22})/,
  );
  return m?.[1] ?? null;
}

export function buildIdentityCacheKey(
  expected?: TrackIdentity,
  albumId?: string | null,
): string | null {
  if (!expected?.title) return null;
  const title = normalizeText(expected.title);
  if (!title) return null;
  const artist = normalizeText(expected.artist);
  return `${title}|${artist}|${albumId ?? ""}`;
}

export function parseColorLyrics(raw: unknown): SpotifyLyricsResult {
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

export function parseLrcLyrics(
  raw: RawLrclibResponse,
): SpotifyLyricsResult | null {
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
        const startTimeMs = Math.max(
          0,
          (min * 60 + sec) * 1000 + fracMs - offsetMs,
        );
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
