// Persisted user preferences for Appearance, Lyrics, and Playback settings (SPEC §4).

import { isMobileBrowser } from '../platform/platform';

export interface LyricsSourceMeta {
	id: string;
	label: string;
	detail: string;
	wordSynced: boolean;
}

export const LYRICS_SOURCES: readonly LyricsSourceMeta[] = [
	{
		id: 'lrc-red',
		label: 'lrc.red',
		detail: 'Apple timings by recording, syllable by syllable',
		wordSynced: true
	},
	{
		id: 'bini',
		label: 'BiniLyrics',
		detail: 'Word-by-word timings matched on the recording',
		wordSynced: true
	},
	{
		id: 'better-lyrics',
		label: 'BetterLyrics',
		detail: 'Word-by-word timings from Apple Music catalogue',
		wordSynced: true
	},
	{
		id: 'better-lyrics-portato',
		label: 'BetterLyrics Portato',
		detail: 'Karaoke timings through BetterLyrics',
		wordSynced: true
	},
	{
		id: 'unison',
		label: 'Unison',
		detail: 'Community-contributed synced lyrics',
		wordSynced: true
	},
	{
		id: 'lrclib',
		label: 'LRCLIB',
		detail: 'Line-synced fallback, high availability',
		wordSynced: false
	}
];

export const SEED_COLORS: readonly { name: string; hex: string }[] = [
	{ name: 'Crimson', hex: '#e53935' },
	{ name: 'Amber', hex: '#e67e22' },
	{ name: 'Emerald', hex: '#2fa866' },
	{ name: 'Ocean', hex: '#3478f6' },
	{ name: 'Violet', hex: '#8e5bd8' },
	{ name: 'Rose', hex: '#d6337a' }
];

export type PageTone = 'auto' | 'dark' | 'light';

export const SPECTRUM_STYLES = ['waves', 'bars', 'mirror', 'dots'] as const;
export type SpectrumStyle = (typeof SPECTRUM_STYLES)[number];
/** How far ahead of the reported position the Android spectrum reads, to cover output latency. */
export const SPECTRUM_LEADS_MS = [0, 150, 300, 450] as const;

export type OnboardingAppearance = Pick<PersistedSettings, 'pureBlack' | 'liquidGlass' | 'artworkAccent' | 'seedColor'>;

export interface PersistedSettings {
	pureBlack: boolean;
	/** Liquid Glass lens on the floating dock and mini player (Chromium only). */
	liquidGlass: boolean;
	/** Detail-page tint: the artwork's own colour, or always a dark or light shade of it. */
	pageTone: PageTone;
	artworkAccent: boolean;
	seedColor: string;
	reducedMotion: boolean;
	seekbarVisualizer: boolean;
	spectrumStyle: SpectrumStyle;
	/** A large, faint spectrum behind the full-screen player. */
	spectrumBackdrop: boolean;
	/** A radial spectrum behind the full-screen artwork. */
	artworkRing: boolean;
	ringStyle: SpectrumStyle;
	spectrumLeadMs: number;
	lyricsOrder: string[];
	lyricsDisabled: string[];
	wordHighlight: boolean;
	lyricsLargeText: boolean;
	/** Show audio quality pill beside the song title instead of below/above controls. */
	qualityBesideTitle: boolean;
	autoplay: boolean;
	crossfade: boolean;
	crossfadeSec: number;
}

const STORAGE_KEY = 'spotibai.settings.v1';

const DEFAULT_ORDER = LYRICS_SOURCES.map((s) => s.id);

export function defaultSettings(): PersistedSettings {
	return {
		pureBlack: true,
		liquidGlass: typeof navigator === 'undefined' || !isMobileBrowser(),
		pageTone: 'auto',
		artworkAccent: true,
		seedColor: '#e53935',
		reducedMotion: false,
		seekbarVisualizer: false,
		spectrumStyle: 'waves',
		spectrumBackdrop: true,
		artworkRing: true,
		ringStyle: 'bars',
		spectrumLeadMs: 300,
		lyricsOrder: [...DEFAULT_ORDER],
		lyricsDisabled: [],
		wordHighlight: true,
		lyricsLargeText: false,
		qualityBesideTitle: false,
		autoplay: true,
		crossfade: false,
		crossfadeSec: 6
	};
}

export function clampCrossfadeSec(value: unknown): number {
	return typeof value === 'number' && Number.isFinite(value) ? Math.min(12, Math.max(1, Math.round(value))) : 6;
}

function normalizeOrder(saved: unknown): string[] {
	const valid = new Set(DEFAULT_ORDER);
	const out: string[] = [];
	if (Array.isArray(saved)) {
		for (const id of saved) {
			if (typeof id === 'string' && valid.has(id) && !out.includes(id)) {
				out.push(id);
			}
		}
	}
	for (const id of DEFAULT_ORDER) {
		if (!out.includes(id)) out.push(id);
	}
	return out;
}

