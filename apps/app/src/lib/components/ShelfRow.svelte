<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/ShelfView.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import { trackFromMusicItem, type MusicItem, type Shelf } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import Lockup from './music/Lockup.svelte';
	import { shelfHeader, shelfKinds, shelfList, shelfSection, type ShelfKind } from './music/shelf';

	let { shelf }: { shelf: Shelf } = $props();

	const kind = $derived<ShelfKind>(shelf.layout === 'tracks' ? 'tracks' : shelf.layout === 'video' ? 'video' : shelf.layout === 'circle' ? 'circle' : 'square');
	const playableTracks = $derived(
		shelf.items.filter((i) => i.kind === 'song' || i.kind === 'video').map((i) => trackFromMusicItem(i))
	);
	const seeAll = $derived.by(() => {
		if (!shelf.seeAll) return null;
		const q = new URLSearchParams({ id: shelf.seeAll.browseId, title: shelf.title });
		if (shelf.seeAll.params) q.set('params', shelf.seeAll.params);
		return `/browse?${q.toString()}`;
	});

	function play(item: MusicItem) {
		player.play(trackFromMusicItem(item), playableTracks, shelf.title);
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
