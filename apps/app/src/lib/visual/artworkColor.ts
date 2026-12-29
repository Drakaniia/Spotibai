// Modified 2026-12-05 for Spotibai.

import { artworkAtPixels } from "./artwork";
export type Rgb = [number, number, number];

export interface ArtworkTheme {
  /** Vivid cover-derived accent readable on dark surfaces. */
  accent: string;
  /** Multi-stop dark gradient shaped so white text stays WCAG AA compliant. */
  backdrop: string;
  /** Top-left radial tint for the mini player. */
  miniGlow: string;
}

const FALLBACK_PALETTE = [
  "#b2382f",
  "#8a5a44",
  "#2a4f7a",
  "#5b6a9c",
  "#9c437b",
  "#2f6a5a",
];

function clampByte(n: number): number {
  return Math.round(Math.min(255, Math.max(0, n)));
}

/** Caps brightness and boosts saturation so white text stands crisply on top (meshPalette.ts). */
export function shapeBackdropRgb([r, g, b]: Rgb): Rgb {
  const gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  const sat: Rgb = [
    gray + (r - gray) * 1.25,
    gray + (g - gray) * 1.25,
    gray + (b - gray) * 1.25,
  ];
  const lum = gray / 255;
  // Cap luminance <= 0.24 so #f2f2f3 text exceeds 7:1 contrast and secondary text exceeds 4.5:1.
  const k = lum > 0.24 ? 0.24 / lum : 1;
  return [clampByte(sat[0] * k), clampByte(sat[1] * k), clampByte(sat[2] * k)];
}

/** Most vivid hue bucket from RGBA pixel data (artworkColor.ts vibrantGlow). */
export function vibrantAccent(
  data: Uint8ClampedArray | number[],
  fallback = "#e53935",
): string {
  const BUCKETS = 24;
  const weight = new Array<number>(BUCKETS).fill(0);
  const sums = Array.from({ length: BUCKETS }, () => [0, 0, 0]);
  let total = 0;
  for (let i = 0; i + 2 < data.length; i += 4) {
    const r = data[i]!,
      g = data[i + 1]!,
      b = data[i + 2]!;
    const max = Math.max(r, g, b),
      min = Math.min(r, g, b),
      chroma = max - min;
    const l = (max + min) / 510;
    const sat =
      chroma === 0 ? 0 : chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
    const w =
      sat * sat * Math.max(0, 1 - Math.abs(l - 0.5) * 1.7) * (chroma / 255);
    total += 1;
    if (w <= 0) continue;
    let hue =
      max === r
        ? ((g - b) / chroma) % 6
        : max === g
          ? (b - r) / chroma + 2
          : (r - g) / chroma + 4;
    hue = (hue * 60 + 360) % 360;
    const k = Math.floor(hue / (360 / BUCKETS)) % BUCKETS;
    weight[k]! += w;
    sums[k]![0]! += r * w;
    sums[k]![1]! += g * w;
    sums[k]![2]! += b * w;
  }
  let best = 0;
  let bestScore = -1;
  for (let k = 0; k < BUCKETS; k++) {
    const score =
      weight[k]! +
      0.5 * (weight[(k + 1) % BUCKETS]! + weight[(k + BUCKETS - 1) % BUCKETS]!);
    if (score > bestScore) {
      bestScore = score;
      best = k;
    }
  }
  if (total === 0 || bestScore / total < 0.003) return fallback;
  let r = 0,
    g = 0,
    b = 0,
    w = 0;
  for (const k of [
    best,
    (best + 1) % BUCKETS,
    (best + BUCKETS - 1) % BUCKETS,
  ]) {
    r += sums[k]![0]!;
    g += sums[k]![1]!;
    b += sums[k]![2]!;
    w += weight[k]!;
  }
  [r, g, b] = [r / w, g / w, b / w];
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b),
    chroma = max - min || 1;
  let hue =
    max === r
      ? ((g - b) / chroma) % 6
      : max === g
        ? (b - r) / chroma + 2
        : (r - g) / chroma + 4;
  hue = Math.round((hue * 60 + 360) % 360);
  const l = (max + min) / 510;
  const sat = chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
  return `hsl(${hue} ${Math.round(Math.min(0.88, Math.max(sat, 0.55)) * 100)}% ${Math.round(
    Math.min(0.62, Math.max(l, 0.52)) * 100,
  )}%)`;
}

