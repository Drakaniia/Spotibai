<script lang="ts" module>
	import type { ExplorePage } from '$lib/ipc';
	let cachedExplore: ExplorePage | null = null;
</script>

<script lang="ts">
	import Artwork from '$lib/components/Artwork.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { api, itemHref, trackFromMusicItem, type Category, type MusicItem } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const chips = ['For you', 'Moods', 'New releases', 'Charts'] as const;
	let chip = $state<(typeof chips)[number]>('For you');
	let data = $state<ExplorePage | null>(cachedExplore);
	let loading = $state(cachedExplore === null);
	let error = $state<string | null>(null);

	async function load() {
		loading = true;
		error = null;
		try {
			const page = await api.getExplore();
			data = page;
			cachedExplore = page;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (!data) void load();
	});

	const allCategories = $derived(data?.categories.flatMap((g) => g.categories) ?? []);
	const allItems = $derived(data?.shelves.flatMap((s) => s.items) ?? []);
	const quickArtists = $derived(
		allItems.filter((i) => i.kind === 'artist' || i.kind === 'album').slice(0, 8)
	);

	function browseHref(cat: Category): string {
		const q = new URLSearchParams({ id: cat.link.browseId, title: cat.title });
		if (cat.link.params) q.set('params', cat.link.params);
		return `/browse?${q.toString()}`;
	}

	type BoardCard =
		| { kind: 'mood'; cat: Category }
		| { kind: 'item'; badge: string; item: MusicItem };

	const board = $derived.by(() => {
		const left: BoardCard[] = [];
		const right: BoardCard[] = [];
		const cats = allCategories.slice(0, 6);
		const cards: { badge: string; item: MusicItem }[] = [];
		for (const shelf of data?.shelves ?? []) {
			for (const item of shelf.items.slice(0, 4)) {
				cards.push({ badge: shelf.title, item });
			}
		}
		const max = Math.max(cats.length, cards.length);
		let idx = 0;
		for (let i = 0; i < max && idx < 12; i++) {
			const moodCol = i % 2 === 0 ? left : right;
			const cardCol = i % 2 === 0 ? right : left;
			if (cats[i]) {
				moodCol.push({ kind: 'mood', cat: cats[i]! });
				idx++;
			}
			if (cards[i]) {
				cardCol.push({ kind: 'item', ...cards[i]! });
				idx++;
			}
		}
		return [left, right] as const;
	});

	const filteredShelves = $derived.by(() => {
		const shelves = data?.shelves ?? [];
		if (chip === 'New releases') {
			const hit = shelves.filter((s) => /new|release|album/i.test(s.title));
			return hit.length ? hit : shelves;
		}
		if (chip === 'Charts') {
			const hit = shelves.filter((s) => /chart|top|trending/i.test(s.title));
			return hit.length ? hit : shelves;
		}
		return shelves;
	});
</script>

<PageTitle title="Explore" />

