<script lang="ts">
	import { untrack } from 'svelte';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import Podcast from '@lucide/svelte/icons/podcast';
	import Radio from '@lucide/svelte/icons/radio';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, type BrowsePage, type Category, type ExplorePage } from '$lib/ipc';
	import { REGIONS, region, regionName } from '$lib/state/region.svelte';

	const chips = ['New', 'Moods & Genres'] as const;
	const CAT_THUMB_CACHE_KEY = 'explore:cat-thumbs';
	const CAT_THUMB_TTL_MS = 24 * 60 * 60 * 1000;
	const CAT_FETCH_CONCURRENCY = 4;

	let chip = $state<(typeof chips)[number]>('New');
	const cached = cacheGet<ExplorePage>('explore', { persist: true });
	const cachedThumbs = cacheGet<Record<string, string>>(CAT_THUMB_CACHE_KEY, {
		persist: true,
		ttlMs: CAT_THUMB_TTL_MS
	});
	let data = $state<ExplorePage | null>(cached?.data ?? null);
	let loading = $state(!cached);
	let error = $state<string | null>(null);
	let catThumbs = $state<Record<string, string>>(cachedThumbs?.data ?? {});

	function catKey(cat: Category): string {
		return `${cat.link.browseId}-${cat.link.params ?? cat.title}`;
	}

	function pickThumb(page: BrowsePage): string | null {
		for (const item of page.grid) {
			if (item.thumbnail) return item.thumbnail;
		}
		for (const shelf of page.shelves) {
			const preferred = shelf.items.find((i) => !i.wide && i.thumbnail) ?? shelf.items.find((i) => i.thumbnail);
			if (preferred?.thumbnail) return preferred.thumbnail;
		}
		for (const track of page.tracks) {
			if (track.thumbnail) return track.thumbnail;
		}
		return null;
	}

	async function load(silent = false) {
		if (!silent) loading = true;
		error = null;
		try {
			const page = await api.getExplore();
			data = page;
			cacheSet('explore', page, { persist: true });
		} catch (e) {
			if (!data) error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		const hit = cacheGet<ExplorePage>('explore', { persist: true });
		if (!hit) {
			void load(false);
		} else if (hit.stale) {
			void load(true);
		}
	});

	$effect(() => {
		if (chip !== 'Moods & Genres' || !data?.categories?.length) return;
		const queue = data.categories
			.flatMap((g) => g.categories)
			.filter((cat) => !untrack(() => catThumbs[catKey(cat)]));
		if (!queue.length) return;

		let cancelled = false;
		let index = 0;

		async function worker() {
			while (!cancelled && index < queue.length) {
				const cat = queue[index++];
				const key = catKey(cat);
				try {
					const page = await api.getBrowse(cat.link.browseId, cat.link.params, cat.title);
					if (cancelled) return;
					const thumb = pickThumb(page);
					if (thumb) {
						catThumbs = { ...catThumbs, [key]: thumb };
						cacheSet(CAT_THUMB_CACHE_KEY, catThumbs, { persist: true });
					}
				} catch {
					// Keep gradient tile if a category preview fails to load.
				}
			}
		}

		for (let i = 0; i < Math.min(CAT_FETCH_CONCURRENCY, queue.length); i++) {
			void worker();
		}

		return () => {
			cancelled = true;
		};
	});

	function browseHref(cat: Category): string {
		const q = new URLSearchParams({ id: cat.link.browseId, title: cat.title });
		if (cat.link.params) q.set('params', cat.link.params);
		return `/browse?${q.toString()}`;
	}

</script>

<PageTitle title="Explore" />

<div class="mx-(--body-gutter) mt-4 grid grid-cols-2 gap-2.5 md:hidden">
	<a
		href="/podcasts"
		class="ot-press flex items-center gap-3 rounded-artwork-lg bg-quinary px-3.5 py-3 text-primary"
	>
		<span class="grid size-9 flex-none place-items-center rounded-full bg-key/15 text-key">
			<Podcast size={18} />
		</span>
		<span class="min-w-0 truncate type-body-emphasized">Podcasts</span>
	</a>
	<a
		href="/radio"
		class="ot-press flex items-center gap-3 rounded-artwork-lg bg-quinary px-3.5 py-3 text-primary"
	>
		<span class="grid size-9 flex-none place-items-center rounded-full bg-key/15 text-key">
			<Radio size={18} />
		</span>
		<span class="min-w-0 truncate type-body-emphasized">Radio</span>
	</a>
	<a
		href="/dj"
		class="ot-press flex items-center gap-3 rounded-artwork-lg bg-quinary px-3.5 py-3 text-primary"
	>
		<span class="grid size-9 flex-none place-items-center rounded-full bg-key/15 text-key">
			<Disc3 size={18} />
		</span>
		<span class="min-w-0 truncate type-body-emphasized">DJ Mix</span>
	</a>
	<a
		href="/blend"
		class="ot-press flex items-center gap-3 rounded-artwork-lg bg-quinary px-3.5 py-3 text-primary"
	>
		<span class="grid size-9 flex-none place-items-center rounded-full bg-key/15 text-key">
			<Sparkles size={18} />
		</span>
		<span class="min-w-0 truncate type-body-emphasized">Taste Blend</span>
	</a>
