<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/FullScreenPlayer.tsx (Scrubber) and useScrubber.ts. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { formatTime, player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

	/**
	 * The seek line: flat while paused, a travelling wave while playing. Drawn every frame from the
	 * last position the player reported plus the time since, so it moves smoothly between reports.
	 */
	let { compact = false }: { compact?: boolean } = $props();

	let bar: HTMLDivElement | undefined = $state();
	let barRect: DOMRectReadOnly | undefined = $state();
	let wave: SVGPathElement | undefined = $state();
	let elapsed: HTMLSpanElement | undefined = $state();
	let remaining: HTMLSpanElement | undefined = $state();
	let drag = $state<number | null>(null);

	const duration = $derived(Math.max(0, player.durationSec));
	const reducedMotion = new MediaQuery('(prefers-reduced-motion: reduce)');
	const wavy = $derived(player.playing && drag === null && !settings.reducedMotion && !reducedMotion.current);

	function timeNow(): number {
		if (drag !== null) return drag * duration;
		const since = player.playing && Number.isFinite(player.sampledAtMs) ? (performance.now() - player.sampledAtMs) / 1000 : 0;
		return Math.min(duration || Infinity, player.positionSec + since);
	}

	function wavePath(end: number, now: number): string {
		if (end <= 0) return '';
		const turn = 2 * Math.PI;
		const phase = (now % 1600) / 1600;
		const waveEnd = Math.max(0, end - 2);
		let path = 'M0 7';
		for (let x = 2; x < waveEnd; x += 2) {
			// Taper onto the centerline before the played and remaining tracks meet.
			const taper = Math.min(1, x / 7, (waveEnd - x) / 8);
			const amplitude = 3 * taper * taper * (3 - 2 * taper);
			const y = 7 + amplitude * Math.sin(turn * (x / 28 - phase));
			path += `L${x} ${y.toFixed(2)}`;
		}
		return `${path}L${waveEnd.toFixed(2)} 7H${end.toFixed(2)}`;
	}

	$effect(() => {
		const el = bar;
		if (!el) return;
		void player.discontinuity;
		void player.positionMs;
		const width = barRect?.width ?? 0;
		const path = wavy ? wave : undefined;
		const moving = player.playing || drag !== null;
		let frame = 0;
		const draw = (now = performance.now()) => {
			const time = timeNow();
			const progress = duration > 0 ? Math.min(1, Math.max(0, time / duration)) : 0;
			el.style.setProperty('--progress', String(progress));
			path?.setAttribute('d', wavePath(width * progress, now));
			if (elapsed) elapsed.textContent = formatTime(time);
			if (remaining) remaining.textContent = `-${formatTime(Math.max(0, duration - time))}`;
			if (moving) frame = requestAnimationFrame(draw);
		};
		draw();
		return () => cancelAnimationFrame(frame);
	});

	function fraction(e: PointerEvent): number {
		const r = bar!.getBoundingClientRect();
		return Math.min(1, Math.max(0, (e.clientX - r.left) / r.width));
	}
	function down(e: PointerEvent) {
		if (!duration) return;
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		drag = fraction(e);
	}
	function move(e: PointerEvent) {
		if (drag !== null) drag = fraction(e);
	}
	function up() {
		if (drag === null) return;
		player.seek(drag * duration);
		drag = null;
	}
	function key(e: KeyboardEvent) {
		const step = e.key === 'ArrowRight' ? 5 : e.key === 'ArrowLeft' ? -5 : 0;
		if (!step) return;
		e.preventDefault();
		player.seek(Math.min(duration, Math.max(0, timeNow() + step)));
	}
</script>

{#if player.live}
	<div class="{compact ? 'flex items-center justify-center' : 'mt-3.5 flex items-center justify-center py-2'}" data-morph-fade>
		<span class="inline-flex items-center gap-1.5 rounded-full bg-red/15 px-3 py-1 type-caption-emphasized text-red">
			<span class="size-2 animate-pulse rounded-full bg-red" aria-hidden="true"></span>
			LIVE
		</span>
	</div>
{:else}
<div class="group/scrub {compact ? 'flex items-center gap-2.5' : 'mt-3.5'}" data-dragging={drag !== null || undefined} data-no-swipe data-morph-fade>
	{#if compact}
		<span bind:this={elapsed} class="w-9 text-right text-[11px] tabular-nums text-tertiary"></span>
	{/if}
	<!-- A taller hit area than the line it carries. -->
	<div
		class="flex cursor-pointer touch-none items-center {compact ? 'h-4 flex-1' : 'h-6'}"
		role="slider"
		tabindex="0"
		aria-label="Seek"
		aria-valuemin={0}
		aria-valuemax={Math.round(duration)}
		aria-valuenow={Math.round(player.positionSec)}
		aria-valuetext="{formatTime(player.positionSec)} of {formatTime(duration)}"
		onpointerdown={down}
		onpointermove={move}
		onpointerup={up}
		onpointercancel={up}
		onkeydown={key}
	>
		<div bind:this={bar} bind:contentRect={barRect} class="ot-wave [--progress:0]" data-wavy={wavy || undefined} data-dragging={drag !== null || undefined} aria-hidden="true">
			<span class="ot-wave-rest"></span>
			<span class="ot-wave-flat"></span>
			<svg class="ot-wave-line" width="100%" height="14" fill="none" stroke="currentColor" stroke-linejoin="round">
				<path bind:this={wave} />
			</svg>
		</div>
	</div>
	{#if compact}
		<span bind:this={remaining} class="w-10 text-[11px] tabular-nums text-tertiary"></span>
	{:else}
		<div class="ot-quality-row">
			<span bind:this={elapsed}></span>
			<span class="ot-quality">{player.buffering ? 'Buffering…' : 'YouTube Music'}</span>
			<span bind:this={remaining}></span>
		</div>
	{/if}
</div>
{/if}