function loadFromStorage(): PersistedSettings {
	const base = defaultSettings();
	if (typeof localStorage === 'undefined') return base;
	try {
		const raw = localStorage.getItem(STORAGE_KEY);
		if (!raw) return base;
		const parsed = JSON.parse(raw) as Partial<PersistedSettings>;
		const valid = new Set(DEFAULT_ORDER);
		return {
			pureBlack: typeof parsed.pureBlack === 'boolean' ? parsed.pureBlack : base.pureBlack,
			liquidGlass: typeof parsed.liquidGlass === 'boolean' ? parsed.liquidGlass : base.liquidGlass,
			pageTone: (['auto', 'dark', 'light'] as const).includes(parsed.pageTone as PageTone)
				? (parsed.pageTone as PageTone)
				: base.pageTone,
			artworkAccent:
				typeof parsed.artworkAccent === 'boolean' ? parsed.artworkAccent : base.artworkAccent,
			seedColor:
				typeof parsed.seedColor === 'string' && /^#[0-9a-f]{6}$/i.test(parsed.seedColor)
					? parsed.seedColor
					: base.seedColor,
			reducedMotion:
				typeof parsed.reducedMotion === 'boolean' ? parsed.reducedMotion : base.reducedMotion,
			seekbarVisualizer:
				typeof parsed.seekbarVisualizer === 'boolean'
					? parsed.seekbarVisualizer
					: base.seekbarVisualizer,
			spectrumStyle: SPECTRUM_STYLES.includes(parsed.spectrumStyle as SpectrumStyle)
				? (parsed.spectrumStyle as SpectrumStyle)
				: base.spectrumStyle,
			spectrumBackdrop:
				typeof parsed.spectrumBackdrop === 'boolean' ? parsed.spectrumBackdrop : base.spectrumBackdrop,
			artworkRing: typeof parsed.artworkRing === 'boolean' ? parsed.artworkRing : base.artworkRing,
			ringStyle: SPECTRUM_STYLES.includes(parsed.ringStyle as SpectrumStyle)
				? (parsed.ringStyle as SpectrumStyle)
				: base.ringStyle,
			spectrumLeadMs: SPECTRUM_LEADS_MS.includes(parsed.spectrumLeadMs as (typeof SPECTRUM_LEADS_MS)[number])
				? (parsed.spectrumLeadMs as number)
				: base.spectrumLeadMs,
			lyricsOrder: normalizeOrder(parsed.lyricsOrder),
			lyricsDisabled: Array.isArray(parsed.lyricsDisabled)
				? parsed.lyricsDisabled.filter((id): id is string => typeof id === 'string' && valid.has(id))
				: [],
			wordHighlight:
				typeof parsed.wordHighlight === 'boolean' ? parsed.wordHighlight : base.wordHighlight,
			lyricsLargeText:
				typeof parsed.lyricsLargeText === 'boolean'
					? parsed.lyricsLargeText
					: base.lyricsLargeText,
			qualityBesideTitle:
				typeof parsed.qualityBesideTitle === 'boolean'
					? parsed.qualityBesideTitle
					: base.qualityBesideTitle,
			autoplay: typeof parsed.autoplay === 'boolean' ? parsed.autoplay : base.autoplay,
			crossfade: typeof parsed.crossfade === 'boolean' ? parsed.crossfade : base.crossfade,
			crossfadeSec: clampCrossfadeSec(parsed.crossfadeSec)
		};
	} catch {
		return base;
	}
}

export class SettingsState {
	pureBlack = $state(true);
	liquidGlass = $state(true);
	pageTone = $state<PageTone>('auto');
	artworkAccent = $state(true);
	seedColor = $state('#e53935');
	reducedMotion = $state(false);
	seekbarVisualizer = $state(false);
	spectrumStyle = $state<SpectrumStyle>('waves');
	spectrumBackdrop = $state(true);
	artworkRing = $state(true);
	ringStyle = $state<SpectrumStyle>('bars');
	spectrumLeadMs = $state(300);
	lyricsOrder = $state<string[]>([...DEFAULT_ORDER]);
	lyricsDisabled = $state<string[]>([]);
	wordHighlight = $state(true);
	lyricsLargeText = $state(false);
	qualityBesideTitle = $state(false);
	autoplay = $state(true);
	crossfade = $state(false);
	crossfadeSec = $state(6);

	constructor() {
		this.hydrate();
	}

	hydrate() {
		const s = loadFromStorage();
		this.pureBlack = s.pureBlack;
		this.liquidGlass = s.liquidGlass;
		this.pageTone = s.pageTone;
		this.artworkAccent = s.artworkAccent;
		this.seedColor = s.seedColor;
		this.reducedMotion = s.reducedMotion;
		this.seekbarVisualizer = s.seekbarVisualizer;
		this.spectrumStyle = s.spectrumStyle;
		this.spectrumBackdrop = s.spectrumBackdrop;
		this.artworkRing = s.artworkRing;
		this.ringStyle = s.ringStyle;
		this.spectrumLeadMs = s.spectrumLeadMs;
		this.lyricsOrder = s.lyricsOrder;
		this.lyricsDisabled = s.lyricsDisabled;
		this.wordHighlight = s.wordHighlight;
		this.lyricsLargeText = s.lyricsLargeText;
		this.qualityBesideTitle = s.qualityBesideTitle;
		this.autoplay = s.autoplay;
		this.crossfade = s.crossfade;
		this.crossfadeSec = s.crossfadeSec;
	}

