<script lang="ts">
	import { untrack } from 'svelte';
	import { api, artistLine, type LyricLine, type LyricsResult, type Track } from '$lib/ipc';
	import { activeLineIndex, LyricClock, wordProgress } from '$lib/features/lyrics/clock';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import Icon from '../Icon.svelte';

	let { track, visible }: { track: Track; visible: boolean } = $props();

	let result = $state<LyricsResult | null>(null);
	let loading = $state(false);
	let showSkeleton = $state(false);
	let error = $state<string | null>(null);
	let displayMs = $state(0);
	let userScrolled = $state(false);
	let scroller: HTMLElement | undefined = $state();
	const lineEls: (HTMLElement | null)[] = [];

	const clock = new LyricClock(0, true);
	let lastScrolledIdx = -1;
	let resumeTimer: ReturnType<typeof setTimeout> | undefined;
	let skeletonTimer: ReturnType<typeof setTimeout> | undefined;
	let fetchGen = 0;

	const reducedMotion = $derived(
		settings.reducedMotion ||
			(typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches)
	);

	// Stanza-grouped lyric skeleton widths (each entry is 1 line or [line1, wrappedLine2]%).
	const skeletonStanzas: (number | [number, number])[][] = [
		[72, [88, 52], 64, 80],
		[[84, 46], 68, 76],
		[58, [82, 44], 70]
	];

	const prefKey = $derived(
		`${settings.lyricsOrder.join(',')}|${settings.lyricsDisabled.join(',')}`
	);

	async function loadLyrics(t: Track, forceRefresh = false) {
		const gen = ++fetchGen;
		loading = true;
		showSkeleton = false;
		clearTimeout(skeletonTimer);
		// Delay skeleton slightly so fast cached hits do not flash.
		skeletonTimer = setTimeout(() => {
			if (gen === fetchGen && loading && !result) showSkeleton = true;
		}, 120);
		error = null;
		if (forceRefresh) result = null;
		try {
			const res = await api.getLyrics(
				{
					videoId: t.videoId,
					title: t.title,
					artist: artistLine(t.artists, ''),
					durationMs: Math.max(0, Math.round(player.durationSec * 1000)),
					album: t.album?.name ?? null,
					isrc: null
				},
				[...settings.lyricsOrder],
				[...settings.lyricsDisabled],
				forceRefresh
			);
			if (gen !== fetchGen) return;
			result = res;
			lastScrolledIdx = -1;
		} catch (e) {
			if (gen !== fetchGen) return;
			error = String(e);
		} finally {
			if (gen === fetchGen) {
				clearTimeout(skeletonTimer);
				loading = false;
				showSkeleton = false;
			}
		}
	}

	const videoId = $derived(track.videoId);

	// Fetch whenever the playing track or source preferences change while lyrics pane is shown.
	$effect(() => {
		if (!visible) return;
		// Key on videoId: snapshots replace the track object every tick, same song must not refetch.
		videoId;
		prefKey;
		// untrack: position/duration ticks must not refetch and blank the lyrics.
		untrack(() => {
			result = null;
			lineEls.length = 0;
			userScrolled = false;
			lastScrolledIdx = -1;
			clock.hold(player.positionMs, performance.now());
			displayMs = player.positionMs;
			void loadLyrics(track, false);
		});
		return () => clearTimeout(skeletonTimer);
	});

	// Drive smooth 60fps lyric timing while playing and visible.
	$effect(() => {
		if (!visible || !result?.synced) {
			displayMs = player.positionMs;
			return;
		}
		if (!player.playing) {
			clock.hold(player.positionMs, performance.now());
			displayMs = player.positionMs;
			return;
		}
		let raf = 0;
		const tick = () => {
			displayMs = clock.frame(
				performance.now(),
				player.positionMs,
				player.sampledAtMs,
				player.discontinuity
			);
			raf = requestAnimationFrame(tick);
		};
		raf = requestAnimationFrame(tick);
		return () => cancelAnimationFrame(raf);
	});

	const lines = $derived<LyricLine[]>(result?.lines ?? []);
	const activeIdx = $derived(result?.synced ? activeLineIndex(lines, displayMs) : -1);

	// Auto-scroll active line into the upper-middle sweet spot (matching OpenTune screenshot 2).
	$effect(() => {
		if (!visible || !result?.synced || activeIdx < 0 || userScrolled) return;
		if (activeIdx === lastScrolledIdx) return;
		lastScrolledIdx = activeIdx;
		const el = lineEls[activeIdx];
		if (!el || !scroller) return;
		const target = el.offsetTop - scroller.clientHeight * 0.34 + el.clientHeight * 0.5;
		scroller.scrollTo({
			top: Math.max(0, target),
			behavior: reducedMotion ? 'auto' : 'smooth'
		});
	});

	function markManualScroll() {
		userScrolled = true;
		clearTimeout(resumeTimer);
		resumeTimer = setTimeout(() => {
			userScrolled = false;
			lastScrolledIdx = -1;
		}, 4500);
	}

	function seekTo(line: LyricLine) {
		if (!result?.synced) return;
		userScrolled = false;
		lastScrolledIdx = -1;
		player.seek(line.timeMs / 1000);
	}

	function lineWordStyle(pct: number): string {
		const p = Math.round(pct * 100);
		if (p >= 100) return 'color: #ffffff;';
		if (p <= 0) return 'color: rgba(255, 255, 255, 0.42);';
		return `background-image: linear-gradient(90deg, #ffffff ${p}%, rgba(255, 255, 255, 0.42) ${Math.min(100, p + 8)}%); -webkit-background-clip: text; background-clip: text; color: transparent;`;
	}

	const textSizeCls = $derived(
		settings.lyricsLargeText
			? 'text-[28px] leading-[1.3] font-bold tracking-[-0.02em]'
			: 'text-[24px] leading-[1.32] font-bold tracking-[-0.015em]'
	);
	const skeletonBarCls = $derived(
		`${settings.lyricsLargeText ? 'h-7' : 'h-6'} rounded-md bg-white/12 [--shimmer-color:rgba(255,255,255,0.16)] ${reducedMotion ? '' : 'animate-shimmer'}`
	);
