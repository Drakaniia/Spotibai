<script lang="ts">
	import { artistLine, type Track } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { formatTime } from '$lib/state/player.svelte';
	import Artwork from './Artwork.svelte';
	import Icon from './Icon.svelte';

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
		showArtwork?: boolean;
		removable?: boolean;
		onplay: () => void;
		onremove?: () => void;
	} = $props();

	const liked = $derived(library.isLiked(track.videoId));
	const subtitle = $derived(
		[artistLine(track.artists), track.plays].filter(Boolean).join(' • ')
	);
</script>

<div class="flex items-center gap-3 px-4 py-1.5">
	<button
		class="flex min-h-12 min-w-0 flex-1 items-center gap-3.5 py-1 text-left active:opacity-80"
		onclick={onplay}
	>
		{#if index !== null && !showArtwork}
			<span class="w-7 shrink-0 text-center text-body-md text-on-surface-variant tabular-nums">
				{index}
			</span>
		{:else if showArtwork}
			<Artwork src={track.thumbnail} seed={track.videoId} class="size-13 rounded-sm" />
		{/if}
		<div class="min-w-0 flex-1">
			<div class="flex items-center gap-1.5">
				<span class="truncate text-body-lg">{track.title}</span>
				{#if track.explicit}
					<span class="shrink-0 rounded-xs bg-on-surface/15 px-1 text-[10px] font-semibold text-on-surface-variant">
						E
					</span>
				{/if}
			</div>
			{#if subtitle}
				<div class="truncate text-body-md text-on-surface-variant">{subtitle}</div>
			{/if}
		</div>
		{#if track.durationSec !== null}
			<span class="shrink-0 text-body-sm text-on-surface-variant tabular-nums">
				{formatTime(track.durationSec)}
			</span>
		{/if}
	</button>

	{#if removable && onremove}
		<button
			class="grid size-12 shrink-0 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10"
			aria-label="Remove {track.title}"
			onclick={onremove}
		>
			<Icon name="close" size={20} />
		</button>
	{:else}
		<button
			class="grid size-12 shrink-0 place-items-center rounded-full active:bg-on-surface/10 {liked
				? 'text-primary'
				: 'text-on-surface-variant'}"
			aria-label={liked ? `Unlike ${track.title}` : `Like ${track.title}`}
			aria-pressed={liked}
			onclick={() => void library.toggleLike(track)}
		>
			<Icon name={liked ? 'favorite' : 'favoriteOutline'} size={20} />
		</button>
	{/if}
</div>