	#save() {
		if (typeof localStorage === 'undefined') return;
		const payload: PersistedSettings = {
			pureBlack: this.pureBlack,
			liquidGlass: this.liquidGlass,
			pageTone: this.pageTone,
			artworkAccent: this.artworkAccent,
			seedColor: this.seedColor,
			reducedMotion: this.reducedMotion,
			seekbarVisualizer: this.seekbarVisualizer,
			spectrumStyle: this.spectrumStyle,
			spectrumBackdrop: this.spectrumBackdrop,
			artworkRing: this.artworkRing,
			ringStyle: this.ringStyle,
			spectrumLeadMs: this.spectrumLeadMs,
			lyricsOrder: [...this.lyricsOrder],
			lyricsDisabled: [...this.lyricsDisabled],
			wordHighlight: this.wordHighlight,
			lyricsLargeText: this.lyricsLargeText,
			qualityBesideTitle: this.qualityBesideTitle,
			autoplay: this.autoplay,
			crossfade: this.crossfade,
			crossfadeSec: this.crossfadeSec
		};
		try {
			localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
		} catch {
			// Storage full or unavailable.
		}
	}

	setPureBlack(value: boolean) {
		this.pureBlack = value;
		this.#save();
	}

	setLiquidGlass(value: boolean) {
		this.liquidGlass = value;
		this.#save();
	}

	setPageTone(value: PageTone) {
		this.pageTone = value;
		this.#save();
	}

	setArtworkAccent(value: boolean) {
		this.artworkAccent = value;
		this.#save();
	}

	setSeedColor(hex: string) {
		this.seedColor = hex;
		this.#save();
	}

	applyOnboardingAppearance({ pureBlack, liquidGlass, artworkAccent, seedColor }: OnboardingAppearance) {
		this.pureBlack = pureBlack;
		this.liquidGlass = liquidGlass;
		this.artworkAccent = artworkAccent;
		this.seedColor = seedColor;
		this.#save();
	}

	setReducedMotion(value: boolean) {
		this.reducedMotion = value;
		this.#save();
	}

	setSeekbarVisualizer(value: boolean) {
		this.seekbarVisualizer = value;
		this.#save();
	}

	setSpectrumStyle(value: SpectrumStyle) {
		this.spectrumStyle = value;
		this.#save();
	}

	setSpectrumBackdrop(value: boolean) {
		this.spectrumBackdrop = value;
		this.#save();
	}

	setArtworkRing(value: boolean) {
		this.artworkRing = value;
		this.#save();
	}

	setRingStyle(value: SpectrumStyle) {
		this.ringStyle = value;
		this.#save();
	}

	setSpectrumLeadMs(value: number) {
		this.spectrumLeadMs = value;
		this.#save();
	}

	setWordHighlight(value: boolean) {
		this.wordHighlight = value;
		this.#save();
	}

	setLyricsLargeText(value: boolean) {
		this.lyricsLargeText = value;
		this.#save();
	}

	setQualityBesideTitle(value: boolean) {
		this.qualityBesideTitle = value;
		this.#save();
	}

	setAutoplay(value: boolean) {
		this.autoplay = value;
		this.#save();
	}

	setCrossfade(enabled: boolean, sec = this.crossfadeSec) {
		this.crossfade = enabled;
		this.crossfadeSec = clampCrossfadeSec(sec);
		this.#save();
	}

	/** Fade length sent to the player; 0 turns crossfade off. */
	get crossfadeMs(): number {
		return this.crossfade ? this.crossfadeSec * 1000 : 0;
	}

	isLyricsSourceEnabled(id: string): boolean {
		return !this.lyricsDisabled.includes(id);
	}

	toggleLyricsSource(id: string) {
		if (this.lyricsDisabled.includes(id)) {
			this.lyricsDisabled = this.lyricsDisabled.filter((x) => x !== id);
		} else {
			this.lyricsDisabled = [...this.lyricsDisabled, id];
		}
		this.#save();
	}

	moveLyricsSource(id: string, delta: -1 | 1) {
		const idx = this.lyricsOrder.indexOf(id);
		const target = idx + delta;
		if (idx < 0 || target < 0 || target >= this.lyricsOrder.length) return;
		const next = [...this.lyricsOrder];
		const [item] = next.splice(idx, 1);
		next.splice(target, 0, item!);
		this.lyricsOrder = next;
		this.#save();
	}

	resetLyricsSources() {
		this.lyricsOrder = [...DEFAULT_ORDER];
		this.lyricsDisabled = [];
		this.#save();
	}

	get enabledLyricsCount(): number {
		return this.lyricsOrder.filter((id) => !this.lyricsDisabled.includes(id)).length;
	}

	get orderedLyricsMeta(): LyricsSourceMeta[] {
		const byId = new Map(LYRICS_SOURCES.map((s) => [s.id, s]));
		return this.lyricsOrder
			.map((id) => byId.get(id))
			.filter((m): m is LyricsSourceMeta => Boolean(m));
	}
}

export const settings = new SettingsState();
