<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/TrackList.tsx (Row). Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import Heart from '@lucide/svelte/icons/heart';
	import Radio from '@lucide/svelte/icons/radio';
	import X from '@lucide/svelte/icons/x';
	import type { Track } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { formatTime, player } from '$lib/state/player.svelte';
	import Artwork from './Artwork.svelte';
	import PauseIcon from './icons/PauseIcon.svelte';
	import PlayIcon from './icons/PlayIcon.svelte';
	import ExplicitBadge from './music/ExplicitBadge.svelte';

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

	const liked = $derived(library.isLiked(track.videoId));
	const current = $derived(player.track?.videoId === track.videoId);
	const playing = $derived(current && (player.playing || player.buffering));
	const play = () => (current ? player.toggle() : onplay());
	const link = 'ot-link text-inherit group-data-current/row:text-primary';
</script>

<!-- A hairline on top of every row, hidden around the playing row; a fill for the playing row. -->
<div
	class="group/row relative grid items-center bg-transparent transition-[background-color] duration-150 ease-out hover:bg-tracklist-hover hover:duration-0
		data-current:bg-[color-mix(in_srgb,var(--systemPrimary)_12%,transparent)]
		before:pointer-events-none before:absolute before:inset-x-0 before:top-0 before:border-t-[0.5px] before:border-t-divider
		data-current:before:border-t-transparent [&[data-current]+&]:before:border-t-transparent
		{showArtwork ? 'h-[56px] grid-cols-[minmax(0,1fr)_auto] rounded-[12px]' : 'h-[50px] grid-cols-[minmax(0,1fr)_auto] rounded-row'}"
	data-current={current || undefined}
	role="listitem"
>
	<div class="flex h-full min-w-0 items-center gap-3">
		<div class="relative grid w-10 shrink-0 place-items-center {showArtwork ? 'ms-[7px]' : ''}">
			{#if showArtwork}
				<Artwork src={track.thumbnail} width={40} radius="var(--radius-artwork-small)" />
				{#if current}
					<!-- The playing row's marker: a play glyph over the artwork. -->
					<span class="absolute inset-0 grid place-items-center rounded-artwork-sm bg-[rgb(0_0_0/0.45)] text-white" aria-hidden="true">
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
				class="absolute inset-0 rounded-artwork-sm"
				aria-label={playing ? `Pause ${track.title}` : `Play ${track.title}`}
				onclick={play}
			></button>
		</div>
		<button class="flex min-w-0 flex-1 flex-col text-left" onclick={play} tabindex="-1">
			<span class="flex min-w-0 items-center">
				<span class="truncate type-body text-primary">{track.title}</span>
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
		{#if removable && onremove}
			<button
				class="grid size-8 place-items-center rounded-full text-secondary hover:bg-quinary hover:text-primary"
				aria-label="Remove {track.title}"
				onclick={onremove}
			>
				<X size={16} />
			</button>
		{:else}
			<button
				class="grid size-8 place-items-center rounded-full text-tertiary opacity-0 transition-opacity hover:bg-quinary hover:text-primary group-hover/row:opacity-100 focus-visible:opacity-100"
				aria-label="Start radio from {track.title}"
				title="Start radio"
				onclick={() => void player.startSongRadio(track)}
			>
				<Radio size={15} />
			</button>
			<button
				class="ot-fav grid size-8 place-items-center rounded-full hover:bg-quinary {liked ? 'text-key' : 'text-tertiary'}"
				aria-label={liked ? `Unlike ${track.title}` : `Like ${track.title}`}
				aria-pressed={liked}
				data-liked={liked || undefined}
				onclick={() => void library.toggleLike(track)}
			>
				<Heart size={16} fill={liked ? 'currentColor' : 'none'} />
			</button>
		{/if}
	</div>
</div>