/** Builds a theme from RGBA pixel data sampled on a square canvas. */
export function extractArtworkTheme(
  data: Uint8ClampedArray | number[],
  side: number,
  fallbackAccent = "#e53935",
): ArtworkTheme {
  const half = Math.max(1, Math.floor(side / 2));
  const quads: [number, number, number, number][] = [
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
    [0, 0, 0, 0],
  ];
  for (let y = 0; y < side; y++) {
    for (let x = 0; x < side; x++) {
      const i = (y * side + x) * 4;
      if (i + 2 >= data.length) continue;
      const q = (y >= half ? 2 : 0) + (x >= half ? 1 : 0);
      quads[q]![0] += data[i]!;
      quads[q]![1] += data[i + 1]!;
      quads[q]![2] += data[i + 2]!;
      quads[q]![3] += 1;
    }
  }
  const [tl, tr, bl, br] = quads.map(([r, g, b, n]) =>
    shapeBackdropRgb(n > 0 ? [r / n, g / n, b / n] : [28, 26, 26]),
  ) as [Rgb, Rgb, Rgb, Rgb];

  const rgb = ([r, g, b]: Rgb) => `rgb(${r} ${g} ${b})`;
  const accent = vibrantAccent(data, fallbackAccent);
  const backdrop = [
    `radial-gradient(110% 70% at 15% 12%, ${rgb(tl)} 0%, transparent 72%)`,
    `radial-gradient(100% 65% at 88% 22%, ${rgb(tr)} 0%, transparent 70%)`,
    `radial-gradient(110% 70% at 20% 75%, ${rgb(bl)} 0%, transparent 75%)`,
    `linear-gradient(180deg, ${rgb(tl)} 0%, ${rgb(br)} 56%, #121110 100%)`,
  ].join(", ");
  const miniGlow = `radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, ${accent} 38%, transparent), transparent 72%)`;
  return { accent, backdrop, miniGlow };
}

export function themeFromColor(accent: string): ArtworkTheme {
  return {
    accent,
    backdrop: `linear-gradient(180deg, color-mix(in srgb, ${accent} 44%, #000) 0%, color-mix(in srgb, ${accent} 24%, #181716) 56%, #121110 100%)`,
    miniGlow: `radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, ${accent} 35%, transparent), transparent 70%)`,
  };
}

export function fallbackAccentForId(id: string): string {
  let h = 0;
  for (let i = 0; i < id.length; i++) h = (h * 31 + id.charCodeAt(i)) | 0;
  return FALLBACK_PALETTE[Math.abs(h) % FALLBACK_PALETTE.length]!;
}

const cache = new Map<string, ArtworkTheme>();

export async function measureArtworkTheme(
  url: string,
  fallbackAccent = "#e53935",
): Promise<ArtworkTheme> {
  const known = cache.get(url);
  if (known) return known;
  if (typeof Image === "undefined" || typeof document === "undefined") {
    return themeFromColor(fallbackAccent);
  }
  const image = new Image();
  image.crossOrigin = "anonymous";
  image.referrerPolicy = "no-referrer";
  image.decoding = "async";
  image.src = url;
  await image.decode();
  const side = 24;
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = side;
  const ctx = canvas.getContext("2d", { willReadFrequently: true });
  if (!ctx) return themeFromColor(fallbackAccent);
  ctx.drawImage(image, 0, 0, side, side);
  const { data } = ctx.getImageData(0, 0, side, side);
  const theme = extractArtworkTheme(data, side, fallbackAccent);
  cache.set(url, theme);
  return theme;
}

// --- Page colour, like accent and glow. ---

export interface ArtworkColor {
  /** The background colour behind the page ("joe colour", report §3). */
  background: string;
  /** Whether text on it should be light (a dark colour) or dark. */
  dark: boolean;
  /**
   * The cover's hue as a clear, light accent for the liked star on the
   * player's dark backdrop. Absent for a grey cover.
   */
  accent?: string;
  /**
   * The cover's most vivid colour, set bright enough to glow on a dark page (Home's accent glow):
   * its strongest hue rather than its average, which for most covers is a muddy dark. A soft
   * silver for a black-and-white cover.
   */
  glow?: string;
}

/**
 * The glow colour from a cover's pixels (RGBA, 0–255): each pixel's hue, weighted by how
 * colourful and how mid-bright it is (near-black, near-white and grey pixels count for little),
 * summed in 24 hue buckets; the strongest bucket and its neighbours give the hue and colour,
 * then lightness and saturation are set where a glow reads well on near-black. A cover with
 * almost no colour gives silver.
 */
