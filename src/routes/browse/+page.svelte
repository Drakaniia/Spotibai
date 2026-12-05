<script lang="ts">
	import { page } from '$app/state';
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, artistLine, itemHref, trackFromMusicItem, type BrowsePage } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	let browse = $state<BrowsePage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const browseId = $derived(page.url.searchParams.get('id') ?? '');
	const params = $derived(page.url.searchParams.get('params'));
	const fallbackTitle = $derived(page.url.searchParams.get('title') ?? 'Browse');

	$effect(() => {
		if (!browseId) return;
		let cancelled = false;
		loading = true;
		error = null;
		browse = null;
		void api
			.getBrowse(browseId, params, fallbackTitle)
			.then((data) => {
				if (!cancelled) browse = data;
			})
			.catch((e) => {
				if (!cancelled) error = String(e);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});
</script>

<header class="sticky top-0 z-10 flex items-center gap-3 bg-background/90 px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] pb-2 backdrop-blur-md">
	<button
		aria-label="Back"
		class="grid size-12 shrink-0 place-items-center rounded-full bg-surface-container-high active:opacity-80"
		onclick={() => history.back()}
	>
		<Icon name="back" />
	</button>
	<span class="min-w-0 flex-1 truncate text-title-md">{browse?.title ?? fallbackTitle}</span>
</header>

{#if loading}
	<div class="grid grid-cols-2 gap-3 px-4 pt-3">
		{#each [0, 1, 2, 3] as i (i)}
			<div class="aspect-square animate-pulse rounded-md bg-surface-container-high"></div>
		{/each}
	</div>
{:else if error}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load page</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
	</div>
{:else if browse}
	{#each browse.shelves as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}

	{#if browse.grid.length > 0}
		<div class="grid grid-cols-2 gap-3 px-4 pb-6">
			{#each browse.grid as item (item.id)}
				{@const href = itemHref(item)}
				{#if href}
					<a {href} class="block text-left active:scale-95 transition-transform">
						<Artwork
							src={item.thumbnail}
							seed={item.id}
							class="aspect-square w-full {item.kind === 'artist' ? 'rounded-full' : 'rounded-md'}"
						/>
						<div class="mt-2 truncate text-title-sm">{item.title}</div>
						<div class="truncate text-body-sm text-on-surface-variant">
							{item.subtitle || artistLine(item.artists)}
						</div>
					</a>
				{:else}
					<button
						class="block text-left active:scale-95 transition-transform"
						onclick={() => player.play(trackFromMusicItem(item))}
					>
						<Artwork src={item.thumbnail} seed={item.id} class="aspect-square w-full rounded-md" />
						<div class="mt-2 truncate text-title-sm">{item.title}</div>
						<div class="truncate text-body-sm text-on-surface-variant">{item.subtitle}</div>
					</button>
				{/if}
			{/each}
		</div>
	{/if}

	{#if browse.tracks.length > 0}
		<div class="pb-6">
			{#each browse.tracks as track (track.videoId)}
				<TrackRow {track} onplay={() => player.play(track, browse!.tracks, browse!.title)} />
			{/each}
		</div>
	{/if}
{/if}
