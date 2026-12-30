<script lang="ts">
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Lockup from '$lib/components/music/Lockup.svelte';
	import NearViewport from '$lib/components/NearViewport.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import { api, type MusicItem } from '$lib/ipc';
	import { region } from '$lib/state/region.svelte';

	type Filter = 'all' | 'region' | 'featured' | 'community';
	type Sort = 'popular' | 'title';

	interface TaggedPlaylist {
		item: MusicItem;
		tags: Set<Filter>;
		order: number;
		views: number;
	}

	const FILTERS: { id: Filter; label: string }[] = [
		{ id: 'all', label: 'All' },
		{ id: 'region', label: 'Region' },
		{ id: 'featured', label: 'Featured' },
		{ id: 'community', label: 'Community' }
	];

	let filter = $state<Filter>('all');
	let sort = $state<Sort>('popular');
	let textFilter = $state('');
	let loading = $state(true);
	let error = $state<string | null>(null);
	let playlists = $state<TaggedPlaylist[]>([]);

	function parseViews(subtitle: string): number {
		const lower = subtitle.toLowerCase();
		for (const seg of lower.split(/[·|•]/)) {
			if (!/(view|play|listen|save)/.test(seg)) continue;
			const token = seg.trim().split(/\s+/)[0]?.replaceAll(',', '') ?? '';
			const m = token.match(/^(\d+(?:\.\d+)?)([kmb])?$/);
			if (!m) continue;
			const mult = m[2] === 'b' ? 1e9 : m[2] === 'm' ? 1e6 : m[2] === 'k' ? 1e3 : 1;
			return Number(m[1]) * mult;
		}
		return 0;
	}

	async function load() {
		loading = true;
		error = null;
		const code = region.code;
		const name = region.name;
		const isGlobal = code.toUpperCase() === 'ZZ' || name.trim().toLowerCase() === 'the world';
		const regionFeaturedQ = isGlobal ? 'top hits worldwide' : `top hits ${name}`;
		const regionCommunityQ = isGlobal ? 'viral hits' : `viral hits ${name}`;

		try {
			const [chartsRes, featuredRes, communityRes, worldRes] = await Promise.allSettled([
				api.getCharts(code, name),
				api.searchCatalog(regionFeaturedQ),
				api.searchCatalog(regionCommunityQ),
				isGlobal ? Promise.resolve(null) : api.searchCatalog('trending community playlists')
			]);

			const map = new Map<string, TaggedPlaylist>();
			let seq = 0;

			function add(items: MusicItem[], tag: Filter) {
				for (const item of items) {
					if (item.kind !== 'playlist') continue;
					const existing = map.get(item.id);
					if (existing) {
						existing.tags.add(tag);
					} else {
						map.set(item.id, {
							item,
							tags: new Set<Filter>(['all', tag]),
							order: seq++,
							views: parseViews(item.subtitle)
						});
					}
				}
			}

			if (chartsRes.status === 'fulfilled') {
				for (const shelf of chartsRes.value) {
					if (/popular playlist|trending.*playlist/i.test(shelf.title)) {
						add(shelf.items, 'region');
					}
				}
			}
			if (featuredRes.status === 'fulfilled') {
				add(featuredRes.value.playlists, 'featured');
				add(featuredRes.value.playlists, 'region');
			}
			if (communityRes.status === 'fulfilled') {
				add(communityRes.value.playlists, 'community');
			}
			if (worldRes.status === 'fulfilled' && worldRes.value) {
				add(worldRes.value.playlists, 'community');
			}

			if (map.size === 0) {
				const failed = [chartsRes, featuredRes, communityRes, worldRes].find(
					(r): r is PromiseRejectedResult => r.status === 'rejected'
				);
				if (failed) error = String(failed.reason);
			}
			playlists = Array.from(map.values());
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void region.code;
		void load();
	});

	const visible = $derived.by(() => {
		const q = textFilter.trim().toLowerCase();
		const filtered = playlists.filter((p) => {
			if (!p.tags.has(filter)) return false;
			if (!q) return true;
			return (
				p.item.title.toLowerCase().includes(q) ||
				p.item.subtitle.toLowerCase().includes(q)
			);
		});
		if (sort === 'title') {
			return [...filtered].sort((a, b) => a.item.title.localeCompare(b.item.title));
		}
		return [...filtered].sort((a, b) => b.views - a.views || a.order - b.order);
	});
</script>

<PageTitle title="Trending Community Playlists" />

<div class="mx-(--body-gutter) mt-3 flex flex-wrap items-center gap-2">
	<div class="flex flex-wrap gap-2" role="group" aria-label="Filter playlists">
		{#each FILTERS as f (f.id)}
			<button
				type="button"
				aria-pressed={filter === f.id}
				onclick={() => (filter = f.id)}
				class="ot-press rounded-full px-3.5 py-1.5 type-callout transition-colors {filter === f.id
					? 'bg-primary text-pageBG font-semibold'
					: 'bg-quinary text-primary hover:bg-quaternary'}"
			>
				{f.label === 'Region' ? region.name : f.label}
			</button>
		{/each}
	</div>

	<div class="relative ml-auto flex min-w-[180px] items-center">
		<Search size={14} class="pointer-events-none absolute left-3 text-tertiary" aria-hidden="true" />
		<input
			type="search"
			bind:value={textFilter}
			placeholder="Filter playlists…"
			aria-label="Filter playlists"
			class="h-9 w-full rounded-pill border border-search-border bg-page pr-8 pl-8 type-callout text-primary placeholder:text-tertiary [&::-webkit-search-cancel-button]:hidden"
		/>
		{#if textFilter}
			<button
				type="button"
				aria-label="Clear filter"
				onclick={() => (textFilter = '')}
				class="absolute right-2 grid size-5 place-items-center rounded-full bg-tertiary text-page"
			>
				<X size={11} strokeWidth={3} />
			</button>
		{/if}
	</div>

	<button
		type="button"
		onclick={() => (sort = sort === 'popular' ? 'title' : 'popular')}
		class="ot-press rounded-full bg-quinary px-3.5 py-1.5 type-callout text-primary hover:bg-quaternary"
	>
		Sort: {sort === 'popular' ? 'Popular' : 'A–Z'}
	</button>
</div>

{#if loading && playlists.length === 0}
	<ListSkeleton variant="grid" label="Loading playlists" />
{:else if error && playlists.length === 0}
	<PageState title="Couldn’t load playlists" detail={error} onretry={() => void load()} />
{:else if visible.length === 0}
	<PageState title="No matching playlists" detail="Try clearing the filter or switching categories." />
{:else}
	<p class="mx-(--body-gutter) mt-3 type-callout text-secondary">
		{visible.length} {visible.length === 1 ? 'playlist' : 'playlists'}
	</p>
	<ul class="{seeAllGrid} ot-shelf mt-2">
		{#each visible as entry, i (entry.item.id)}
			<li>
				<NearViewport height="square" eager={i < 6}>
					<Lockup item={entry.item} width={180} onplay={() => {}} />
				</NearViewport>
			</li>
		{/each}
	</ul>
{/if}
