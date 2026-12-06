<script lang="ts">
	import { onMount } from 'svelte';
	import { Compass, Home, Library, MoreHorizontal, Pause, Play, Search, SkipBack, SkipForward, Star } from '@lucide/svelte';
	import { DEMO_TRACKS, type DemoTrack } from '#lib/data/site';

	interface Props {
		onColorsChange?: (colors: [string, string, string]) => void;
	}

	let { onColorsChange }: Props = $props();

	let trackIndex = $state(0);
	let pos = $state(DEMO_TRACKS[0].startAt);
	let playing = $state(true);
	let swapping = $state(false);
	let seen = $state(true);
	let cardEl: HTMLElement | undefined = $state();

	const current: DemoTrack = $derived(DEMO_TRACKS[trackIndex]);
	const progressPct = $derived(Math.min(100, (pos / current.duration) * 100));

	function formatClock(seconds: number): string {
		const m = Math.floor(seconds / 60);
		const s = Math.floor(seconds % 60);
		return `${m}:${String(s).padStart(2, '0')}`;
	}

	function selectTrack(nextIndex: number) {
		const wrapped = (nextIndex + DEMO_TRACKS.length) % DEMO_TRACKS.length;
		swapping = true;
		setTimeout(() => {
			trackIndex = wrapped;
			pos = DEMO_TRACKS[wrapped].startAt;
			onColorsChange?.(DEMO_TRACKS[wrapped].colors);
			swapping = false;
		}, 150);
	}

	function togglePlay() {
		playing = !playing;
	}

	onMount(() => {
		onColorsChange?.(DEMO_TRACKS[0].colors);

		const prefersReduced = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
		if (prefersReduced) {
			playing = false;
		}

		let observer: IntersectionObserver | undefined;
		if (cardEl && 'IntersectionObserver' in window) {
			observer = new IntersectionObserver(([entry]) => {
				seen = entry.isIntersecting;
			});
			observer.observe(cardEl);
		}

		const onVisibility = () => {
			seen = !document.hidden;
		};
		document.addEventListener('visibilitychange', onVisibility);

		let ticks = 0;
		const timer = setInterval(() => {
			if (!playing || !seen) return;
			pos = Math.min(current.duration, pos + 1);
			ticks += 1;
			if (ticks >= 5) {
				ticks = 0;
				selectTrack(trackIndex + 1);
			}
		}, 1000);

		return () => {
			clearInterval(timer);
			observer?.disconnect();
			document.removeEventListener('visibilitychange', onVisibility);
		};
	});
</script>

<div>
	<div
		bind:this={cardEl}
		class="np"
		class:paused={!playing}
		class:swap={swapping}
		role="group"
		aria-label="A preview of the Spotibai player"
	>
		<p class="np-from">Playing from <b>{current.source}</b></p>

		<div class="np-art">
			{#each DEMO_TRACKS as track, i (track.id)}
				<div
					class="np-art-slide"
					class:on={i === trackIndex}
					style="background: radial-gradient(circle at 25% 25%, {track.colors[1]}, {track.colors[0]} 52%, {track.colors[2]} 100%);"
					aria-hidden={i !== trackIndex}
				>
					<svg viewBox="0 0 400 400" class="h-full w-full" aria-hidden="true">
						{#if track.accentShape === 'rings'}
							<circle cx="200" cy="200" r="140" fill="none" stroke="rgba(255,255,255,0.22)" stroke-width="2" />
							<circle cx="200" cy="200" r="102" fill="none" stroke="rgba(255,255,255,0.34)" stroke-width="3" />
							<circle cx="200" cy="200" r="64" fill="rgba(255,255,255,0.14)" />
							<circle cx="200" cy="200" r="18" fill="rgba(255,255,255,0.85)" />
						{:else if track.accentShape === 'orb'}
							<circle cx="235" cy="165" r="118" fill="rgba(255,255,255,0.18)" />
							<circle cx="155" cy="245" r="88" fill="rgba(0,0,0,0.24)" />
							<path d="M40 310 Q200 220 360 280" fill="none" stroke="rgba(255,255,255,0.5)" stroke-width="4" />
						{:else if track.accentShape === 'waves'}
							<path d="M0 160 Q100 110 200 160 T400 160" fill="none" stroke="rgba(255,255,255,0.45)" stroke-width="3" />
							<path d="M0 210 Q100 160 200 210 T400 210" fill="none" stroke="rgba(255,255,255,0.3)" stroke-width="3" />
							<path d="M0 260 Q100 210 200 260 T400 260" fill="none" stroke="rgba(255,255,255,0.2)" stroke-width="3" />
						{:else}
							<polygon points="200,55 340,305 60,305" fill="rgba(255,255,255,0.16)" stroke="rgba(255,255,255,0.45)" stroke-width="2.5" />
							<polygon points="200,115 295,280 105,280" fill="rgba(0,0,0,0.2)" />
						{/if}
					</svg>
				</div>
			{/each}
		</div>

		<div class="np-meta">
			<div>
				<p class="np-title">{current.title}</p>
				<p class="np-artist">{current.artist}</p>
			</div>
			<span class="np-round" aria-hidden="true">
				<Star size={19} strokeWidth={2} />
			</span>
			<span class="np-round" aria-hidden="true">
				<MoreHorizontal size={19} strokeWidth={2} />
			</span>
		</div>

		<div class="np-seek" aria-hidden="true">
			<div class="np-track">
				<div class="np-fill" style="width: {progressPct}%"></div>
			</div>
			<div class="np-times">
				<span>{formatClock(pos)}</span>
				<span>{current.quality}</span>
				<span>-{formatClock(current.duration - pos)}</span>
			</div>
		</div>

		<div class="np-ctl">
			<button type="button" onclick={() => selectTrack(trackIndex - 1)} aria-label="Previous song">
				<SkipBack size={28} fill="currentColor" strokeWidth={1.6} />
			</button>
			<button
				type="button"
				class="np-play"
				onclick={togglePlay}
				aria-label={playing ? 'Pause the preview' : 'Play the preview'}
			>
				{#if playing}
					<Pause size={38} fill="currentColor" strokeWidth={1.6} />
				{:else}
					<Play size={38} fill="currentColor" strokeWidth={1.6} />
				{/if}
			</button>
			<button type="button" onclick={() => selectTrack(trackIndex + 1)} aria-label="Next song">
				<SkipForward size={28} fill="currentColor" strokeWidth={1.6} />
			</button>
		</div>

		<div class="np-dock" aria-hidden="true">
			<span><Home size={18} />Home</span>
			<span><Compass size={18} />Explore</span>
			<span><Library size={18} />Library</span>
			<span><Search size={18} />Search</span>
		</div>
	</div>
	<p class="np-note">The player draws its ambient palette from the artwork. Try the next track.</p>
</div>