{#if quickArtists.length > 0}
	<div class="flex gap-2 overflow-x-auto px-4 pb-3 [scrollbar-width:none]">
		{#each quickArtists as item (item.id)}
			{@const href = itemHref(item)}
			{#if href}
				<a
					{href}
					class="flex h-12 shrink-0 items-center gap-2.5 rounded-full bg-surface-container-high pr-4 pl-1.5 active:scale-95 transition-transform"
				>
					<Artwork src={item.thumbnail} seed={item.id} class="size-9 rounded-full" />
					<span class="max-w-36 truncate text-title-sm">{item.title}</span>
				</a>
			{/if}
		{/each}
	</div>
{/if}

<div class="flex gap-2 overflow-x-auto px-4 pb-4 [scrollbar-width:none]">
	{#each chips as c (c)}
		<button
			class="h-12 shrink-0 rounded-full px-5 text-title-md transition-colors {chip === c
				? 'bg-on-surface text-background'
				: 'bg-surface-container-high'}"
			aria-pressed={chip === c}
			onclick={() => (chip = c)}>{c}</button
		>
	{/each}
</div>

{#if loading && !data}
	<div class="grid grid-cols-2 gap-3 px-4">
		{#each [0, 1, 2, 3] as i (i)}
			<div class="aspect-square animate-pulse rounded-lg bg-surface-container-high"></div>
		{/each}
	</div>
{:else if error && !data}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load Explore</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
		<button
			class="mt-4 h-12 rounded-full bg-surface-container-high px-6 text-title-sm"
			onclick={() => void load()}
		>
			Retry
		</button>
	</div>
{:else if chip === 'For you'}
	<div class="grid grid-cols-2 items-start gap-3 px-4 pb-6">
		{#each board as col, ci (ci)}
			<div class="flex flex-col gap-3">
				{#each col as card, i (i)}
					{#if card.kind === 'mood'}
						<a
							href={browseHref(card.cat)}
							class="flex aspect-[1/0.85] items-end rounded-lg p-4 text-headline-sm text-white active:scale-[0.98] transition-transform"
							style="background: linear-gradient(145deg, color-mix(in srgb, {card.cat.color} 72%, #000), color-mix(in srgb, {card.cat.color} 38%, #000))"
						>
							<span class="line-clamp-2 drop-shadow-[0_1px_2px_rgba(0,0,0,0.65)]">{card.cat.title}</span>
						</a>
					{:else}
						{@const href = itemHref(card.item)}
						{#if href}
							<a {href} class="block w-full text-left active:scale-[0.98] transition-transform">
								<div class="relative overflow-hidden rounded-lg">
									<Artwork src={card.item.thumbnail} seed={card.item.id} class="aspect-square w-full" />
									<span class="absolute top-2.5 left-2.5 max-w-[85%] truncate rounded-full bg-black/60 px-2.5 py-0.5 text-label-sm text-on-surface">
										{card.badge}
									</span>
								</div>
								<div class="mt-2 truncate px-1 text-title-md">{card.item.title}</div>
								<div class="truncate px-1 text-body-md text-on-surface-variant">{card.item.subtitle || card.item.kind}</div>
							</a>
						{:else}
							<button
								class="block w-full text-left active:scale-[0.98] transition-transform"
								onclick={() => player.play(trackFromMusicItem(card.item))}
							>
								<div class="relative overflow-hidden rounded-lg">
									<Artwork src={card.item.thumbnail} seed={card.item.id} class="aspect-square w-full" />
									<span class="absolute top-2.5 left-2.5 max-w-[85%] truncate rounded-full bg-black/60 px-2.5 py-0.5 text-label-sm text-on-surface">
										{card.badge}
									</span>
								</div>
								<div class="mt-2 truncate px-1 text-title-md">{card.item.title}</div>
								<div class="truncate px-1 text-body-md text-on-surface-variant">{card.item.subtitle}</div>
							</button>
						{/if}
					{/if}
				{/each}
			</div>
		{/each}
	</div>
	{#each data?.shelves ?? [] as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{:else if chip === 'Moods'}
	<div class="space-y-6 px-4 pb-6">
		{#each data?.categories ?? [] as group (group.title)}
			<section>
				<h2 class="px-2 pb-3 text-title-lg">{group.title}</h2>
				<div class="grid grid-cols-2 gap-2.5">
					{#each group.categories as cat (`${cat.link.browseId}-${cat.link.params ?? cat.title}`)}
						<a
							href={browseHref(cat)}
							class="flex h-16 items-center overflow-hidden rounded-md bg-surface-container-high active:opacity-80"
						>
							<span class="h-full w-2 shrink-0" style="background: {cat.color}"></span>
							<span class="truncate px-3.5 text-title-sm">{cat.title}</span>
						</a>
					{/each}
				</div>
			</section>
		{/each}
	</div>
{:else}
	{#each filteredShelves as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{/if}
