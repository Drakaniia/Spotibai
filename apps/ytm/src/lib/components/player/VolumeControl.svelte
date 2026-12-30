<script lang="ts">
	import { player } from '$lib/state/player.svelte';
	import VolumeIcon from '../icons/VolumeIcon.svelte';

	let track: HTMLDivElement | undefined = $state();
	let dragging = $state(false);

	const level = $derived(player.effectiveVolume);
	const pct = $derived(Math.round(level * 100));

	function fraction(e: PointerEvent): number {
		const rect = track!.getBoundingClientRect();
		if (rect.width <= 0) return level;
		return Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
	}

	function onPointerDown(e: PointerEvent) {
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		dragging = true;
		player.setVolume(fraction(e), { muted: false, persist: false });
	}

	function onPointerMove(e: PointerEvent) {
		if (!dragging) return;
		player.setVolume(fraction(e), { muted: false, persist: false });
	}

	function onPointerUp(e: PointerEvent) {
		if (!dragging) return;
		dragging = false;
		player.setVolume(fraction(e), { muted: false, persist: true });
	}

	function onKeyDown(e: KeyboardEvent) {
		let next: number | null = null;
		if (e.key === 'ArrowRight' || e.key === 'ArrowUp') next = level + 0.05;
		else if (e.key === 'ArrowLeft' || e.key === 'ArrowDown') next = level - 0.05;
		else if (e.key === 'Home') next = 0;
		else if (e.key === 'End') next = 1;
		if (next === null) return;
		e.preventDefault();
		player.setVolume(Math.min(1, Math.max(0, next)), { muted: false, persist: true });
	}

	function onWheel(e: WheelEvent) {
		if (e.deltaY === 0 && e.deltaX === 0) return;
		e.preventDefault();
		const dir = (e.deltaY !== 0 ? -e.deltaY : e.deltaX) > 0 ? 1 : -1;
		player.setVolume(Math.min(1, Math.max(0, level + dir * 0.05)), {
			muted: false,
			persist: true
		});
	}
</script>

<div class="flex items-center gap-1" onwheel={onWheel}>
	<button
		class="grid size-8 place-items-center rounded-full text-secondary transition-colors hover:bg-quinary hover:text-primary active:scale-95"
		aria-label={player.muted ? 'Unmute' : 'Mute'}
		aria-pressed={player.muted}
		title={player.muted ? 'Unmute (M)' : 'Mute (M)'}
		onclick={() => player.toggleMute()}
	>
		<VolumeIcon {level} size={18} />
	</button>
	<div
		bind:this={track}
		class="group/vol relative flex h-5 w-20 cursor-pointer touch-none items-center rounded-full focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-key"
		role="slider"
		tabindex="0"
		aria-label="Volume"
		aria-valuemin={0}
		aria-valuemax={100}
		aria-valuenow={pct}
		aria-valuetext={player.muted ? 'Muted' : `${pct}%`}
		onpointerdown={onPointerDown}
		onpointermove={onPointerMove}
		onpointerup={onPointerUp}
		onpointercancel={onPointerUp}
		onkeydown={onKeyDown}
	>
		<div class="relative h-1 w-full rounded-full bg-quinary" aria-hidden="true">
			<div
				class="h-full rounded-full transition-colors {dragging
					? 'bg-key'
					: 'bg-primary group-hover/vol:bg-key'}"
				style:width="{pct}%"
			></div>
			<div
				class="pointer-events-none absolute top-1/2 size-2.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-primary shadow-sm transition-opacity {dragging
					? 'opacity-100'
					: 'opacity-0 group-hover/vol:opacity-100 group-focus-visible/vol:opacity-100'}"
				style:left="{pct}%"
			></div>
		</div>
	</div>
</div>
