<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { trackFromMusicItem, type MusicItem, type Shelf } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import NearViewport from './NearViewport.svelte';
	import Lockup from './music/Lockup.svelte';
	import { shelfHeader, shelfKinds, shelfList, shelfSection } from './music/shelf';

	let { shelf, singleTrack = false }: { shelf: Shelf; singleTrack?: boolean } = $props();

	// Mobile grid widths plus captions. Track shelves have up to four rows.
	const height = $derived({ tracks: 55, circle: 144, video: 152, square: 183 }[shelf.layout]);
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
	<NearViewport height={shelf.layout === 'tracks' ? Math.min(4, shelf.items.length) * height : height}>
		<ul class="ot-shelf {shelfList} {shelfKinds[shelf.layout]}">
			{#each shelf.items as item, i (`${item.id}-${i}`)}
				<li>
					<NearViewport {height} eager={i < (shelf.layout === 'tracks' ? 8 : 4)}>
						<Lockup {item} layout={shelf.layout} onplay={() => play(item)} />
					</NearViewport>
				</li>
			{/each}
		</ul>
	</NearViewport>
</section>
