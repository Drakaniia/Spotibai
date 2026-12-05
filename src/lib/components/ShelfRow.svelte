<script lang="ts">
	import { artistLine, itemHref, trackFromMusicItem, type MusicItem, type Shelf } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import Artwork from './Artwork.svelte';
	import Icon from './Icon.svelte';

	let { shelf }: { shelf: Shelf } = $props();

	const playableTracks = $derived(
		shelf.items
			.filter((i) => i.kind === 'song' || i.kind === 'video')
			.map((i) => trackFromMusicItem(i))
	);

	function playItem(item: MusicItem) {
		player.play(trackFromMusicItem(item), playableTracks, shelf.title);
	}

	function seeAllHref() {
		if (!shelf.seeAll) return null;
		const q = new URLSearchParams({ id: shelf.seeAll.browseId, title: shelf.title });
		if (shelf.seeAll.params) q.set('params', shelf.seeAll.params);
		return `/browse?${q.toString()}`;
	}
</script>

<section class="pb-6">
	<div class="flex items-end justify-between gap-2 px-6 pb-3">
		<div class="min-w-0">
			{#if shelf.strapline}
				<div class="truncate text-label-md text-on-surface-variant uppercase tracking-wider">
					{shelf.strapline}
				</div>
			{/if}
			<h2 class="truncate text-title-lg">{shelf.title}</h2>
		</div>
		{#if seeAllHref()}
			<a
				href={seeAllHref()}
				class="flex h-12 shrink-0 items-center gap-0.5 rounded-full bg-surface-container-high px-4 text-label-lg text-on-surface active:opacity-80"
			>
				More
				<Icon name="chevronRight" size={16} />
			</a>
		{/if}
	</div>

	{#if shelf.layout === 'tracks'}
		<div class="flex flex-col px-4">
			{#each shelf.items.slice(0, 8) as item (item.id)}
				{@const href = itemHref(item)}
				{#if href}
					<a {href} class="flex items-center gap-3.5 rounded-sm px-2 py-2 active:bg-on-surface/10">
						<Artwork
							src={item.thumbnail}
							seed={item.id}
							class="size-13 {item.kind === 'artist' ? 'rounded-full' : 'rounded-sm'}"
						/>
						<div class="min-w-0 flex-1">
							<div class="truncate text-body-lg">{item.title}</div>
							<div class="truncate text-body-md text-on-surface-variant">
								{item.subtitle || artistLine(item.artists)}
							</div>
						</div>
					</a>
				{:else}
					<button
						class="flex w-full items-center gap-3.5 rounded-sm px-2 py-2 text-left active:bg-on-surface/10"
						onclick={() => playItem(item)}
					>
						<Artwork src={item.thumbnail} seed={item.id} class="size-13 rounded-sm" />
						<div class="min-w-0 flex-1">
							<div class="truncate text-body-lg">{item.title}</div>
							<div class="truncate text-body-md text-on-surface-variant">
								{artistLine(item.artists, item.subtitle)}
							</div>
						</div>
					</button>
				{/if}
			{/each}
		</div>
	{:else}
		<div class="flex gap-3 overflow-x-auto px-6 [scrollbar-width:none]">
			{#each shelf.items as item (item.id)}
				{@const href = itemHref(item)}
				{@const isCircle = shelf.layout === 'circle' || item.kind === 'artist'}
				{@const isVideo = shelf.layout === 'video' || item.wide}
				{@const cardWidth = isVideo ? 'w-56' : 'w-36'}
				{@const artCls = isCircle ? 'size-36 rounded-full' : isVideo ? 'aspect-video w-56 rounded-md' : 'size-36 rounded-md'}
				{#if href}
					<a {href} class="{cardWidth} shrink-0 text-left active:scale-95 transition-transform">
						<Artwork src={item.thumbnail} seed={item.id} class={artCls} />
						<div class="mt-2 truncate text-title-sm {isCircle ? 'text-center' : ''}">{item.title}</div>
						<div class="truncate text-body-sm text-on-surface-variant {isCircle ? 'text-center' : ''}">
							{item.subtitle || artistLine(item.artists)}
						</div>
					</a>
				{:else}
					<button
						class="{cardWidth} shrink-0 text-left active:scale-95 transition-transform"
						onclick={() => playItem(item)}
					>
						<Artwork src={item.thumbnail} seed={item.id} class={artCls} />
						<div class="mt-2 truncate text-title-sm">{item.title}</div>
						<div class="truncate text-body-sm text-on-surface-variant">
							{artistLine(item.artists, item.subtitle)}
						</div>
					</button>
				{/if}
			{/each}
		</div>
	{/if}
</section>
