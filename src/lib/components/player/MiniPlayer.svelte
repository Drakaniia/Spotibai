<script lang="ts">
	import { player } from '$lib/state/player.svelte';
	import Artwork from '../Artwork.svelte';
	import Icon from '../Icon.svelte';

	let startY = 0;
	const progress = $derived(player.track ? player.positionSec / Math.max(1, player.durationSec) : 0);
</script>

{#if player.track}
	<div
		class="relative mx-2 mb-2 flex h-16 items-center gap-3 overflow-hidden rounded-mini bg-surface-container-high pr-1 pl-2"
		style="background-image: {player.miniGlow}"
		role="button"
		tabindex="0"
		aria-label={`Open player: ${player.track.title}`}
		onclick={() => (player.expanded = true)}
		onkeydown={(e) => (e.key === 'Enter' || e.key === ' ') && (e.preventDefault(), (player.expanded = true))}
		onpointerdown={(e) => (startY = e.clientY)}
		onpointerup={(e) => startY - e.clientY > 30 && (player.expanded = true)}
	>
		<Artwork src={player.track.thumbnail} seed={player.track.videoId} class="size-12 rounded-sm" />
		<div class="min-w-0 flex-1">
			<div class="truncate text-title-sm">{player.track.title}</div>
			<div class="truncate text-body-sm text-on-surface-variant">{player.artistText}</div>
		</div>
		<button
			class="grid size-12 place-items-center rounded-full"
			class:opacity-60={player.buffering}
			aria-label={player.playing ? 'Pause' : 'Play'}
			onclick={(e) => (e.stopPropagation(), player.toggle())}
		>
			<Icon name={player.playing ? 'pause' : 'play'} size={28} />
		</button>
		<button
			class="grid size-12 place-items-center rounded-full"
			aria-label="Next"
			onclick={(e) => (e.stopPropagation(), player.skip(1))}
		>
			<Icon name="next" />
		</button>
		<div class="absolute right-3 bottom-0 left-3 h-0.5 rounded-full bg-on-surface/15">
			<div class="h-full rounded-full bg-on-surface" style="width: {progress * 100}%"></div>
		</div>
	</div>
{/if}
