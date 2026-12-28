<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { trackFromMusicItem, type MusicItem, type Shelf } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import Lockup from './music/Lockup.svelte';
	import { shelfHeader, shelfKinds, shelfList, shelfSection, type ShelfKind } from './music/shelf';

	let { shelf, singleTrack = false }: { shelf: Shelf; singleTrack?: boolean } = $props();

	const kind = $derived<ShelfKind>(shelf.layout === 'tracks' ? 'tracks' : shelf.layout === 'video' ? 'video' : shelf.layout === 'circle' ? 'circle' : 'square');
	const playableTracks = $derived(
		shelf.items.filter((i) => i.kind === 'song' || i.kind === 'video').map((i) => trackFromMusicItem(i))
	);
	const seeAll = $derived.by(() => {
		if (shelf.seeAll?.browseId === 'SPOTIBAI_POPULAR_PLAYLISTS') {
			return `/playlists/trending${shelf.seeAll.params ? `?country=${encodeURIComponent(shelf.seeAll.params)}` : ''}`;
		}
		if (!shelf.seeAll) {
			if (/trending community playlists/i.test(shelf.title)) return '/playlists/trending';
			return null;
		}
		const q = new URLSearchParams({ id: shelf.seeAll.browseId, title: shelf.title });
		if (shelf.seeAll.params) q.set('params', shelf.seeAll.params);
		return `/browse?${q.toString()}`;
	});

	function play(item: MusicItem) {
		const track = trackFromMusicItem(item);
		player.play(track, singleTrack ? [track] : playableTracks, shelf.title);
	}
</script>

<section class={shelfSection} aria-label={shelf.title}>
	<!-- The shelf's title, a link with a chevron when there's a page behind it. -->
	<div class={shelfHeader}>
		<div class="min-w-0">
			{#if shelf.strapline}
				<div class="truncate type-callout text-secondary">{shelf.strapline}</div>
			{/if}
			<h2 class="truncate type-title-2-emphasized tracking-[-0.01em]">
				{#if seeAll}
					<a href={seeAll} class="group/title inline-flex items-center gap-0.5">
						{shelf.title}
						<ChevronRight
							size={18}
							strokeWidth={2.6}
							class="text-secondary transition-[translate,color] duration-200 ease-(--ot-ease-settle) group-hover/title:translate-x-0.5 group-hover/title:text-primary"
						/>
					</a>
				{:else}
					{shelf.title}
				{/if}
			</h2>
		</div>
	</div>
	<ul class="ot-shelf {shelfList} {shelfKinds[kind]}">
		{#each shelf.items as item, i (`${item.id}-${i}`)}
			<li><Lockup {item} layout={shelf.layout} onplay={() => play(item)} /></li>
		{/each}
	</ul>
</section>
