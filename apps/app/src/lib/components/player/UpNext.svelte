<script lang="ts">
	import InfinityIcon from '@lucide/svelte/icons/infinity';
	import X from '@lucide/svelte/icons/x';
	import { flip } from 'svelte/animate';
	import { cubicOut } from 'svelte/easing';
	import type { TransitionConfig } from 'svelte/transition';
	import { artistLine, type QueueEntry } from '$lib/ipc';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { motionAllowed } from '$lib/visual/playerMorph';
	import { formatTime, player } from '$lib/state/player.svelte';
	import Artwork from '../Artwork.svelte';
	import MoreButton from '../music/MoreButton.svelte';
	import RepeatIcon from '../icons/RepeatIcon.svelte';
	import RepeatOneIcon from '../icons/RepeatOneIcon.svelte';
	import ShuffleIcon from '../icons/ShuffleIcon.svelte';

	const square = 'grid size-8 place-items-center rounded-[8px] text-secondary transition-colors duration-150 active:bg-quinary aria-pressed:text-key';
	const row = 'group/row relative z-1 grid h-[58px] shrink-0 grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-x-3 overflow-hidden rounded-row ps-1 pe-1 transition-[background-color] duration-200 data-current:bg-quinary';
	const upcoming = $derived(
		player.index < 0
			? []
			: player.queueEntries.map((entry, i) => ({ entry, i })).filter(({ i }) => i >= player.index)
	);
	const rowMotion = () => ({ duration: motionAllowed() ? 240 : 0, easing: cubicOut });

	function openRowMenu(entry: QueueEntry, i: number, e: MouseEvent) {
		const key = `queue:${entry.entryId}`;
		if (contextMenu.isOpen(key) && e.type !== 'contextmenu') return contextMenu.close();
		contextMenu.openTrack(entry.track, e, {
			removable: i !== player.index,
			onremove: () => player.removeFromQueue(i),
			nowPlaying: i === player.index,
			key
		});
	}

	function queueRow(node: Element, { direction }: { direction: 'in' | 'out' }): TransitionConfig {
		if (node instanceof HTMLElement) {
			if (direction === 'out') {
				// Take exiting rows out of flow immediately so animate:flip measures the real target positions of remaining rows.
				const top = node.offsetTop - (node.parentElement?.scrollTop ?? 0);
				node.style.position = 'absolute';
				node.style.top = `${top}px`;
				node.style.left = '0';
				node.style.right = '0';
				node.style.pointerEvents = 'none';
				node.style.zIndex = '0';
			} else {
				node.style.position = '';
				node.style.top = '';
				node.style.left = '';
				node.style.right = '';
				node.style.pointerEvents = '';
				node.style.zIndex = '';
			}
		}
		if (!motionAllowed()) return { duration: 0 };
		return {
			duration: direction === 'out' ? 230 : 250,
			easing: cubicOut,
			css: (t, u) => {
				const opacity = direction === 'out' ? Math.max(0, 1 - u * 1.45) : Math.min(1, t * 1.35);
				const shift = direction === 'out' ? -6 * u : 6 * u;
				return `opacity:${opacity};transform:translateY(${shift}px);`;
			}
		};
	}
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
<div class="relative flex min-h-0 flex-1 flex-col">
	{#if upcoming.length === 0}
		<div class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-1 pb-12 text-center type-callout text-secondary">
			<p class="type-callout-emphasized text-primary">Nothing in Up Next</p>
			<p>Songs you play next appear here.</p>
		</div>
	{/if}
	<ol data-scrollable class="relative -mx-1 flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain pb-16 [scrollbar-width:none]">
		{#each upcoming as { entry, i } (entry.entryId)}
			<li
				class={row}
				data-current={i === player.index || undefined}
				in:queueRow={{ direction: 'in' }}
				out:queueRow={{ direction: 'out' }}
				animate:flip={rowMotion()}
				oncontextmenu={(e) => {
					e.preventDefault();
					openRowMenu(entry, i, e);
				}}
			>
				<button class="contents" onclick={() => player.jump(i)} aria-label="Play {entry.track.title}">
					<Artwork src={entry.track.thumbnail} width={40} radius="var(--radius-artwork-small)" eager={i - player.index < 15} />
					<span class="flex min-w-0 flex-col text-start">
						<span class="truncate type-body transition-colors duration-200 {i === player.index ? 'text-key' : 'text-primary'}">{entry.track.title}</span>
						<span class="truncate type-callout text-secondary">{artistLine(entry.track.artists, 'Unknown artist')}</span>
					</span>
				</button>
				<div class="flex items-center justify-self-end">
					<MoreButton
						label="More options for {entry.track.title}"
						open={contextMenu.isOpen(`queue:${entry.entryId}`)}
						class="group-hover/row:opacity-100 group-has-focus-visible/row:opacity-100"
						onclick={(e) => openRowMenu(entry, i, e)}
					/>
					{#if i === player.index}
						<span class="type-callout tabular-nums text-secondary">{entry.track.durationSec ? formatTime(entry.track.durationSec) : ''}</span>
					{:else}
						<button class="grid size-9 place-items-center rounded-full text-tertiary active:bg-quaternary" aria-label="Remove {entry.track.title} from Up Next" onclick={() => player.removeFromQueue(i)}>
							<X size={17} />
						</button>
					{/if}
				</div>
			</li>
		{/each}
	</ol>
</div>
