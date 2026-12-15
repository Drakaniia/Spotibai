<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { holdSpectrum, readSpectrum } from '$lib/audio/spectrum';
	import { formatTime, player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { SpectrumMotion, columnCount, spectrumShapes, strokeWidth } from '$lib/visual/spectrumShapes';

	/**
	 * The seek line: flat while paused, a travelling wave while playing (or a sound-reactive
	 * spectrum in the chosen style, with its own playhead, when the seek bar visualizer is on).
	 */
	let { compact = false }: { compact?: boolean } = $props();

	let bar: HTMLDivElement | undefined = $state();
	let barRect: DOMRectReadOnly | undefined = $state();
	let wave: SVGPathElement | undefined = $state();
	let specLow: SVGPathElement | undefined = $state();
	let specMid: SVGPathElement | undefined = $state();
	let specHigh: SVGPathElement | undefined = $state();
	let elapsed: HTMLSpanElement | undefined = $state();
	let remaining: HTMLSpanElement | undefined = $state();
	let drag = $state<number | null>(null);

	// Visualizer motion state lives outside the draw effect: that effect re-runs on every
	// ~450 ms position report, and resetting here made the waves pulse at that rate, off-beat.
	const motion = new SpectrumMotion();
	let ampScale = 1;
	let lastNow = 0;

	const duration = $derived(Math.max(0, player.durationSec));
	const reducedMotion = new MediaQuery('(prefers-reduced-motion: reduce)');
	const motionOn = $derived(!settings.reducedMotion && !reducedMotion.current);
	const spectrum = $derived(player.playing && settings.seekbarVisualizer && motionOn);
	const wavy = $derived(player.playing && !settings.seekbarVisualizer && drag === null && motionOn);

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
		const width = barRect?.width ?? 0;
		const visible = width > 0;
		if (spectrum && visible) {
			return holdSpectrum();
		}
	});

	$effect(() => {
		const el = bar;
		if (!el) return;
		const disc = player.discontinuity;
		void player.positionMs;
		const width = barRect?.width ?? 0;
		const visible = width > 0;
		const sinePath = wavy ? wave : undefined;
		const useSpectrum = spectrum && visible;
		const style = settings.spectrumStyle;
		el.style.setProperty('--sw', String(strokeWidth(style, 1)));
		const moving = (player.playing || drag !== null) && visible;

		let frame = 0;

		const draw = (now = performance.now()) => {
			const time = timeNow();
			const progress = duration > 0 ? Math.min(1, Math.max(0, time / duration)) : 0;
			el.style.setProperty('--progress', String(progress));

			if (useSpectrum) {
				const dt = lastNow > 0 ? Math.min(0.1, Math.max(0, (now - lastNow) / 1000)) : 0;
				lastNow = now;

				const lvl = readSpectrum(time, player.playing, now, disc);
				motion.step(lvl, dt, columnCount(style, { width, scale: 1 }));
				if (dt > 0) {
					const targetScale = drag !== null ? 1.2 / 13 : 1;
					ampScale += (targetScale - ampScale) * (1 - Math.exp(-dt / 0.06));
				}
				const [back, middle, front] = spectrumShapes(
					style,
					{ width, height: 14, anchor: 'center', scale: 1, gain: ampScale * (compact && style === 'waves' ? 0.5 : 1), trackH: drag !== null ? 8 : 4 },
					motion
				);
				specLow?.setAttribute('d', back);
				specMid?.setAttribute('d', middle);
				specHigh?.setAttribute('d', front);
			} else {
				sinePath?.setAttribute('d', wavePath(width * progress, now));
			}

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
		<div
			bind:this={bar}
			bind:contentRect={barRect}
			class="ot-wave [--progress:0]"
			data-wavy={wavy || undefined}
			data-spectrum={spectrum || undefined}
			data-dragging={drag !== null || undefined}
			aria-hidden="true"
		>
			<span class="ot-wave-rest"></span>
			<span class="ot-wave-flat"></span>
			<svg class="ot-wave-line" width="100%" height="14" fill="none" stroke="currentColor" stroke-linejoin="round">
				<path bind:this={wave} />
			</svg>
			<svg class="ot-wave-spectrum" width="100%" height="14" data-style={settings.spectrumStyle}>
				<path bind:this={specLow} class="ot-wave-layer-1" />
				<path bind:this={specMid} class="ot-wave-layer-2" />
				<path bind:this={specHigh} class="ot-wave-layer-3" />
			</svg>
			<span class="ot-wave-head"></span>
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
