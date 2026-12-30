<script lang="ts">
	import { page } from '$app/state';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Lockup from '$lib/components/music/Lockup.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import NearViewport from '$lib/components/NearViewport.svelte';
	import TrackList from '$lib/components/TrackList.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, trackFromMusicItem, type BrowsePage } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	let browse = $state<BrowsePage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const browseId = $derived(page.url.searchParams.get('id') ?? '');
	const params = $derived(page.url.searchParams.get('params'));
	const fallbackTitle = $derived(page.url.searchParams.get('title') ?? 'Browse');

	$effect(() => {
		if (!browseId) return;
		const key = `browse:${browseId}:${params ?? ''}`;
		const hit = cacheGet<BrowsePage>(key);
		let cancelled = false;
		error = null;
		if (hit) {
			browse = hit.data;
			loading = false;
			if (!hit.stale) return;
		} else {
			loading = true;
			browse = null;
		}
		void api
			.getBrowse(browseId, params, fallbackTitle)
			.then((data) => {
				cacheSet(key, data);
				if (!cancelled) browse = data;
			})
			.catch((e) => {
				if (!cancelled && !hit) error = String(e);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

	const playable = $derived((browse?.grid ?? []).filter((i) => i.kind === 'song' || i.kind === 'video').map(trackFromMusicItem));
</script>

<PageTitle title={browse?.title || fallbackTitle} />

{#if loading && !browse}
	<ListSkeleton variant="grid" label="Loading browse" />
{:else if error}
	<PageState title="Couldn’t load this page" detail={error} />
{:else if browse}
	{@const b = browse}
	{#if !b.grid.length && !b.tracks.length && !b.shelves.length}
		<PageState title="Nothing here yet" />
	{/if}
	{#if b.grid.length > 0}
		<ul class="{seeAllGrid} ot-shelf" data-wide={b.grid.every((i) => i.wide) || undefined}>
			{#each b.grid as item, i (`${item.id}-${i}`)}
				<li>
					<NearViewport height={item.wide ? 'wide' : 'square'} eager={i < 6}>
						<Lockup {item} width={180} onplay={() => player.play(trackFromMusicItem(item), playable, b.title, page.url.pathname + page.url.search)} />
					</NearViewport>
				</li>
			{/each}
		</ul>
	{/if}
	{#if b.tracks.length > 0}
		<TrackList tracks={b.tracks} class="pt-7">
			{#snippet children(track)}
				<TrackRow {track} onplay={() => player.play(track, b.tracks, b.title, page.url.pathname + page.url.search)} />
			{/snippet}
		</TrackList>
	{/if}
	{#if !b.grid.length}
		{#each b.shelves as shelf, i (`${shelf.title}-${i}`)}
			<ShelfRow {shelf} />
		{/each}
	{/if}
{/if}
