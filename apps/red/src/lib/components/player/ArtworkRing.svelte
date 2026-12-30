<script lang="ts">
	import { MediaQuery } from 'svelte/reactivity';
	import { holdSpectrum, readSpectrum } from '$lib/audio/spectrum';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { SpectrumMotion, ringColumns, ringShapes, strokeWidth } from '$lib/visual/spectrumShapes';

	/**
	 * A radial spectrum over the full-screen artwork: columns rise outward from a circle and stay
	 * inside the cover, so nothing around it moves. It runs only while the sheet is open, music
	 * plays and motion is allowed.
	 */
	let rect: DOMRectReadOnly | undefined = $state();
	let back: SVGPathElement | undefined = $state();
	let middle: SVGPathElement | undefined = $state();
	let front: SVGPathElement | undefined = $state();

	const motion = new SpectrumMotion();
	const reducedMotion = new MediaQuery('(prefers-reduced-motion: reduce)');
	const size = $derived(rect?.width ?? 0);
	const scale = $derived(Math.min(2.2, Math.max(1.2, size / 250)));
	const on = $derived(
		player.playing &&
			player.expanded &&
			settings.seekbarVisualizer &&
			settings.artworkRing &&
			!settings.reducedMotion &&
			!reducedMotion.current &&
			size > 0
	);

	$effect(() => {
		if (on) return holdSpectrum();
	});

	$effect(() => {
		if (!on) return;
		const style = settings.ringStyle;
		const box = { size, radius: size * 0.34, room: size * 0.14, scale };
		const columns = ringColumns(style, box);
		let frame = 0;
		let last = 0;
		const draw = (now: number) => {
			const dt = last > 0 ? Math.min(0.1, (now - last) / 1000) : 0;
			last = now;
			const since = Number.isFinite(player.sampledAtMs) ? (now - player.sampledAtMs) / 1000 : 0;
			motion.step(readSpectrum(player.positionSec + since, true, now, player.discontinuity), dt, columns);
			const [b, m, f] = ringShapes(style, box, motion);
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
	class="ot-spectrum-ring pointer-events-none absolute inset-0 z-1 transition-opacity duration-500 ease-out {on ? 'opacity-100' : 'opacity-0'}"
	bind:contentRect={rect}
	aria-hidden="true"
>
	<svg width="100%" height="100%" data-style={settings.ringStyle} style:--sw={strokeWidth(settings.ringStyle, scale)}>
		<path bind:this={back} class="ot-spectrum-back" />
		<path bind:this={middle} class="ot-spectrum-middle" />
		<path bind:this={front} class="ot-spectrum-front" />
	</svg>
</div>
