// Derived from OpenTune web/app/src/lib/artworkColor.ts and meshPalette.ts (GPL-3.0).
// Modified 2026-12-05 for Spotibai.

export type Rgb = [number, number, number];

export interface ArtworkTheme {
	/** Vivid cover-derived accent readable on dark surfaces. */
	accent: string;
	/** Multi-stop dark gradient shaped so white text stays WCAG AA compliant. */
	backdrop: string;
	/** Top-left radial tint for the mini player. */
	miniGlow: string;
}

const FALLBACK_PALETTE = ['#b2382f', '#8a5a44', '#2a4f7a', '#5b6a9c', '#9c437b', '#2f6a5a'];

function clampByte(n: number): number {
	return Math.round(Math.min(255, Math.max(0, n)));
}

/** Caps brightness and boosts saturation so white text stands crisply on top (meshPalette.ts). */
export function shapeBackdropRgb([r, g, b]: Rgb): Rgb {
	const gray = 0.2126 * r + 0.7152 * g + 0.0722 * b;
	const sat: Rgb = [
		gray + (r - gray) * 1.25,
		gray + (g - gray) * 1.25,
		gray + (b - gray) * 1.25
	];
	const lum = gray / 255;
	// Cap luminance <= 0.24 so #f2f2f3 text exceeds 7:1 contrast and secondary text exceeds 4.5:1.
	const k = lum > 0.24 ? 0.24 / lum : 1;
	return [clampByte(sat[0] * k), clampByte(sat[1] * k), clampByte(sat[2] * k)];
}

/** Most vivid hue bucket from RGBA pixel data (artworkColor.ts vibrantGlow). */
export function vibrantAccent(data: Uint8ClampedArray | number[], fallback = '#e53935'): string {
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
		const sat = chroma === 0 ? 0 : chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
		const w = sat * sat * Math.max(0, 1 - Math.abs(l - 0.5) * 1.7) * (chroma / 255);
		total += 1;
		if (w <= 0) continue;
		let hue =
			max === r ? ((g - b) / chroma) % 6 : max === g ? (b - r) / chroma + 2 : (r - g) / chroma + 4;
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
			weight[k]! + 0.5 * (weight[(k + 1) % BUCKETS]! + weight[(k + BUCKETS - 1) % BUCKETS]!);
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
	for (const k of [best, (best + 1) % BUCKETS, (best + BUCKETS - 1) % BUCKETS]) {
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
		max === r ? ((g - b) / chroma) % 6 : max === g ? (b - r) / chroma + 2 : (r - g) / chroma + 4;
	hue = Math.round((hue * 60 + 360) % 360);
	const l = (max + min) / 510;
	const sat = chroma / 255 / (1 - Math.abs(2 * l - 1) || 1);
	return `hsl(${hue} ${Math.round(Math.min(0.88, Math.max(sat, 0.55)) * 100)}% ${Math.round(
		Math.min(0.62, Math.max(l, 0.52)) * 100
	)}%)`;
}

/** Builds a theme from RGBA pixel data sampled on a square canvas. */
export function extractArtworkTheme(
	data: Uint8ClampedArray | number[],
	side: number,
	fallbackAccent = '#e53935'
): ArtworkTheme {
	const half = Math.max(1, Math.floor(side / 2));
	const quads: [number, number, number, number][] = [
		[0, 0, 0, 0],
		[0, 0, 0, 0],
		[0, 0, 0, 0],
		[0, 0, 0, 0]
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
		shapeBackdropRgb(n > 0 ? [r / n, g / n, b / n] : [28, 26, 26])
	) as [Rgb, Rgb, Rgb, Rgb];

	const rgb = ([r, g, b]: Rgb) => `rgb(${r} ${g} ${b})`;
	const accent = vibrantAccent(data, fallbackAccent);
	const backdrop = [
		`radial-gradient(110% 70% at 15% 12%, ${rgb(tl)} 0%, transparent 72%)`,
		`radial-gradient(100% 65% at 88% 22%, ${rgb(tr)} 0%, transparent 70%)`,
		`radial-gradient(110% 70% at 20% 75%, ${rgb(bl)} 0%, transparent 75%)`,
		`linear-gradient(180deg, ${rgb(tl)} 0%, ${rgb(br)} 56%, #121110 100%)`
	].join(', ');
	const miniGlow = `radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, ${accent} 38%, transparent), transparent 72%)`;
	return { accent, backdrop, miniGlow };
}

export function themeFromColor(accent: string): ArtworkTheme {
	return {
		accent,
		backdrop: `linear-gradient(180deg, color-mix(in srgb, ${accent} 44%, #000) 0%, color-mix(in srgb, ${accent} 24%, #181716) 56%, #121110 100%)`,
		miniGlow: `radial-gradient(120% 160% at 0% 0%, color-mix(in srgb, ${accent} 35%, transparent), transparent 70%)`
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
	fallbackAccent = '#e53935'
): Promise<ArtworkTheme> {
	const known = cache.get(url);
	if (known) return known;
	if (typeof Image === 'undefined' || typeof document === 'undefined') {
		return themeFromColor(fallbackAccent);
	}
	const image = new Image();
	image.crossOrigin = 'anonymous';
	image.referrerPolicy = 'no-referrer';
	image.decoding = 'async';
	image.src = url;
	await image.decode();
	const side = 24;
	const canvas = document.createElement('canvas');
	canvas.width = canvas.height = side;
	const ctx = canvas.getContext('2d', { willReadFrequently: true });
	if (!ctx) return themeFromColor(fallbackAccent);
	ctx.drawImage(image, 0, 0, side, side);
	const { data } = ctx.getImageData(0, 0, side, side);
	const theme = extractArtworkTheme(data, side, fallbackAccent);
	cache.set(url, theme);
	return theme;
}