</script>

<div class="relative flex min-h-0 flex-1 flex-col">
	{#if loading && !result}
		{#if showSkeleton}
			<div class="lyrics-mask flex-1 overflow-hidden py-10" aria-busy="true" aria-label="Loading lyrics">
				<div class="flex flex-col gap-7">
					{#each skeletonStanzas as stanza, si (si)}
						<div class="flex flex-col gap-5">
							{#each stanza as line, li (li)}
								{@const delay = (si * 4 + li) * 75}
								{#if Array.isArray(line)}
									<div class="flex flex-col gap-2 px-0.5 py-1">
										<div class={skeletonBarCls} style="width: {line[0]}%; --shimmer-delay: {delay}ms"></div>
										<div class={skeletonBarCls} style="width: {line[1]}%; --shimmer-delay: {delay + 40}ms"></div>
									</div>
								{:else}
									<div class="px-0.5 py-1">
										<div class={skeletonBarCls} style="width: {line}%; --shimmer-delay: {delay}ms"></div>
									</div>
								{/if}
							{/each}
						</div>
					{/each}
				</div>
			</div>
		{:else}
			<div class="flex-1" aria-busy="true" aria-label="Loading lyrics"></div>
		{/if}
	{:else if error}
		<div class="flex flex-1 flex-col items-center justify-center px-4 text-center">
			<p class="type-title-2-emphasized">Couldn’t load lyrics</p>
			<p class="mt-1 type-body-tall text-secondary">{error}</p>
			<button
				class="mt-4 h-12 rounded-full bg-quinary px-6 type-body-emphasized text-primary active:bg-quaternary"
				onclick={() => void loadLyrics(track, true)}
			>
				Retry
			</button>
		</div>
	{:else if !result || lines.length === 0}
		<div class="flex flex-1 flex-col items-center justify-center px-4 text-center">
			<p class="type-title-2-emphasized">No lyrics found</p>
			<p class="mt-1 type-body-tall text-secondary">
				{settings.enabledLyricsCount === 0
					? 'All lyric sources are turned off in Settings.'
					: 'Try refreshing or adjusting your lyric sources in Settings.'}
			</p>
			<button
				class="mt-4 h-12 rounded-full bg-quinary px-6 type-body-emphasized text-primary active:bg-quaternary"
				onclick={() => void loadLyrics(track, true)}
			>
				Try again
			</button>
		</div>
	{:else}
		<div
			bind:this={scroller}
			data-scrollable
			class="lyrics-mask flex-1 overflow-y-auto overscroll-contain py-10 touch-pan-y [scrollbar-width:none] {reducedMotion ? '' : 'ot-hero-in'}"
			onwheel={markManualScroll}
			ontouchstart={markManualScroll}
			role="region"
			aria-label="Synced lyrics"
		>
			<div class="flex flex-col gap-5 pb-20">
				{#each lines as line, i (i)}
					{@const isActive = i === activeIdx}
					{@const isPast = result.synced && activeIdx >= 0 && i < activeIdx}
					{@const isGap = line.text.trim().length === 0}
					{@const alignEnd = line.alignment === 'end'}

					{#if isGap}
						<div
							bind:this={lineEls[i]}
							class="flex h-8 items-center gap-2 transition-opacity duration-300 {alignEnd
								? 'justify-end'
								: 'justify-start'} {isActive ? 'opacity-90' : 'opacity-0'}"
							aria-hidden="true"
						>
							<span class="size-2 rounded-full bg-white/85 {isActive ? 'animate-pulse' : ''}"></span>
							<span
								class="size-2 rounded-full bg-white/85 {isActive ? 'animate-pulse [animation-delay:200ms]' : ''}"
							></span>
							<span
								class="size-2 rounded-full bg-white/85 {isActive ? 'animate-pulse [animation-delay:400ms]' : ''}"
							></span>
						</div>
					{:else}
						<button
							bind:this={lineEls[i]}
							type="button"
							class="min-h-12 w-full rounded-sm px-0.5 py-1 transition-all duration-300 {alignEnd
								? 'text-right'
								: 'text-left'} {result.synced ? 'active:opacity-75' : 'cursor-default'} {textSizeCls} {!result.synced || isActive
								? 'text-white'
								: isPast
									? 'text-white/55'
									: 'text-white/45'}"
							aria-current={isActive ? 'true' : undefined}
							onclick={() => seekTo(line)}
						>
							{#if result.synced && settings.wordHighlight && line.words.length > 0 && isActive}
								<span>
									{#each line.words as word, wi (wi)}
										{@const pct = wordProgress(word, displayMs)}
										<span style={lineWordStyle(pct)}>{word.text}</span>{#if wi < line.words.length - 1}{' '}{/if}
									{/each}
								</span>
							{:else}
								<span>{line.text}</span>
							{/if}

							{#if line.background && line.background.text}
								<span
									class="mt-1 block text-[17px] leading-[1.3] font-semibold {isActive
										? 'text-white/75'
										: 'text-white/35'}"
								>
									{line.background.text}
								</span>
							{/if}
						</button>
					{/if}
				{/each}

				<div class="mt-6 flex items-center justify-between border-t border-white/15 pt-4 type-callout text-secondary">
					<span>Lyrics · {result.label}{result.wordSynced ? ' · Word-synced' : result.synced ? ' · Synced' : ''}</span>
					<button
						type="button"
						class="grid size-12 place-items-center rounded-full text-secondary active:bg-quinary"
						aria-label="Reload lyrics"
						onclick={() => void loadLyrics(track, true)}
					>
						<Icon name="refresh" size={18} />
					</button>
				</div>
			</div>
		</div>

		{#if userScrolled && result.synced}
			<button
				type="button"
				class="absolute right-1 bottom-2 flex h-12 items-center gap-1.5 rounded-full bg-black/70 px-4 type-body-emphasized text-white backdrop-blur-md active:scale-95"
				onclick={() => {
					userScrolled = false;
					lastScrolledIdx = -1;
				}}
			>
				Sync
			</button>
		{/if}
	{/if}
</div>

<style>
	.lyrics-mask {
		-webkit-mask-image: linear-gradient(
			to bottom,
			transparent 0%,
			#000 8%,
			#000 88%,
			transparent 100%
		);
		mask-image: linear-gradient(to bottom, transparent 0%, #000 8%, #000 88%, transparent 100%);
	}
</style>
