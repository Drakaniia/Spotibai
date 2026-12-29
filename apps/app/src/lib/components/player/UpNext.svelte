<script lang="ts">
	import InfinityIcon from '@lucide/svelte/icons/infinity';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Sparkles from '@lucide/svelte/icons/sparkles';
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

	let { showSource = true }: { showSource?: boolean } = $props();

	let listEl = $state<HTMLOListElement | undefined>();
	const square = 'grid size-8 place-items-center rounded-[8px] text-secondary transition-colors duration-150 active:bg-quinary aria-pressed:text-key';
	const row = 'group/row relative z-1 grid h-[58px] shrink-0 grid-cols-[40px_minmax(0,1fr)_auto] items-center gap-x-3 overflow-hidden rounded-row ps-1 pe-1 transition-[background-color] duration-200 data-current:bg-quinary';
	const upcoming = $derived(
		player.index < 0
			? []
			: player.queueEntries.map((entry, i) => ({ entry, i })).filter(({ i }) => i >= player.index)
	);
	const sourceLabel = $derived(player.sourceTitle || (player.live ? 'Live radio' : player.track ? 'Queue' : ''));
	const rowMotion = () => ({ duration: motionAllowed() ? 240 : 0, easing: cubicOut });

	$effect(() => {
		void player.index;
		queueMicrotask(() => {
			listEl?.querySelector<HTMLElement>('[data-current]')?.scrollIntoView({ block: 'nearest' });
		});
	});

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
	<div class="min-w-0 flex-1">
		<h3 class="type-title-2-emphasized">Up Next</h3>
		{#if showSource && sourceLabel}
			{#if player.sourceHref}
				<a href={player.sourceHref} class="ot-link block truncate text-[12px] text-secondary hover:text-primary">
					Playing from {sourceLabel}
				</a>
			{:else}
				<p class="truncate text-[12px] text-secondary">Playing from {sourceLabel}</p>
			{/if}
		{/if}
	</div>
	<button
		class={square}
		aria-label={player.smartShuffle ? 'Smart shuffle on' : player.shuffle ? 'Shuffle on' : 'Shuffle off'}
		title={player.smartShuffle ? 'Smart shuffle' : player.shuffle ? 'Shuffle' : 'Shuffle off'}
		aria-pressed={player.shuffle}
		onclick={() => player.toggleShuffle()}
	>
		{#if player.smartShuffle}
			<Sparkles size={18} />
		{:else}
			<ShuffleIcon size={22} />
		{/if}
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
	{#if player.radioChips.length > 0}
		<div class="mb-2 flex gap-1.5 overflow-x-auto pb-1 [scrollbar-width:none]" role="group" aria-label="Radio filters">
			{#each player.radioChips as chip (chip.playlistId)}
				<button
					type="button"
					class="shrink-0 cursor-pointer rounded-full px-3 py-1 type-caption-1 font-semibold transition-colors {chip.selected
						? 'bg-primary text-[var(--pageBG)]'
						: 'bg-quinary text-secondary hover:bg-quaternary hover:text-primary'}"
					aria-pressed={chip.selected}
					onclick={() => player.selectRadioChip(chip.playlistId)}
				>
					{chip.title}
				</button>
			{/each}
		</div>
	{/if}
	<ol bind:this={listEl} data-scrollable class="relative -mx-1 flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-none {player.shuffle && upcoming.length > 2 ? 'pb-14' : 'pb-4'} [scrollbar-width:none]">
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
						<span class="flex min-w-0 items-center gap-1">
							<span class="truncate type-body transition-colors duration-200 {i === player.index ? 'text-key' : 'text-primary'}">{entry.track.title}</span>
							{#if entry.smart}
								<Sparkles size={12} class="shrink-0 text-key" aria-label="Smart shuffle recommendation" />
							{/if}
						</span>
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
	{#if player.shuffle && upcoming.length > 2}
		<button
			type="button"
			class="glass-popover absolute bottom-2 left-1/2 z-10 inline-flex -translate-x-1/2 cursor-pointer items-center gap-1.5 rounded-full border border-[var(--labelDivider)] px-3.5 py-1.5 type-caption-1 font-semibold text-primary shadow-md transition-transform hover:scale-105 active:scale-95"
			aria-label="Reshuffle upcoming songs"
			title="Reshuffle upcoming songs (keeps queued and Smart shuffle slots in place)"
			onclick={() => player.reshuffle()}
		>
			<Shuffle size={13} />
			<span>Reshuffle</span>
		</button>
	{/if}
</div>
