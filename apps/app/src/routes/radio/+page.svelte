<script lang="ts">
	import Heart from '@lucide/svelte/icons/heart';
	import Play from '@lucide/svelte/icons/play';
	import Plus from '@lucide/svelte/icons/plus';
	import Radio from '@lucide/svelte/icons/radio';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { api, RADIO_TAGS, type RadioStation } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const COUNTRIES = [
		['', 'All countries'],
		['US', 'United States'],
		['GB', 'United Kingdom'],
		['DE', 'Germany'],
		['FR', 'France'],
		['JP', 'Japan'],
		['CA', 'Canada'],
		['AU', 'Australia'],
		['BR', 'Brazil'],
		['IN', 'India'],
		['NL', 'Netherlands'],
		['PH', 'Philippines']
	] as const;

	let popular = $state<RadioStation[]>([]);
	let favorites = $state<RadioStation[]>([]);
	let recents = $state<RadioStation[]>([]);
	let results = $state<RadioStation[]>([]);
	let loading = $state(true);
	let searching = $state(false);
	let error = $state<string | null>(null);

	let query = $state('');
	let activeTag = $state<string | null>(null);
	let countryCode = $state('');

	let showAddForm = $state(false);
	let customName = $state('');
	let customUrl = $state('');
	let customError = $state<string | null>(null);

	const favoriteIds = $derived(new Set(favorites.map((s) => s.uuid)));
	const filtering = $derived(
		query.trim().length > 0 || activeTag !== null || countryCode.length > 0
	);

	async function loadInitial() {
		loading = true;
		error = null;
		try {
			const [pop, favs, recs] = await Promise.all([
				api.radioPopular(60),
				api.radioFavorites(),
				api.radioRecents()
			]);
			popular = pop;
			favorites = favs;
			recents = recs;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadInitial();
	});

	async function runFilter() {
		if (!filtering) {
			results = [];
			return;
		}
		searching = true;
		error = null;
		try {
			results = await api.radioSearch({
				query: query.trim() || undefined,
				tag: activeTag ?? undefined,
				countryCode: countryCode || undefined,
				limit: 60
			});
		} catch (e) {
			error = String(e);
		} finally {
			searching = false;
		}
	}

	function toggleTag(tag: string) {
		activeTag = activeTag === tag ? null : tag;
		void runFilter();
	}

	function clearFilters() {
		query = '';
		activeTag = null;
		countryCode = '';
		results = [];
	}

	async function toggleFav(station: RadioStation) {
		try {
			await api.radioToggleFavorite(station);
			favorites = await api.radioFavorites();
		} catch (e) {
			error = String(e);
		}
	}

	async function addCustom() {
		customError = null;
		try {
			const created = await api.radioAddCustom(customName, customUrl);
			favorites = await api.radioFavorites();
			customName = '';
			customUrl = '';
			showAddForm = false;
			player.playRadioStation(created);
		} catch (e) {
			customError = String(e);
		}
	}

	function stationMeta(s: RadioStation): string {
		return [
			s.uuid.startsWith('custom-') ? 'Custom stream' : null,
			s.codec,
			s.bitrate > 0 ? `${s.bitrate} kbps` : null,
			s.country,
			s.tags.slice(0, 2).join(', ') || null
		]
			.filter(Boolean)
			.join(' · ');
	}
</script>

<PageTitle title="Radio" />