export function vibrantGlow(data: Uint8ClampedArray | number[]): string {
  const BUCKETS = 24;
  const weight = new Array<number>(BUCKETS).fill(0);
  const sums = Array.from({ length: BUCKETS }, () => [0, 0, 0]);
  let total = 0;
  for (let i = 0; i + 2 < data.length; i += 4) {
    const r = data[i]!,
      g = data[i + 1]!,
      b = data[i + 2]!;
    const max = Math.max(r, g, b),
      min = Math.min(r, g, b),
      chroma = max - min;
    const l = (max + min) / 510;
    const sat =
      chroma === 0 ? 0 : chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
    // Colourful and neither too dark nor washed out: the pixels that carry the cover's colour.
    const w =
      sat * sat * Math.max(0, 1 - Math.abs(l - 0.5) * 1.7) * (chroma / 255);
    total += 1;
    if (w <= 0) continue;
    let hue =
      max === r
        ? ((g - b) / chroma) % 6
        : max === g
          ? (b - r) / chroma + 2
          : (r - g) / chroma + 4;
    hue = (hue * 60 + 360) % 360;
    const k = Math.floor(hue / (360 / BUCKETS)) % BUCKETS;
    weight[k]! += w;
    sums[k]![0]! += r * w;
    sums[k]![1]! += g * w;
    sums[k]![2]! += b * w;
  }
  let best = 0;
  let bestScore = -1;
  for (let k = 0; k < BUCKETS; k++) {
    const score =
      weight[k]! +
      0.5 * (weight[(k + 1) % BUCKETS]! + weight[(k + BUCKETS - 1) % BUCKETS]!);
    if (score > bestScore) {
      bestScore = score;
      best = k;
    }
  }
  // Too little colour anywhere: a soft silver rather than a muddy or black glow.
  if (total === 0 || bestScore / total < 0.003) return "hsl(220 8% 72%)";
  let r = 0,
    g = 0,
    b = 0,
    w = 0;
  for (const k of [
    best,
    (best + 1) % BUCKETS,
    (best + BUCKETS - 1) % BUCKETS,
  ]) {
    r += sums[k]![0]!;
    g += sums[k]![1]!;
    b += sums[k]![2]!;
    w += weight[k]!;
  }
  [r, g, b] = [r / w, g / w, b / w];
  const max = Math.max(r, g, b),
    min = Math.min(r, g, b),
    chroma = max - min || 1;
  let hue =
    max === r
      ? ((g - b) / chroma) % 6
      : max === g
        ? (b - r) / chroma + 2
        : (r - g) / chroma + 4;
  hue = Math.round((hue * 60 + 360) % 360);
  const l = (max + min) / 510;
  const sat = chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
  return `hsl(${hue} ${Math.round(Math.min(0.9, Math.max(sat, 0.55)) * 100)}% ${Math.round(Math.min(0.62, Math.max(l, 0.5)) * 100)}%)`;
}

/**
 * The liked star's colour from the cover's average [r, g, b] (0–255): its hue,
 * pushed up to a clear saturation and set light, so it reads on the player's
 * backdrop, which always fades to near-black, however dark or pale the cover.
 * Null for a cover that is all greys, where the hue means nothing.
 */
export function likeAccent(r: number, g: number, b: number): string | null {
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const chroma = max - min;
  if (chroma < 18) return null;
  let hue: number;
  if (max === r) hue = ((g - b) / chroma) % 6;
  else if (max === g) hue = (b - r) / chroma + 2;
  else hue = (r - g) / chroma + 4;
  hue = Math.round((hue * 60 + 360) % 360);
  const lightness = (max + min) / 510;
  const saturation = chroma / 255 / (1 - Math.abs(2 * lightness - 1) || 1);
  const s = Math.round(Math.max(saturation, 0.65) * 100);
  return `hsl(${hue} ${Math.min(s, 100)}% 68%)`;
}

const colorCache = new Map<string, ArtworkColor>();

/**
 * The artwork's average colour, drawn from a tiny copy of it on a canvas.
 * YouTube's image hosts send `Access-Control-Allow-Origin: *`, so the canvas
 * stays readable without the extension.
 */
async function measure(url: string): Promise<ArtworkColor> {
  const image = new Image();
  image.crossOrigin = "anonymous";
  image.referrerPolicy = "no-referrer";
  image.decoding = "async";
  // 60px: a size YouTube's pages request, so the CDN has it cached (lib/artwork.ts).
  image.src = artworkAtPixels(url, 60);
  await image.decode();
  const canvas = document.createElement("canvas");
  canvas.width = canvas.height = 24;
  const context = canvas.getContext("2d", { willReadFrequently: true })!;
  context.drawImage(image, 0, 0, 24, 24);
  // 24×24 for the glow's colour search; the average below is the same at any size.
  const { data } = context.getImageData(0, 0, 24, 24);
  let r = 0;
  let g = 0;
  let b = 0;
  for (let i = 0; i < data.length; i += 4) {
    r += data[i]!;
    g += data[i + 1]!;
    b += data[i + 2]!;
  }
  const n = data.length / 4;
  [r, g, b] = [r / n, g / n, b / n];
  // Apple darkens the colour behind its dark layout; keep text legible.
  const luminance = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
  const dark = luminance < 0.6;
  const k = dark ? Math.min(1, 0.55 / Math.max(luminance, 0.05)) * 0.6 : 1;
  const scale = (v: number) => Math.round(dark ? Math.min(v * k, 90) : v);
  const accent = likeAccent(r, g, b) ?? undefined;
  return {
    background: `rgb(${scale(r)}, ${scale(g)}, ${scale(b)})`,
    dark,
    accent,
    glow: vibrantGlow(data),
  };
}

/** The cover's page colour (cached); null when the image can't be read. */
export async function artworkColor(
  url: string | null | undefined,
): Promise<ArtworkColor | null> {
  if (!url) return null;
  const known = colorCache.get(url);
  if (known) return known;
  try {
    const measured = await measure(url);
    colorCache.set(url, measured);
    return measured;
  } catch {
    return null;
  }
}
