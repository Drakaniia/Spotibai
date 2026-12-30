<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { holdSpectrum, readSpectrum } from '$lib/audio/spectrum';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { SpectrumMotion, columnCount, spectrumShapes, strokeWidth } from '$lib/visual/spectrumShapes';

	/**
	 * A large, faint spectrum along the bottom of the full-screen player, drawn in the seek bar's
	 * style. It runs only while the sheet is open, music plays and motion is allowed.
	 */
	let rect: DOMRectReadOnly | undefined = $state();
	let back: SVGPathElement | undefined = $state();
	let middle: SVGPathElement | undefined = $state();
	let front: SVGPathElement | undefined = $state();

	const motion = new SpectrumMotion();
	const reducedMotion = new MediaQuery('(prefers-reduced-motion: reduce)');
	// On a phone the seek-bar spectrum already sits along the bottom; two read as a duplicate.
	const wide = new MediaQuery('(min-width: 768px)');
	const width = $derived(rect?.width ?? 0);
	const height = $derived(rect?.height ?? 0);
	const on = $derived(
		player.playing &&
			player.expanded &&
			settings.seekbarVisualizer &&
			settings.spectrumBackdrop &&
			wide.current &&
			!settings.reducedMotion &&
			!reducedMotion.current &&
			width > 0
	);
	// Geometry grows with the screen: ~14px bar pitch on a phone, ~20px on a wide window.
	const scale = $derived(Math.min(4, Math.max(2.4, width / 150)));

	$effect(() => {
		if (on) return holdSpectrum();
	});

	$effect(() => {
		if (!on) return;
		const style = settings.spectrumStyle;
		const box = { width, height, anchor: style === 'mirror' ? 'center' : 'bottom', scale, gain: 1, trackH: 0 } as const;
		const columns = columnCount(style, box);
		let frame = 0;
		let last = 0;
		const draw = (now: number) => {
			const dt = last > 0 ? Math.min(0.1, (now - last) / 1000) : 0;
			last = now;
			const since = Number.isFinite(player.sampledAtMs) ? (now - player.sampledAtMs) / 1000 : 0;
			motion.step(readSpectrum(player.positionSec + since, true, now, player.discontinuity), dt, columns);
			const [b, m, f] = spectrumShapes(style, box, motion);
			back?.setAttribute('d', b);
			middle?.setAttribute('d', m);
			front?.setAttribute('d', f);
			frame = requestAnimationFrame(draw);
		};
		frame = requestAnimationFrame(draw);
		return () => cancelAnimationFrame(frame);
	});
</script>

<div
	class="ot-spectrum-backdrop pointer-events-none absolute inset-x-0 bottom-0 h-[42%] transition-opacity duration-500 ease-out {on ? 'opacity-100' : 'opacity-0'}"
	bind:contentRect={rect}
	aria-hidden="true"
>
	<svg width="100%" height="100%" data-style={settings.spectrumStyle} style:--sw={strokeWidth(settings.spectrumStyle, scale)}>
		<path bind:this={back} class="ot-spectrum-back" />
		<path bind:this={middle} class="ot-spectrum-middle" />
		<path bind:this={front} class="ot-spectrum-front" />
	</svg>
</div>