</div>

<div class="mx-(--body-gutter) mt-4 flex flex-wrap items-center justify-between gap-3">
	<div class="ot-segmented" role="radiogroup" aria-label="Show">
		{#each chips as c (c)}
			<button role="radio" aria-checked={chip === c} onclick={() => (chip = c)}>{c}</button>
		{/each}
	</div>
	<label class="flex items-center gap-2 type-callout text-secondary">
		<span>Charts</span>
		<select
			class="ot-field ot-select h-9 appearance-none bg-quinary ps-3 pe-7 type-callout text-primary"
			aria-label="Chart country"
			value={region.code}
			onchange={(e) => region.set(e.currentTarget.value)}
		>
			<option value="ZZ">Worldwide</option>
			{#each REGIONS as code (code)}
				<option value={code}>{regionName(code)}</option>
			{/each}
		</select>
	</label>
</div>

{#if loading && !data}
	<ListSkeleton variant="shelf" label="Loading Explore" />
{:else if error && !data}
	<PageState title="Couldn’t load Explore" detail={error} onretry={() => void load()} />
{:else if chip === 'New'}
	{#each data?.shelves ?? [] as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{:else}
	<!-- Moods and genres: compact Spotify-style tiles with tilted cover artwork. -->
	{#each data?.categories ?? [] as group (group.title)}
		<section class="pt-7" aria-label={group.title}>
			<h2 class="mx-(--body-gutter) type-title-2-emphasized">{group.title}</h2>
			<ul class="mx-(--body-gutter) mt-3 mb-2 grid grid-cols-2 gap-2.5 sm:grid-cols-3 sm:gap-3 md:grid-cols-4 xl:grid-cols-5">
				{#each group.categories as cat (catKey(cat))}
					{@const thumb = catThumbs[catKey(cat)]}
					<li>
						<a
							href={browseHref(cat)}
							class="ot-press group relative flex aspect-[16/7] min-h-22 items-start overflow-hidden rounded-artwork-lg bg-[radial-gradient(120%_90%_at_100%_0%,color-mix(in_srgb,var(--tile-color)_70%,#fff)_0%,transparent_70%),linear-gradient(160deg,var(--tile-color),color-mix(in_srgb,var(--tile-color)_55%,#000))] px-3.5 py-3 text-white transition-[filter] duration-200 hover:brightness-110 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-key"
							style="--tile-color: {cat.color}"
						>
							<span class="relative z-10 flex min-w-0 items-center gap-0.5 pr-14 type-title-3-emphasized [text-shadow:0_1px_8px_#0000004d]">
								<span class="line-clamp-2">{cat.title}</span>
								<ChevronRight
									size={16}
									class="flex-none opacity-0 -translate-x-1 transition-[opacity,transform] duration-200 ease-out group-hover:translate-x-0 group-hover:opacity-90 group-focus-visible:translate-x-0 group-focus-visible:opacity-90"
									aria-hidden="true"
								/>
							</span>
							{#if thumb}
								<img
									src={thumb}
									alt=""
									loading="lazy"
									decoding="async"
									class="pointer-events-none absolute -right-2 -bottom-2 size-16 rotate-[22deg] rounded-md object-cover shadow-[0_6px_14px_rgba(0,0,0,0.42)] transition-transform duration-300 ease-out group-hover:-translate-x-0.5 group-hover:scale-105 group-hover:rotate-[16deg] group-focus-visible:-translate-x-0.5 group-focus-visible:scale-105 group-focus-visible:rotate-[16deg] sm:size-[72px]"
								/>
							{/if}
						</a>
					</li>
				{/each}
			</ul>
		</section>
	{/each}
{/if}
