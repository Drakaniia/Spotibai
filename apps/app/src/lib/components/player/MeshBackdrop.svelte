<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/MeshBackdrop.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { meshPalette } from '$lib/visual/meshPalette';
	import { FADE_MS, FALLBACK, FRAME_MS, canvasRenderer, mix, webglRenderer } from '$lib/visual/meshRenderer';

	/**
	 * The full-screen player's background: the artwork's colours as a slowly drifting mesh gradient.
	 * It moves only while the music plays and motion is allowed, cross-fades to each new track's
	 * colours, and draws nothing while hidden.
	 */
	let { artworkUrl, playing }: { artworkUrl: string | null; playing: boolean } = $props();

	let canvas: HTMLCanvasElement | undefined = $state();
	// A lost WebGL context remounts the canvas, which starts over with a fresh one.
	let generation = $state(0);
	let fallback = $state(false);
	let still = $state(typeof matchMedia === 'function' && matchMedia('(prefers-reduced-motion: reduce)').matches);
	const animate = $derived(playing && !still);
	// Kept outside reactivity: the frame loop reads and writes these.
	const s = { from: FALLBACK, to: FALLBACK, fadeStart: -Infinity, seconds: 0, wake: () => {} };

	$effect(() => {
		const query = matchMedia('(prefers-reduced-motion: reduce)');
		const onChange = () => (still = query.matches);
		query.addEventListener('change', onChange);
		return () => query.removeEventListener('change', onChange);
	});

	$effect(() => {
		const url = artworkUrl;
		if (!url) return;
		let live = true;
		meshPalette(url)
			.then((cells) => {
				if (!live) return;
				const now = performance.now();
				// The first colours show at once; later tracks cross-fade from whatever is on screen.
				s.from = s.fadeStart === -Infinity ? cells : mix(s.from, s.to, Math.min(1, (now - s.fadeStart) / FADE_MS));
				s.to = cells;
				s.fadeStart = now;
				s.wake();
			})
			.catch(() => {
				// An unreadable image keeps the colours already showing.
			});
		return () => {
			live = false;
		};
	});

	$effect(() => {
		const el = canvas;
		void generation;
		const moving = animate;
		if (!el) return;
		const renderer = fallback ? canvasRenderer(el) : webglRenderer(el);
		if (!renderer) {
			// No WebGL, or a shader it won't compile: a fresh canvas for the 2D version.
			if (!fallback) fallback = true;
			return;
		}
		let frame = 0;
		let last = performance.now();
		let drawn = -Infinity;
		const tick = (now: number) => {
			frame = 0;
			if (moving) s.seconds += Math.min(now - last, 100) / 1000;
			last = now;
			const fade = Math.min(1, (now - s.fadeStart) / FADE_MS);
			if (now - drawn >= FRAME_MS - 1) {
				drawn = now;
				// Ease out, so the old colours let go quickly and the new ones settle.
				renderer.draw(fade < 1 ? mix(s.from, s.to, 1 - (1 - fade) ** 3) : s.to, s.seconds);
			}
			if (moving || fade < 1) frame = requestAnimationFrame(tick);
		};
		s.wake = () => {
			if (!frame) {
				last = performance.now();
				frame = requestAnimationFrame(tick);
			}
		};
		// A paused mesh still has to follow the window's size.
		const resized = new ResizeObserver(() => s.wake());
		resized.observe(el);
		const lost = (e: Event) => {
			e.preventDefault();
			generation++;
		};
		el.addEventListener('webglcontextlost', lost);
		s.wake();
		return () => {
			cancelAnimationFrame(frame);
			resized.disconnect();
			el.removeEventListener('webglcontextlost', lost);
			renderer.dispose();
			s.wake = () => {};
		};
	});
</script>

<!-- The 2D fallback's banding is broken up by a still film of grain; the WebGL mesh dithers itself. -->
<div
	class="absolute inset-0 -z-1 overflow-hidden bg-[#343438] data-fallback:after:absolute data-fallback:after:inset-0 data-fallback:after:bg-grain data-fallback:after:opacity-6"
	aria-hidden="true"
	data-fallback={fallback || undefined}
>
	{#key `${generation}-${fallback}`}
		<canvas bind:this={canvas} class="absolute inset-0 size-full"></canvas>
	{/key}
</div>