{#if showAddForm}
	<form
		class="mx-(--body-gutter) mt-4 flex flex-col gap-2.5 rounded-artwork-lg bg-quinary p-4"
		onsubmit={(e) => {
			e.preventDefault();
			void addCustom();
		}}
	>
		<div class="flex items-center justify-between">
			<h2 class="type-body-emphasized text-primary">Add custom stream</h2>
			<button
				type="button"
				onclick={() => (showAddForm = false)}
				aria-label="Close"
				class="text-secondary hover:text-primary"
			>
				<X size={16} />
			</button>
		</div>
		<input
			type="text"
			bind:value={customName}
			placeholder="Station name"
			required
			class="rounded-[10px] bg-quaternary px-3 py-2 type-body text-primary placeholder:text-tertiary focus:outline-none"
		/>
		<input
			type="url"
			bind:value={customUrl}
			placeholder="https://example.com/stream.mp3 or .m3u8"
			required
			class="rounded-[10px] bg-quaternary px-3 py-2 type-body text-primary placeholder:text-tertiary focus:outline-none"
		/>
		{#if customError}
			<p class="type-callout text-red">{customError}</p>
		{/if}
		<div class="flex justify-end">
			<button type="submit" class="ot-press rounded-full bg-key px-4 py-1.5 type-body-emphasized text-white">
				Save & Play
			</button>
		</div>
	</form>
{/if}

<div class="mx-(--body-gutter) mt-4 flex flex-wrap items-center gap-2">
	<form
		class="flex min-w-0 flex-1 items-center gap-2 rounded-full bg-quinary px-3.5 py-2"
		onsubmit={(e) => {
			e.preventDefault();
			void runFilter();
		}}
	>
		<Search size={18} class="flex-none text-secondary" />
		<input
			type="search"
			bind:value={query}
			placeholder="Search 50,000+ live stations"
			aria-label="Search radio stations"
			class="min-w-0 flex-1 bg-transparent type-body text-primary placeholder:text-tertiary focus:outline-none"
		/>
		{#if filtering}
			<button
				type="button"
				onclick={clearFilters}
				aria-label="Clear filters"
				class="grid size-7 place-items-center rounded-full text-secondary hover:text-primary"
			>
				<X size={16} />
			</button>
		{/if}
	</form>
	<select
		bind:value={countryCode}
		onchange={() => void runFilter()}
		aria-label="Filter by country"
		class="rounded-full bg-quinary px-3.5 py-2 type-callout-emphasized text-primary focus:outline-none"
	>
		{#each COUNTRIES as [code, label] (code)}
			<option value={code}>{label}</option>
		{/each}
	</select>
	<button
		type="button"
		onclick={() => (showAddForm = !showAddForm)}
		class="ot-press inline-flex items-center gap-1.5 rounded-full bg-quinary px-3.5 py-2 type-callout-emphasized text-primary"
	>
		<Plus size={15} />
		Custom URL
	</button>
</div>

<div class="mx-(--body-gutter) mt-3 flex gap-2 overflow-x-auto pb-1">
	{#each RADIO_TAGS as tag (tag)}
		<button
			type="button"
			onclick={() => toggleTag(tag)}
			class="ot-press flex-none rounded-full px-3.5 py-1.5 type-callout-emphasized capitalize transition-colors {activeTag === tag
				? 'bg-key text-white'
				: 'bg-quinary text-secondary hover:text-primary'}"
		>
			{tag}
		</button>
	{/each}
</div>

{#snippet stationList(items: RadioStation[])}
	<div class="flex flex-col divide-y divide-white/5">
		{#each items as st (st.uuid)}
			{@const isFav = favoriteIds.has(st.uuid)}
			{@const isCurrent = player.track?.videoId === `radio:${st.uuid}`}
			<div class="flex items-center gap-3 py-2.5">
				<button
					type="button"
					onclick={() => player.playRadioStation(st)}
					class="ot-press flex min-w-0 flex-1 items-center gap-3 text-left"
				>
					<div class="relative grid size-12 flex-none place-items-center overflow-hidden rounded-artwork-sm bg-quinary">
						{#if st.favicon}
							<img src={st.favicon} alt="" class="size-full object-cover" referrerpolicy="no-referrer" loading="lazy" />
						{:else}
							<Radio size={20} class="text-secondary" />
						{/if}
						{#if isCurrent}
							<span class="absolute inset-0 grid place-items-center bg-black/50 text-white">
								<Play size={16} fill="currentColor" />
							</span>
						{/if}
					</div>
					<div class="min-w-0 flex-1">
						<p class="truncate type-body-emphasized {isCurrent ? 'text-key' : 'text-primary'}">{st.name}</p>
						<p class="truncate type-callout text-secondary">{stationMeta(st) || 'Live radio'}</p>
					</div>
				</button>
				<button
					type="button"
					aria-label={isFav ? `Remove ${st.name} from favorites` : `Favorite ${st.name}`}
					aria-pressed={isFav}
					onclick={() => void toggleFav(st)}
					class="ot-press grid size-9 flex-none place-items-center rounded-full hover:bg-quinary {isFav ? 'text-key' : 'text-tertiary'}"
				>
					<Heart size={17} fill={isFav ? 'currentColor' : 'none'} />
				</button>
			</div>
		{/each}
	</div>
{/snippet}

{#if filtering}
	{#if searching}
		<ListSkeleton variant="tracks" label="Searching stations" />
	{:else if error}
		<PageState title="Search failed" detail={error} onretry={() => void runFilter()} />
	{:else if results.length === 0}
		<PageState title="No stations found" detail="Try another station name, genre, or country." />
	{:else}
		<section class="mx-(--body-gutter) pt-6 pb-8">
			<h2 class="mb-2 type-title-2-emphasized">Stations</h2>
			{@render stationList(results)}
		</section>
	{/if}
{:else if loading && popular.length === 0 && favorites.length === 0}
	<ListSkeleton variant="tracks" label="Loading Radio" />
{:else if error && popular.length === 0 && favorites.length === 0}
	<PageState title="Couldn’t load Radio" detail={error} onretry={() => void loadInitial()} />
{:else}
	{#if favorites.length > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-2 type-title-2-emphasized">Favorites</h2>
			{@render stationList(favorites)}
		</section>
	{/if}

	{#if recents.length > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-2 type-title-2-emphasized">Recently played</h2>
			{@render stationList(recents.slice(0, 8))}
		</section>
	{/if}

	{#if popular.length > 0}
		<section class="mx-(--body-gutter) pt-6 pb-8">
			<h2 class="mb-2 type-title-2-emphasized">Popular stations</h2>
			{@render stationList(popular)}
		</section>
	{/if}
{/if}
