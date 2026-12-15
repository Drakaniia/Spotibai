<script lang="ts">
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import Podcast from '@lucide/svelte/icons/podcast';
	import Radio from '@lucide/svelte/icons/radio';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, type Category, type ExplorePage } from '$lib/ipc';

	const chips = ['New', 'Moods & Genres'] as const;
	let chip = $state<(typeof chips)[number]>('New');
	const cached = cacheGet<ExplorePage>('explore', { persist: true });
	let data = $state<ExplorePage | null>(cached?.data ?? null);
	let loading = $state(!cached);
	let error = $state<string | null>(null);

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

<div class="mx-(--body-gutter) mt-4">
	<div class="ot-segmented" role="radiogroup" aria-label="Show">
		{#each chips as c (c)}
			<button role="radio" aria-checked={chip === c} onclick={() => (chip = c)}>{c}</button>
		{/each}
	</div>
</div>

{#if loading && !data}
	<PageState loading />
{:else if error && !data}
	<PageState title="Couldn’t load Explore" detail={error} onretry={() => void load()} />
{:else if chip === 'New'}
	{#each data?.shelves ?? [] as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{:else}
	<!-- Moods and genres: 16:9 tiles in YouTube's colour for each, the name at the bottom left. -->
	{#each data?.categories ?? [] as group (group.title)}
		<section class="pt-7" aria-label={group.title}>
			<h2 class="mx-(--body-gutter) type-title-2-emphasized">{group.title}</h2>
			<ul class="mx-(--body-gutter) mt-3 mb-2 grid grid-cols-2 gap-2.5 sm:grid-cols-3 sm:gap-4">
				{#each group.categories as cat (`${cat.link.browseId}-${cat.link.params ?? cat.title}`)}
					<li>
						<a
							href={browseHref(cat)}
							class="ot-press relative flex aspect-video items-end overflow-hidden rounded-artwork-lg bg-[radial-gradient(120%_90%_at_100%_0%,color-mix(in_srgb,var(--tile-color)_70%,#fff)_0%,transparent_70%),linear-gradient(160deg,var(--tile-color),color-mix(in_srgb,var(--tile-color)_55%,#000))] px-3.5 py-3 text-white"
							style="--tile-color: {cat.color}"
						>
							<span class="relative type-title-3-emphasized [text-shadow:0_1px_8px_#0000004d]">{cat.title}</span>
						</a>
					</li>
				{/each}
			</ul>
		</section>
	{/each}
{/if}
