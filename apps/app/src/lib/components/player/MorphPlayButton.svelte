<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/MorphPlayButton.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts" module>
	/** How deep the waves are, as a part of the radius, and how many. */
	const DEPTH = 0.075;
	const WAVES = 9;

	/** A circle of radius 50 around (50, 50) whose edge rises and falls in [WAVES] waves, [depth] of the radius deep. */
	export function wavyCircle(depth: number): string {
		const steps = 180;
		let d = '';
		for (let i = 0; i <= steps; i++) {
			const a = (2 * Math.PI * i) / steps;
			const r = 50 * (1 - depth + depth * Math.cos(WAVES * a));
			d += `${i ? 'L' : 'M'}${(50 + r * Math.cos(a)).toFixed(2)} ${(50 + r * Math.sin(a)).toFixed(2)}`;
		}
		return `${d}Z`;
	}
</script>

<script lang="ts">
	import { motionAllowed } from '$lib/visual/playerMorph';
	import PauseIcon from '../icons/PauseIcon.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';

	/** The full player's play button: a circle that grows waves at its edge while playing, on a spring. */
	let { playing, buffering, disabled, onclick }: { playing: boolean; buffering: boolean; disabled: boolean; onclick: () => void } = $props();

	let path: SVGPathElement | undefined = $state();
	const s = { x: 0, v: 0 };

	$effect(() => {
		const target = playing ? 1 : 0;
		const draw = () => path?.setAttribute('d', wavyCircle(DEPTH * Math.max(-0.2, s.x)));
		if (!motionAllowed()) {
			s.x = target;
			s.v = 0;
			draw();
			return;
		}
		let frame = 0;
		let last = performance.now();
		const step = (now: number) => {
			const dt = Math.min(0.032, (now - last) / 1000);
			last = now;
			const k = 170,
				c = 2 * 0.5 * Math.sqrt(k);
			s.v += (-k * (s.x - target) - c * s.v) * dt;
			s.x += s.v * dt;
			if (Math.abs(s.x - target) < 0.001 && Math.abs(s.v) < 0.001) {
				s.x = target;
				s.v = 0;
				draw();
				return;
			}
			draw();
			frame = requestAnimationFrame(step);
		};
		frame = requestAnimationFrame(step);
		return () => cancelAnimationFrame(frame);
	});
</script>

<button
	class="ot-morph ot-press size-17 disabled:opacity-40"
	{disabled}
	aria-label={playing ? 'Pause' : 'Play'}
	data-playing={(playing && !buffering) || undefined}
	data-buffering={buffering || undefined}
	{onclick}
>
	<svg viewBox="0 0 100 100" aria-hidden="true">
		<path bind:this={path} d={wavyCircle(0)} fill="currentColor" />
	</svg>
	<span data-hidden={playing || undefined}><PlayIcon size={44} /></span>
	<span data-hidden={!playing || undefined}><PauseIcon size={44} /></span>
</button>
