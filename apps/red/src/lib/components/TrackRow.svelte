<script lang="ts" module>
	let selectedRowKey = $state<string | null>(null);
</script>

<script lang="ts">
	import { getContext } from 'svelte';
	import AlertCircle from '@lucide/svelte/icons/alert-circle';
	import Check from '@lucide/svelte/icons/check';
	import CheckCircle2 from '@lucide/svelte/icons/check-circle-2';
	import Heart from '@lucide/svelte/icons/heart';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import type { Track } from '$lib/ipc';
	import { isMobileBrowser } from '$lib/platform/platform';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { downloads } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { formatTime, player } from '$lib/state/player.svelte';
	import { selection, trackKey } from '$lib/state/selection.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import Artwork from './Artwork.svelte';
	import PauseIcon from './icons/PauseIcon.svelte';
	import PlayIcon from './icons/PlayIcon.svelte';
	import ExplicitBadge from './music/ExplicitBadge.svelte';
	import MoreButton from './music/MoreButton.svelte';

	let {
		track,
		index = null,
		showArtwork = true,
		removable = false,
		onplay,
		onremove
	}: {
		track: Track;
		index?: number | null;
		/** Playlist rows carry artwork; album rows a track number. */
		showArtwork?: boolean;
		removable?: boolean;
		onplay: () => void;
		onremove?: () => void;
	} = $props();

	const name = $derived(track.title || 'Untitled');
	const liked = $derived(library.isLiked(track.videoId));
	const dl = $derived(track.videoId ? downloads.entry(track.videoId) : undefined);
	const dlPercent = $derived(
		dl?.totalBytes && dl.totalBytes > 0 ? Math.min(100, Math.round((dl.bytesDownloaded / dl.totalBytes) * 100)) : null
	);
	const current = $derived(player.track?.videoId === track.videoId);
	const playing = $derived(current && (player.playing || player.buffering));
	const menuKey = $derived(`track:${track.setVideoId ?? track.videoId}`);
	const menuOpen = $derived(contextMenu.isOpen(menuKey));
	const getListTracks = getContext<(() => Track[]) | undefined>('spotibai:tracklist');
	const itemKey = $derived(trackKey(track));
	const multiSelected = $derived(selection.has(itemKey));
	const doubleClickMode = $derived(settings.doubleClickToPlay && !isMobileBrowser());
	const selected = $derived((doubleClickMode && selectedRowKey === menuKey) || multiSelected);
	const showLeadingNumber = $derived(showArtwork && settings.showTrackNumbers && index !== null);
	$effect(() => {
		if (removable && onremove) return selection.registerRemover(itemKey, onremove);
	});
	const play = () => (current ? player.toggle() : onplay());
	const toggleSelect = (e?: MouseEvent) => {
		const list = getListTracks?.();
		if (list) selection.registerList(list);
		if (e?.shiftKey) {
			selection.rangeTo(track, list, onremove);
		} else {
			selection.toggle(track, onremove);
		}
	};
	const rowClick = (e: MouseEvent) => {
		if (e.ctrlKey || e.metaKey || e.shiftKey || selection.active) {
			e.preventDefault();
			toggleSelect(e);
			return;
		}
		if (doubleClickMode) {
			selectedRowKey = menuKey;
			return;
		}
		play();
	};
	const openMenu = (e: MouseEvent) => {
		if (menuOpen && e.type !== 'contextmenu') {
			contextMenu.close();
			return;
		}
		contextMenu.openTrack(track, e, { removable, onremove, key: menuKey });
	};
	const link = 'ot-link text-inherit group-data-current/row:text-primary';
</script>

<!-- A hairline on top of every row, hidden around the playing row; a fill for the playing row. -->
<div
	class="group/row relative grid items-center bg-transparent transition-[background-color] duration-150 ease-out hover:bg-tracklist-hover hover:duration-0
		data-selected:bg-[var(--navSidebarSelectedState)]
		data-current:bg-[color-mix(in_srgb,var(--systemPrimary)_12%,transparent)]
		before:pointer-events-none before:absolute before:inset-x-0 before:top-0 before:border-t-[0.5px] before:border-t-divider
		data-current:before:border-t-transparent [&[data-current]+&]:before:border-t-transparent
		{showArtwork ? 'min-h-[56px] grid-cols-[minmax(0,1fr)_auto] rounded-[8px]' : 'min-h-[50px] grid-cols-[minmax(0,1fr)_auto] rounded-row'}"
	data-current={current || undefined}
	data-selected={selected || undefined}
	role="listitem"
	oncontextmenu={(e) => {
		e.preventDefault();
		openMenu(e);
	}}
