<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/UpNext.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import InfinityIcon from '@lucide/svelte/icons/infinity';
	import X from '@lucide/svelte/icons/x';
	import { flip } from 'svelte/animate';
	import { cubicOut } from 'svelte/easing';
	import { slide } from 'svelte/transition';
	import { artistLine } from '$lib/ipc';
	import { motionAllowed } from '$lib/visual/playerMorph';
	import { formatTime, player } from '$lib/state/player.svelte';
	import Artwork from '../Artwork.svelte';
	import RepeatIcon from '../icons/RepeatIcon.svelte';
	import RepeatOneIcon from '../icons/RepeatOneIcon.svelte';
	import ShuffleIcon from '../icons/ShuffleIcon.svelte';

	const square = 'grid size-8 place-items-center rounded-[8px] text-secondary transition-colors duration-150 active:bg-quinary aria-pressed:text-key';
	const row = 'group/row relative grid h-[58px] grid-cols-[40px_minmax(0,1fr)_36px] items-center gap-x-3 rounded-row ps-1 pe-1 data-current:bg-quinary';
	const upcoming = $derived(player.queueEntries.map((entry, i) => ({ entry, i })).filter(({ i }) => i >= player.index));
	const rowMotion = () => ({ duration: motionAllowed() ? 220 : 0, easing: cubicOut });
</script>

<div class="flex items-center gap-1.5 pb-3">
	<h3 class="flex-1 type-title-2-emphasized">Up Next</h3>
	<button class={square} aria-label="Shuffle" aria-pressed={player.shuffle} onclick={() => player.toggleShuffle()}>
		<ShuffleIcon size={22} />
	</button>
	<button class={square} aria-label="Repeat" aria-pressed={player.repeat !== 'off'} onclick={() => player.cycleRepeat()}>
		{#if player.repeat === 'one'}<RepeatOneIcon size={22} />{:else}<RepeatIcon size={22} />{/if}
	</button>
	<button class={square} aria-label="Autoplay" title="Autoplay similar songs" aria-pressed={player.autoplay} onclick={() => player.toggleAutoplay()}>
		<InfinityIcon size={20} />
	</button>
</div>
<ol data-scrollable class="-mx-1 flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain pb-16 [scrollbar-width:none]">
	{#each upcoming as { entry, i } (entry.entryId)}
		<li class={row} data-current={i === player.index || undefined} transition:slide={rowMotion()} animate:flip={rowMotion()}>
			<button class="contents" onclick={() => player.jump(i)} aria-label="Play {entry.track.title}">
				<Artwork src={entry.track.thumbnail} width={40} radius="var(--radius-artwork-small)" eager={i - player.index < 15} />
				<span class="flex min-w-0 flex-col text-start">
					<span class="truncate type-body {i === player.index ? 'text-key' : 'text-primary'}">{entry.track.title}</span>
					<span class="truncate type-callout text-secondary">{artistLine(entry.track.artists, 'Unknown artist')}</span>
				</span>
			</button>
			{#if i === player.index}
				<span class="justify-self-end type-callout tabular-nums text-secondary">{entry.track.durationSec ? formatTime(entry.track.durationSec) : ''}</span>
			{:else}
				<button class="grid size-9 place-items-center justify-self-end rounded-full text-tertiary active:bg-quaternary" aria-label="Remove {entry.track.title} from Up Next" onclick={() => player.removeFromQueue(i)}>
					<X size={17} />
				</button>
			{/if}
		</li>
	{/each}
</ol>
