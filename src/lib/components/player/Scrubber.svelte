<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/FullScreenPlayer.tsx (Scrubber) and useScrubber.ts. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { formatTime, player } from '$lib/state/player.svelte';

	/**
	 * The seek line: flat while paused, a travelling wave while playing. Drawn every frame from the
	 * last position the player reported plus the time since, so it moves smoothly between reports.
	 */
	let bar: HTMLDivElement | undefined = $state();
	let elapsed: HTMLSpanElement | undefined = $state();
	let remaining: HTMLSpanElement | undefined = $state();
	let drag = $state<number | null>(null);

	const duration = $derived(Math.max(0, player.durationSec));

	function timeNow(): number {
		if (drag !== null) return drag * duration;
		const since = player.playing && Number.isFinite(player.sampledAtMs) ? (performance.now() - player.sampledAtMs) / 1000 : 0;
		return Math.min(duration || Infinity, player.positionSec + since);
	}

	$effect(() => {
		const el = bar;
		if (!el) return;
		void player.discontinuity;
		void player.positionMs;
		const moving = player.playing || drag !== null;
		let frame = 0;
		const draw = () => {
			const time = timeNow();
			el.style.setProperty('--progress', String(duration > 0 ? Math.min(1, Math.max(0, time / duration)) : 0));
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

<div class="group/scrub mt-3.5" data-dragging={drag !== null || undefined} data-no-swipe data-morph-fade>
	<!-- A taller hit area than the line it carries. -->
	<div
		class="flex h-6 cursor-pointer touch-none items-center"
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
		<div bind:this={bar} class="ot-wave [--progress:0]" data-wavy={(player.playing && drag === null) || undefined} data-dragging={drag !== null || undefined} aria-hidden="true">
			<span class="ot-wave-rest"></span>
			<span class="ot-wave-flat"></span>
			<span class="ot-wave-line"></span>
		</div>
	</div>
	<div class="ot-quality-row">
		<span bind:this={elapsed}></span>
		<span class="ot-quality">{player.buffering ? 'Buffering…' : 'YouTube Music'}</span>
		<span bind:this={remaining}></span>
	</div>
</div>
