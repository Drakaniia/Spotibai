export interface SpotifyArtist {
  name: string;
  href: string | null;
}

export interface SpotifyTrackState {
  hasTrack: boolean;
  key: string;
  title: string;
  albumHref: string | null;
  albumName: string;
  artists: SpotifyArtist[];
  artistText: string;
  artworkUrl: string | null;
  artworkCandidates: string[];
  playing: boolean;
  positionSec: number;
  durationSec: number;
  sampledAtMs: number;
  shuffle: boolean;
  repeat: "off" | "all" | "one";
  liked: boolean;
  volume: number;
  muted: boolean;
  sourceTitle: string;
  sourceHref: string | null;
}

export function formatTime(totalSec: number): string {
  const s = Math.max(0, Math.floor(Number.isFinite(totalSec) ? totalSec : 0));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}`;
  return `${m}:${String(sec).padStart(2, "0")}`;
}

function parseTime(raw: string | null | undefined): { sec: number; negative: boolean } {
  const text = (raw ?? "").trim();
  if (!text) return { sec: 0, negative: false };
  const negative = text.startsWith("-") || text.startsWith("−");
  const clean = text.replace(/^[-−]\s*/, "");
  const parts = clean.split(":").map((p) => Number.parseInt(p, 10));
  if (parts.some((n) => !Number.isFinite(n))) return { sec: 0, negative: false };
  let sec = 0;
  for (const part of parts) sec = sec * 60 + part;
  return { sec, negative };
}

function parseArtworkSize(sizes: string | undefined): number {
  if (!sizes) return 0;
  let max = 0;
  for (const token of sizes.split(/\s+/)) {
    const [w, h] = token.split("x").map((n) => Number.parseInt(n, 10));
    if (Number.isFinite(w) && Number.isFinite(h)) max = Math.max(max, w * h);
  }
  return max;
}

function buildArtworkCandidates(rawUrls: (string | null | undefined)[]): string[] {
  const out: string[] = [];
  const push = (url: string | null | undefined) => {
    if (!url || !url.startsWith("http") || out.includes(url)) return;
    out.push(url);
  };
  for (const raw of rawUrls) {
    if (!raw) continue;
    // Try Spotify CDN 640px (b273), then 300px (1e02), then the original URL.
    if (/ab67616d0000(?:4851|1e02|b273)/i.test(raw)) {
      push(raw.replace(/ab67616d0000(?:4851|1e02)/i, "ab67616d0000b273"));
      push(raw.replace(/ab67616d0000(?:4851|b273)/i, "ab67616d00001e02"));
    }
    push(raw);
  }
  return out;
}

function readMediaSessionArtwork(): string[] {
  const meta = navigator.mediaSession?.metadata;
  if (!meta?.artwork?.length) return [];
  return [...meta.artwork]
    .sort((a, b) => parseArtworkSize(b.sizes) - parseArtworkSize(a.sizes))
    .map((a) => a.src);
}

function pickBestImageSrc(img: HTMLImageElement | null): string | null {
  if (!img) return null;
  const srcset = img.getAttribute("srcset");
  if (srcset) {
    const candidates = srcset
      .split(",")
      .map((part) => {
        const [url, size] = part.trim().split(/\s+/);
        const weight = size?.endsWith("w")
          ? Number.parseInt(size, 10)
          : size?.endsWith("x")
            ? Number.parseFloat(size) * 100
            : 0;
        return { url, weight: Number.isFinite(weight) ? weight : 0 };
      })
      .filter((c) => Boolean(c.url));
    candidates.sort((a, b) => b.weight - a.weight);
    if (candidates[0]?.url) return candidates[0].url;
  }
  return img.currentSrc || img.src || null;
}

function findBar(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[data-testid="now-playing-bar"]');
}

export function findLikeButton(bar: HTMLElement): HTMLButtonElement | null {
  const widget = bar.querySelector<HTMLElement>(
    '[data-testid="now-playing-widget"]',
  );
  if (widget) {
    const candidates = widget.querySelectorAll<HTMLButtonElement>(
      'button[data-testid="add-button"], button[data-testid="control-button-heart"], button[aria-checked], button[aria-label*="Liked Songs" i], button[aria-label*="Library" i], button[aria-label*="playlist" i]',
    );
    for (const btn of candidates) {
      if (btn.querySelector("img")) continue;
      const tid = btn.getAttribute("data-testid") ?? "";
      if (tid.startsWith("control-button-") && tid !== "control-button-heart") {
        continue;
      }
      return btn;
    }
  }
  return bar.querySelector<HTMLButtonElement>(
    'button[data-testid="add-button"], button[data-testid="control-button-heart"]',
  );
}

export function isLikeButtonLiked(btn: HTMLButtonElement | null): boolean {
  if (!btn) return false;
  if (btn.getAttribute("aria-checked") === "true") return true;
  if (btn.getAttribute("aria-pressed") === "true") return true;
  const label = (btn.getAttribute("aria-label") ?? "").toLowerCase();
  if (
    label.includes("remove from") ||
    label.includes("saved") ||
    label.includes("add to playlist") ||
    label.includes("add to another playlist") ||
    label.includes("change playlist") ||
    label.includes("edit in")
  ) {
    return true;
  }
  // Fallback for non-English locales / Spotify A/B tests: Spotify paints the saved checkmark SVG green.
  const nativeSvg = btn.querySelector<SVGElement>("svg:not([data-spotibai-svg])");
  if (nativeSvg) {
    const cs = getComputedStyle(nativeSvg);
    const color = cs.fill && cs.fill !== "none" ? cs.fill : cs.color;
    const match = color.match(/rgba?\((\d+),\s*(\d+),\s*(\d+)/);
    if (match) {
      const r = Number(match[1]);
      const g = Number(match[2]);
      const b = Number(match[3]);
      if (g > 150 && g > r + 50 && g > b + 40) return true;
    }
  }
  return false;
}

export function isPlayButtonPlaying(btn: HTMLButtonElement | null): boolean {
  if (!btn) return false;
  const label = (btn.getAttribute("aria-label") ?? "").toLowerCase();
  if (label.includes("pause")) return true;
  if (label.includes("play")) return false;
  // Locale fallback: Spotify's native pause SVG draws two vertical bars.
  const nativeSvg = btn.querySelector<SVGElement>("svg:not([data-spotibai-svg])");
  if (!nativeSvg) return false;
  const shapes = nativeSvg.querySelectorAll("path, rect");
  if (shapes.length >= 2) return true;
  const d = shapes[0]?.getAttribute("d") ?? "";
  return (d.match(/M/gi)?.length ?? 0) >= 2;
}

export function readShuffleMode(
  btn: HTMLButtonElement | null,
): "off" | "on" | "smart" {
  const checked = btn?.getAttribute("aria-checked");
  if (checked === "mixed") return "smart";
  if (checked === "true") return "on";
  return "off";
}

export function readRepeatMode(
  btn: HTMLButtonElement | null,
): "off" | "all" | "one" {
  if (!btn) return "off";
  const label = (btn.getAttribute("aria-label") ?? "").toLowerCase();
  const checked = btn.getAttribute("aria-checked");
  if (checked === "mixed" || label.includes("disable repeat")) return "one";
  if (checked === "true" || label.includes("enable repeat one")) return "all";
  return "off";
}

function readContextSource(albumName: string): { title: string; href: string | null } {
  const h1 = document.querySelector<HTMLElement>(
    '#main-view [data-testid="entityTitle"] h1, #main-view main h1',
  );
  const path = location.pathname;
  const heading = h1?.textContent?.trim();
  if (
    heading &&
    (path.startsWith("/playlist/") ||
      path.startsWith("/album/") ||
      path.startsWith("/artist/") ||
      path.startsWith("/collection/"))
  ) {
    return { title: heading, href: path };
  }
  if (albumName) return { title: albumName, href: null };
  return { title: "Spotify", href: "/" };
}

function readRangePositionSec(
  bar: HTMLElement,
  durationSec: number,
  fallbackSec: number,
): number {
  const input = bar.querySelector<HTMLInputElement>(
    '[data-testid="playback-progressbar"] input[type="range"]',
  );
  if (!input) return fallbackSec;
  const val = Number.parseFloat(input.value);
  const max = Number.parseFloat(input.max || "0");
  if (!Number.isFinite(val) || !Number.isFinite(max) || max <= 0) return fallbackSec;
  let sec: number;
  if (max <= 1.5) {
    if (durationSec <= 0) return fallbackSec;
    sec = val * durationSec;
  } else if (durationSec > 0 && max <= durationSec + 5) {
    sec = val;
  } else {
    // Spotify's range input reports milliseconds when max >> durationSec.
    sec = val / 1000;
  }
  if (!Number.isFinite(sec) || sec < 0) return fallbackSec;
  if (durationSec > 0) sec = Math.min(durationSec, sec);
  // Guard against stale slider values during track transitions.
  return Math.abs(sec - fallbackSec) <= 2.5 ? sec : fallbackSec;
}

export function readSpotifyState(prev?: SpotifyTrackState): SpotifyTrackState {
  const bar = findBar();
  if (!bar) {
    return {
      hasTrack: false,
      key: "",
      title: "",
      albumHref: null,
      albumName: "",
      artists: [],
      artistText: "",
      artworkUrl: null,
      artworkCandidates: [],
      playing: false,
      positionSec: 0,
      durationSec: 0,
      sampledAtMs: performance.now(),
      shuffle: false,
      repeat: "off",
      liked: false,
      volume: 1,
      muted: false,
      sourceTitle: "Spotify",
      sourceHref: "/",
    };
  }

  const mediaMeta = navigator.mediaSession?.metadata;
  const titleEl = bar.querySelector<HTMLElement>(
    '[data-testid="context-item-info-title"] a, [data-testid="context-item-link"], [data-testid="context-item-info-title"]',
  );
  const title = mediaMeta?.title?.trim() || titleEl?.textContent?.trim() || "";
  const albumLinkEl =
    titleEl instanceof HTMLAnchorElement
      ? titleEl
      : bar.querySelector<HTMLAnchorElement>('[data-testid="context-item-info-title"] a');
  const albumHref = albumLinkEl?.getAttribute("href") ?? null;

  const widget = bar.querySelector('[data-testid="now-playing-widget"]') ?? bar;
  const artistNodeList = widget.querySelectorAll<HTMLAnchorElement>(
    '[data-testid="context-item-info-artist"], [data-testid="context-item-info-subtitles"] a, a[href*="/artist/"]',
  );
  const seenArtists = new Set<string>();
  const artists: SpotifyArtist[] = [];
  for (const a of artistNodeList) {
    const name = a.textContent?.trim() ?? "";
    if (!name || seenArtists.has(name.toLowerCase())) continue;
    seenArtists.add(name.toLowerCase());
    artists.push({ name, href: a.getAttribute("href") });
  }
  const domArtistText =
    artists.length > 0
      ? artists.map((a) => a.name).join(", ")
      : widget
          .querySelector(
            '[data-testid="context-item-info-subtitles"], [data-testid="context-item-info-show"]',
          )
          ?.textContent?.trim() ?? "";
  const artistText = mediaMeta?.artist?.trim() || domArtistText;

  const img = bar.querySelector<HTMLImageElement>(
    '[data-testid="now-playing-widget"] img, [data-testid="cover-art-image"], img',
  );
  const panelArtImg = document.querySelector<HTMLImageElement>(
    '#Desktop_PanelContainer_Id [data-testid="cover-art-image"], #Desktop_PanelContainer_Id img[src*="ab67616d"]',
  );
  const artworkCandidates = buildArtworkCandidates([
    ...readMediaSessionArtwork(),
    pickBestImageSrc(panelArtImg),
    pickBestImageSrc(img),
  ]);
  const artworkUrl = artworkCandidates[0] ?? null;
  const rawArt = artworkUrl;

  const playBtn = bar.querySelector<HTMLButtonElement>(
    'button[data-testid="control-button-playpause"]',
  );
  const playing = isPlayButtonPlaying(playBtn);

  const posParsed = parseTime(
    bar.querySelector('[data-testid="playback-position"]')?.textContent,
  );
  const durParsed = parseTime(
    bar.querySelector('[data-testid="playback-duration"]')?.textContent,
  );
  const durationSec = durParsed.negative
    ? posParsed.sec + durParsed.sec
    : durParsed.sec;
  const positionSec = readRangePositionSec(bar, durationSec, posParsed.sec);

  const shuffleBtn = bar.querySelector<HTMLButtonElement>(
    'button[data-testid="control-button-shuffle"]',
  );
  const shuffle = readShuffleMode(shuffleBtn) !== "off";

  const repeatBtn = bar.querySelector<HTMLButtonElement>(
    'button[data-testid="control-button-repeat"]',
  );
  const repeat = readRepeatMode(repeatBtn);

  const likeBtn = findLikeButton(bar);
  const liked = isLikeButtonLiked(likeBtn);

  const volInput = bar.querySelector<HTMLInputElement>(
    '[data-testid="volume-bar"] input[type="range"]',
  );
  const muteBtn = bar.querySelector<HTMLButtonElement>(
    '[data-testid="volume-bar-toggle-mute-button"]',
  );
  const muteLabel = (muteBtn?.getAttribute("aria-label") ?? "").toLowerCase();
  const rawVol = volInput ? Number.parseFloat(volInput.value) : NaN;
  const volume = Number.isFinite(rawVol) ? Math.min(1, Math.max(0, rawVol)) : (prev?.volume ?? 1);
  const muted = muteLabel.includes("unmute") || volume === 0;

  const albumName =
    mediaMeta?.album?.trim() ||
    bar.querySelector('[data-testid="context-item-info-album"]')?.textContent?.trim() ||
    "";
  const src = readContextSource(albumName);

  const key = `${title}|${artistText}|${rawArt ?? ""}`;
  const timeChanged = !prev || prev.positionSec !== positionSec || prev.key !== key || prev.playing !== playing;

  return {
    hasTrack: title.length > 0,
    key,
    title,
    albumHref,
    albumName,
    artists,
    artistText,
    artworkUrl,
    artworkCandidates,
    playing,
    positionSec,
    durationSec,
    sampledAtMs: timeChanged ? performance.now() : prev.sampledAtMs,
    shuffle,
    repeat,
    liked,
    volume,
    muted,
    sourceTitle: src.title,
    sourceHref: albumHref ?? src.href,
  };
}

function setRangeValue(input: HTMLInputElement, value: number): boolean {
  const min = Number.parseFloat(input.min || "0");
  const max = Number.parseFloat(input.max || "1");
  const clamped = Math.min(max, Math.max(min, value));
  const setter = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )?.set;
  if (!setter) return false;
  setter.call(input, String(clamped));
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

function clickBarAtFraction(container: Element, fraction: number): void {
  const clamped = Math.min(1, Math.max(0, fraction));
  const rect = container.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return;
  const x = rect.left + rect.width * clamped;
  const y = rect.top + rect.height / 2;
  const init: PointerEventInit = {
    bubbles: true,
    cancelable: true,
    clientX: x,
    clientY: y,
    button: 0,
    pointerId: 1,
    pointerType: "mouse",
  };
  container.dispatchEvent(new PointerEvent("pointerdown", init));
  container.dispatchEvent(new MouseEvent("mousedown", init));
  container.dispatchEvent(new PointerEvent("pointerup", init));
  container.dispatchEvent(new MouseEvent("mouseup", init));
  container.dispatchEvent(new MouseEvent("click", init));
}

export const spotifyControls = {
  togglePlay(): void {
    findBar()
      ?.querySelector<HTMLButtonElement>('button[data-testid="control-button-playpause"]')
      ?.click();
  },
  skip(dir: 1 | -1): void {
    const sel =
      dir > 0
        ? 'button[data-testid="control-button-skip-forward"]'
        : 'button[data-testid="control-button-skip-back"]';
    findBar()?.querySelector<HTMLButtonElement>(sel)?.click();
  },
  toggleShuffle(): void {
    findBar()
      ?.querySelector<HTMLButtonElement>('button[data-testid="control-button-shuffle"]')
      ?.click();
  },
  cycleRepeat(): void {
    findBar()
      ?.querySelector<HTMLButtonElement>('button[data-testid="control-button-repeat"]')
      ?.click();
  },
  toggleLike(): void {
    const bar = findBar();
    if (bar) findLikeButton(bar)?.click();
  },
  seekTo(seconds: number, durationSec: number): void {
    const bar = findBar();
    if (!bar || durationSec <= 0) return;
    const progressRoot = bar.querySelector('[data-testid="playback-progressbar"]');
    if (!progressRoot) return;
    const input = progressRoot.querySelector<HTMLInputElement>('input[type="range"]');
    if (input) {
      const max = Number.parseFloat(input.max || "0");
      if (Number.isFinite(max) && max > 0) {
        const fraction = Math.min(1, Math.max(0, seconds / durationSec));
        const normalized =
          max <= 1.5 ? fraction : max <= durationSec + 5 ? seconds : fraction * max;
        if (setRangeValue(input, normalized)) return;
      }
    }
    const track =
      progressRoot.querySelector('[data-testid="progress-bar-background"]') ??
      progressRoot.querySelector('[data-testid="progress-bar"]') ??
      progressRoot;
    clickBarAtFraction(track, seconds / durationSec);
  },
  setVolume(volume: number): void {
    const bar = findBar();
    if (!bar) return;
    const volRoot = bar.querySelector('[data-testid="volume-bar"]');
    if (!volRoot) return;
    const clamped = Math.min(1, Math.max(0, volume));
    const input = volRoot.querySelector<HTMLInputElement>('input[type="range"]');
    if (input && setRangeValue(input, clamped)) return;
    const track =
      volRoot.querySelector('[data-testid="progress-bar-background"]') ??
      volRoot.querySelector('[data-testid="progress-bar"]') ??
      volRoot;
    clickBarAtFraction(track, clamped);
  },
  toggleMute(): void {
    findBar()
      ?.querySelector<HTMLButtonElement>('[data-testid="volume-bar-toggle-mute-button"]')
      ?.click();
  },
};