>
	<div class="flex h-full min-w-0 items-center gap-3">
		<button
			type="button"
			aria-label={multiSelected ? `Deselect ${name}` : `Select ${name}`}
			aria-pressed={multiSelected}
			class="hidden size-5 flex-none place-items-center rounded-[5px] border transition-opacity md:grid {multiSelected
				? 'border-key bg-key text-[var(--pageBG)] opacity-100'
				: selection.active
					? 'border-[var(--vibrantDivider)] opacity-100 hover:border-primary'
					: 'border-[var(--vibrantDivider)] opacity-0 group-hover/row:opacity-100 hover:border-primary'} ms-1"
			onclick={(e) => {
				e.stopPropagation();
				toggleSelect(e);
			}}
		>
			{#if multiSelected}<Check size={12} strokeWidth={3} />{/if}
		</button>
		{#if showLeadingNumber}
			<span class="w-6 shrink-0 ps-2 text-right type-callout text-tertiary tabular-nums">{index}</span>
		{/if}
		<div class="relative grid w-10 shrink-0 place-items-center {showArtwork && !showLeadingNumber ? 'ms-[7px]' : ''}">
			{#if showArtwork}
				<Artwork src={track.thumbnail} width={40} radius="var(--radius-artwork-small)" />
				{#if current}
					<!-- The playing row's marker: a play glyph over the artwork. -->
					<span class="absolute inset-0 grid place-items-center rounded-artwork-sm bg-scrim text-white" aria-hidden="true">
						{#if playing}<PauseIcon size={18} />{:else}<PlayIcon size={18} />{/if}
					</span>
				{/if}
			{:else}
				<span class="type-body text-secondary tabular-nums">
					{#if current}
						<span class="grid place-items-center text-primary" aria-label="Now playing"><PlayIcon size={14} /></span>
					{:else}
						{index ?? track.index ?? ''}
					{/if}
				</span>
			{/if}
			<button
				class="absolute inset-0 cursor-pointer rounded-artwork-sm"
				aria-label={playing ? `Pause ${name}` : `Play ${name}`}
				onclick={play}
			></button>
		</div>
		<button
			class="flex min-w-0 flex-1 cursor-pointer flex-col text-left"
			onclick={rowClick}
			ondblclick={doubleClickMode ? play : undefined}
			onkeydown={(e) => {
				if (doubleClickMode && e.key === 'Enter') {
					e.preventDefault();
					play();
				}
			}}
			tabindex="-1"
		>
			<span class="flex min-w-0 items-center">
				<span class="truncate type-body text-primary">{name}</span>
				{#if track.explicit}<ExplicitBadge />{/if}
			</span>
			{#if track.artists.length > 0 || track.plays}
				<span class="truncate type-callout text-secondary">
					{#each track.artists as artist, i (`${artist.name}-${i}`)}
						{#if i > 0}, {/if}
						{#if artist.id}
							<a href="/artist/{encodeURIComponent(artist.id)}" class={link} onclick={(e) => e.stopPropagation()}>{artist.name}</a>
						{:else}
							{artist.name}
						{/if}
					{/each}
					{#if track.plays}{track.artists.length ? ' · ' : ''}{track.plays}{/if}
				</span>
			{/if}
		</button>
	</div>
	<div class="relative flex h-full items-center gap-1 pe-1.5 type-body text-secondary tabular-nums">
		{#if track.durationSec !== null}
			<span class="pe-1">{formatTime(track.durationSec)}</span>
		{/if}
		{#if track.videoId}
			{#if dl?.state === 'done'}
				<button
					class="grid size-8 place-items-center rounded-full bg-key-bg/12 text-key hover:bg-key-bg/20"
					aria-label="Downloaded {track.title}. Click to remove download"
					title="Downloaded · Click to remove"
					onclick={() => void downloads.removeTrack(track.videoId)}
				>
					<CheckCircle2 size={15} strokeWidth={2.4} />
				</button>
			{:else if dl?.state === 'queued' || dl?.state === 'downloading'}
				<button
					class="inline-flex h-8 min-w-8 items-center justify-center gap-1 rounded-full bg-quinary px-2 text-key hover:bg-quaternary"
					aria-label="Cancel download {track.title}"
					title={dlPercent !== null ? `Downloading ${dlPercent}% · Click to cancel` : 'Downloading · Click to cancel'}
					onclick={() => void downloads.removeTrack(track.videoId)}
				>
					<LoaderCircle size={14} class="animate-spin shrink-0" />
					{#if dlPercent !== null}
						<span class="type-caption-1 font-semibold tabular-nums">{dlPercent}%</span>
					{/if}
				</button>
			{:else if dl?.state === 'failed'}
				<button
					class="grid size-8 place-items-center rounded-full text-red hover:bg-quinary"
					aria-label="Retry download {track.title}"
					title={dl.error ? `Failed: ${dl.error} · Click to retry` : 'Download failed · Click to retry'}
					onclick={() => void downloads.retryTrack(track.videoId)}
				>
					<AlertCircle size={15} />
				</button>
			{/if}
		{/if}
		<button
			class="ot-fav grid size-8 place-items-center rounded-full hover:bg-quinary {liked ? 'text-key' : 'text-tertiary'}"
			aria-label={liked ? `Unlike ${track.title}` : `Like ${track.title}`}
			aria-pressed={liked}
			data-liked={liked || undefined}
			onclick={() => void library.toggleLike(track)}
		>
			<Heart size={16} fill={liked ? 'currentColor' : 'none'} />
		</button>
		<MoreButton
			label="More options for {track.title}"
			open={menuOpen}
			class="group-hover/row:opacity-100 group-has-focus-visible/row:opacity-100"
			onclick={openMenu}
		/>
	</div>
</div>
