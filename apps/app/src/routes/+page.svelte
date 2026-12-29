<script lang="ts" module>
	import type { ForYouPage, HomeChip, Shelf } from '$lib/ipc';
	type Tab = 'for-you' | 'home';
	interface HomeViewState {
		tab: Tab;
		userPickedTab: boolean;
		signedIn: boolean | null;
		chips: HomeChip[];
		activeParams: string | null;
		shelves: Shelf[];
		continuation: string | null;
		forYou: ForYouPage | null;
		forYouChips: HomeChip[];
		forYouParams: string | null;
	}
	let savedView: HomeViewState | null = null;
</script>

<script lang="ts">
	import ListMusic from '@lucide/svelte/icons/list-music';
	import Search from '@lucide/svelte/icons/search';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import MarkRefresh from '$lib/components/MarkRefresh.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import ProfileMenu from '$lib/components/shell/ProfileMenu.svelte';
	import { cacheDelete, cacheGet, cacheSet } from '$lib/platform/cache';
	import { api } from '$lib/ipc';
	import { artistShelf } from '$lib/features/onboarding/artists';
	import { auth } from '$lib/state/auth.svelte';
	import { region } from '$lib/state/region.svelte';

	interface HomeCache {
		chips?: HomeChip[];
		shelves: Shelf[];
		continuation: string | null;
		signedIn: boolean;
	}

	interface ForYouCache {
		page: ForYouPage;
		signedIn: boolean;
	}

	const FOR_YOU_KEY = 'for-you:feed:v1';
	const HOME_KEY = 'home:feed:v2';

	const initialFeed = cacheGet<HomeCache>(HOME_KEY, { persist: true });
	const initialForYou = cacheGet<ForYouCache>(FOR_YOU_KEY, { persist: true });
	const initialArtists = cacheGet<Shelf | null>('home:artists', { persist: true });

	// Default to For You when signed in, fall back to public Home when signed out.
	let tab = $state<Tab>(savedView?.tab ?? (initialForYou?.data.signedIn ? 'for-you' : 'home'));
	let userPickedTab = $state(savedView?.userPickedTab ?? false);

	// Home state
	let chips = $state<HomeChip[]>(savedView?.chips ?? initialFeed?.data.chips ?? []);
	let activeParams = $state<string | null>(savedView?.activeParams ?? null);
	let shelves = $state<Shelf[]>(savedView?.shelves ?? initialFeed?.data.shelves ?? []);
	let continuation = $state<string | null>(savedView?.continuation ?? initialFeed?.data.continuation ?? null);
	let loading = $state(!savedView && !initialFeed);
	let refreshing = $state(false);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);
	let sentinel: HTMLDivElement | undefined = $state();
	let fromArtists = $state<Shelf | null>(initialArtists?.data ?? null);
	let refreshCount = $state(0);

	// For You state
	let forYou = $state<ForYouPage | null>(savedView?.forYou ?? initialForYou?.data.page ?? null);
	let forYouChips = $state<HomeChip[]>(savedView?.forYouChips ?? initialForYou?.data.page.chips ?? []);
	let forYouParams = $state<string | null>(savedView?.forYouParams ?? null);
	let forYouLoading = $state(!savedView?.forYou && !initialForYou);
	let forYouFiltering = $state(false);
	let forYouLoadingMore = $state(false);
	let forYouError = $state<string | null>(null);
	let forYouSentinel: HTMLDivElement | undefined = $state();

	$effect(() => {
		savedView = {
			tab,
			userPickedTab,
			signedIn: auth.loaded ? auth.signedIn : (savedView?.signedIn ?? null),
			chips,
			activeParams,
			shelves,
			continuation,
			forYou,
			forYouChips,
			forYouParams
		};
	});

	const hasForYouShelves = $derived(
		!!forYou &&
			(forYou.recapShelves.length > 0 ||
				forYou.mixedShelves.length > 0 ||
				forYou.homeShelves.length > 0 ||
				forYou.historyShelves.length > 0)
	);

	const hour = new Date().getHours();
	const greeting = hour < 5 ? 'Late night' : hour < 12 ? 'Good morning' : hour < 17 ? 'Good afternoon' : 'Good evening';

	$effect(() => {
		if (!auth.loaded || userPickedTab) return;
		tab = auth.signedIn ? 'for-you' : 'home';
	});

	function selectTab(next: Tab) {
		userPickedTab = true;
		tab = next;
	}

	$effect(() => {
		const force = refreshCount > 0;
		const hit = force ? null : cacheGet<Shelf | null>('home:artists', { persist: true });
		if (hit && !hit.stale) {
			fromArtists = hit.data;
			return;
		}
		let active = true;
		void api.getOnboarding().then(async ({ artists }) => {
			if (!active) return;
			if (!artists.length) {
				fromArtists = null;
				cacheSet('home:artists', null, { persist: true });
				return;
			}
			if (!fromArtists) fromArtists = artistShelf(artists, []);
			const tracks = await Promise.all(artists.map(({ id }) =>
				api.getArtist(id).then((artist) => artist.topSongs).catch(() => [])
			));
			if (!active) return;
			const built = artistShelf(artists, tracks);
			fromArtists = built;
			cacheSet('home:artists', built, { persist: true });
		}).catch(() => {});
		return () => { active = false; };
	});

	// What everyone is playing in the user's region, not just their taste. Cached per region.
	let charts = $state<Shelf[]>([]);
	$effect(() => {
		const code = region.code;
		const name = region.name;
		const key = `home:charts:v2:${code}`;
		const hit = refreshCount > 0 ? null : cacheGet<Shelf[]>(key, { persist: true });
		charts = hit?.data ?? [];
		if (hit && !hit.stale) return;
		let active = true;
		void api.getCharts(code, name).then((built) => {
			if (!active || !built.length) return;
			charts = built;
			cacheSet(key, built, { persist: true });
		}).catch(() => {});
		return () => { active = false; };
	});

	// Home infinite scroll
	$effect(() => {
		if (tab !== 'home') return;
		const el = sentinel;
		if (!el || !continuation) return;
		const observer = new IntersectionObserver(
			([entry]) => {
				if (entry?.isIntersecting) void loadMore();
			},
			{ root: document.getElementById('scrollable-page'), rootMargin: '600px' }
		);
		observer.observe(el);
		return () => observer.disconnect();
	});

	// For You infinite scroll
	$effect(() => {
		if (tab !== 'for-you') return;
		const el = forYouSentinel;
		if (!el || !forYou?.continuation) return;
		const observer = new IntersectionObserver(
			([entry]) => {
				if (entry?.isIntersecting) void loadMoreForYou();
			},
			{ root: document.getElementById('scrollable-page'), rootMargin: '600px' }
		);
		observer.observe(el);
		return () => observer.disconnect();
	});

	function refresh() {
		if (refreshing) return;
		refreshCount++;
		if (tab === 'for-you') {
			cacheDelete(FOR_YOU_KEY, { persist: true });
			void loadForYou(auth.signedIn, { manual: true, params: forYouParams });
		} else {
			cacheDelete(HOME_KEY, { persist: true });
			cacheDelete('home:artists', { persist: true });
			void load(auth.signedIn, { manual: true });
		}
	}

	async function load(signedInSnapshot: boolean, opts: { silent?: boolean; manual?: boolean; params?: string | null } = {}) {
		const nextParams = opts.params === undefined ? activeParams : opts.params;
		if (opts.manual) refreshing = true;
		else if (!opts.silent) loading = true;
		error = null;
		try {
			const page = await api.getHome(nextParams);
			shelves = page.shelves;
			continuation = page.continuation;
			if (page.chips && page.chips.length > 0) {
				chips = page.chips;
			}
			if (!nextParams) {
				cacheSet<HomeCache>(
					HOME_KEY,
					{ chips: page.chips ?? [], shelves: page.shelves, continuation: page.continuation, signedIn: signedInSnapshot },
					{ persist: true }
				);
			}
		} catch (e) {
			if (shelves.length === 0) error = String(e);
		} finally {
			loading = false;
			refreshing = false;
		}
	}

	async function loadForYou(
		signedInSnapshot: boolean,
		opts: { silent?: boolean; manual?: boolean; params?: string | null } = {}
	) {
		const nextParams = opts.params === undefined ? forYouParams : opts.params;
		if (opts.manual) refreshing = true;
		else if (opts.params !== undefined) forYouFiltering = true;
		else if (!opts.silent) forYouLoading = true;
		forYouError = null;
		try {
			const page = await api.getForYou(nextParams);
			forYou = page;
			if (page.chips.length > 0) {
				forYouChips = page.chips;
			}
			if (!nextParams) {
				cacheSet<ForYouCache>(FOR_YOU_KEY, { page, signedIn: signedInSnapshot }, { persist: true });
			}
		} catch (e) {
			if (!forYou) forYouError = String(e);
		} finally {
			forYouLoading = false;
			forYouFiltering = false;
			refreshing = false;
		}
	}

	function selectChip(chip: HomeChip) {
		const nextParams = chip.selected ? null : chip.params;
		activeParams = nextParams;
		chips = chips.map((c) => ({
			...c,
			selected: !chip.selected && c.title === chip.title
		}));
		void load(auth.signedIn, { params: nextParams });
	}

	function selectForYouChip(chip: HomeChip) {
		const nextParams = chip.selected ? null : chip.params;
		forYouParams = nextParams;
		forYouChips = forYouChips.map((c) => ({
			...c,
			selected: !chip.selected && c.title === chip.title
		}));
		void loadForYou(auth.signedIn, { params: nextParams });
	}

	async function loadMore() {
		if (!continuation || loadingMore) return;
		loadingMore = true;
		try {
			const next = await api.getHomeContinuation(continuation);
			shelves = [...shelves, ...next.shelves];
			continuation = next.continuation;
			cacheSet<HomeCache>(
				HOME_KEY,
				{ shelves, continuation, signedIn: auth.signedIn },
				{ persist: true }
			);
		} catch {
			continuation = null;
		} finally {
			loadingMore = false;
		}
	}

	async function loadMoreForYou() {
		const token = forYou?.continuation;
		if (!token || forYouLoadingMore) return;
		forYouLoadingMore = true;
		try {
			const next = await api.getHomeContinuation(token);
			if (forYou) {
				forYou = {
					...forYou,
					homeShelves: [...forYou.homeShelves, ...next.shelves],
					continuation: next.continuation
				};
			}
		} catch {
			if (forYou) forYou = { ...forYou, continuation: null };
		} finally {
			forYouLoadingMore = false;
		}
	}

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		const hit = cacheGet<HomeCache>(HOME_KEY, { persist: true });
		if (!hit || hit.data.signedIn !== signedIn) {
			if (hit && hit.data.signedIn !== signedIn) {
				shelves = [];
				continuation = null;
				activeParams = null;
				cacheDelete(HOME_KEY, { persist: true });
			}
			void load(signedIn);
		} else if (hit.stale && !activeParams) {
			void load(signedIn, { silent: true });
		}
	});

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		const hit = cacheGet<ForYouCache>(FOR_YOU_KEY, { persist: true });
		if (!hit || hit.data.signedIn !== signedIn) {
			if (hit && hit.data.signedIn !== signedIn) {
				forYou = null;
				forYouChips = [];
				forYouParams = null;
				cacheDelete(FOR_YOU_KEY, { persist: true });
			}
			void loadForYou(signedIn);
		} else if (hit.stale && !forYouParams) {
			void loadForYou(signedIn, { silent: true });
		}
	});
</script>

<MarkRefresh {refreshing} onrefresh={refresh}>
	<div class="ot-home">
		<!-- The accent glow behind the top of the page (dark mode). -->
		<div class="ot-home-glow" aria-hidden="true"><i></i><i></i><i></i></div>
		<header class="ot-home-heading">
			<div>
				<p>{greeting}</p>
				<h1>What's playing?</h1>
			</div>
			<div>
				<ProfileMenu size={40} align="right" />
			</div>
		</header>
		<div class="ot-home-links">
			<a href="/search"><Search size={18} />Search</a>
			<a href="/library"><ListMusic size={18} />Your library</a>
		</div>

		<div class="mx-(--body-gutter) mt-3 mb-1">
			<div class="ot-segmented" role="radiogroup" aria-label="Home feed">
				<button type="button" role="radio" aria-checked={tab === 'for-you'} onclick={() => selectTab('for-you')}>
					For You
				</button>
				<button type="button" role="radio" aria-checked={tab === 'home'} onclick={() => selectTab('home')}>
					Home
				</button>
			</div>
		</div>

		{#if tab === 'for-you'}
			{#if auth.loaded && !auth.signedIn}
				<div class="mx-(--body-gutter) mt-4 rounded-artwork-lg bg-quinary p-6 md:p-8">
					<div class="flex max-w-lg flex-col gap-3">
						<span class="grid size-10 place-items-center rounded-full bg-key/15 text-key">
							<Sparkles size={20} />
						</span>
						<h2 class="type-title-2-emphasized">Your private YouTube Music mixes & Recap</h2>
						<p class="type-body text-secondary">
							Sign in to YouTube Music to see your yearly Recap, My Supermix, My Mixes, mood filters,
							Speed dial, and listening history. Public Home and Explore stay available without signing in.
						</p>
						<div class="flex flex-wrap gap-2 pt-1">
							<a
								href="/login"
								class="ot-press inline-flex items-center rounded-full bg-key px-5 py-2.5 type-body-emphasized text-white"
							>
								Sign in to YouTube Music
							</a>
							<button
								type="button"
								onclick={() => selectTab('home')}
								class="ot-press inline-flex items-center rounded-full bg-quaternary px-5 py-2.5 type-body-emphasized text-primary"
							>
								Browse public Home
							</button>
						</div>
					</div>
				</div>
			{:else if forYouLoading && !forYou}
				{#each [0, 1, 2] as n (n)}
					<section class="pt-7" aria-hidden="true">
						<div class="mx-(--body-gutter) mb-3.5 h-[22px] w-44 animate-shimmer rounded-md bg-quinary"></div>
						<div class="flex gap-2.5 overflow-hidden px-(--body-gutter)">
							{#each [0, 1, 2, 3] as c (c)}
								<div class="w-[144px] shrink-0">
									<div class="aspect-square animate-shimmer rounded-artwork-md bg-quinary"></div>
									<div class="mt-2 h-3.5 w-24 animate-shimmer rounded-sm bg-quinary"></div>
								</div>
							{/each}
						</div>
					</section>
				{/each}
			{:else if forYouError && !hasForYouShelves}
				<PageState title="Couldn’t load For You" detail={forYouError} onretry={() => void loadForYou(auth.signedIn)} />
			{:else if forYou}
				{#if forYouChips.length > 0}
					<div
						class="flex gap-2 overflow-x-auto px-(--body-gutter) pt-3 pb-1 no-scrollbar"
						role="group"
						aria-label="Mood and activity filters"
					>
						{#each forYouChips as chip (chip.title)}
							<button
								type="button"
								disabled={forYouFiltering}
								onclick={() => selectForYouChip(chip)}
								aria-pressed={chip.selected}
								class="ot-press shrink-0 rounded-full px-3.5 py-1.5 type-callout transition-colors {chip.selected
									? 'bg-primary text-pageBG font-semibold'
									: 'bg-quinary text-primary hover:bg-quaternary'}"
							>
								{chip.title}
							</button>
						{/each}
					</div>
				{/if}

				{#if forYouFiltering}
					<div class="px-(--body-gutter) pt-4">
						<PageState loading />
					</div>
				{:else if !hasForYouShelves}
					<PageState
						title="Nothing personalized yet"
						detail="Listen to a few tracks on YouTube Music or pull down to refresh."
						onretry={() => void loadForYou(auth.signedIn, { manual: true })}
					/>
				{:else}
					{#each forYou.recapShelves as shelf, i (`recap-${shelf.title}-${i}`)}
						<ShelfRow {shelf} />
					{/each}

					{#each forYou.mixedShelves as shelf, i (`mixed-${shelf.title}-${i}`)}
						<ShelfRow {shelf} />
					{/each}

					{#each forYou.homeShelves as shelf, i (`home-${shelf.title}-${i}`)}
						<ShelfRow {shelf} />
					{/each}

					{#each forYou.historyShelves as shelf, i (`history-${shelf.title}-${i}`)}
						<ShelfRow {shelf} singleTrack />
					{/each}

					{#if forYou.continuation}
						<div bind:this={forYouSentinel}></div>
						{#if forYouLoadingMore}<PageState loading />{/if}
					{/if}
				{/if}
			{/if}
		{:else}
			{#if chips.length > 0}
				<div
					class="flex gap-2 overflow-x-auto px-(--body-gutter) pt-3 pb-1 no-scrollbar"
					role="group"
					aria-label="Mood and activity filters"
				>
					{#each chips as chip (chip.title)}
						<button
							type="button"
							onclick={() => selectChip(chip)}
							aria-pressed={chip.selected}
							class="ot-press shrink-0 rounded-full px-3.5 py-1.5 type-callout transition-colors {chip.selected
								? 'bg-primary text-pageBG font-semibold'
								: 'bg-quinary text-primary hover:bg-quaternary'}"
						>
							{chip.title}
						</button>
					{/each}
				</div>
			{/if}

			{#if fromArtists}<ShelfRow shelf={fromArtists} />{/if}

			{#each charts as shelf, i (`${shelf.title}-${i}`)}
				<ShelfRow {shelf} />
			{/each}

			{#if loading && shelves.length === 0}
				<!-- Skeleton shelves while the feed loads. -->
				{#each [0, 1, 2] as n (n)}
					<section class="pt-9" aria-hidden="true">
						<div class="mx-(--body-gutter) mb-3.5 h-[22px] w-40 animate-shimmer rounded-md bg-quinary"></div>
						<div class="flex gap-2.5 overflow-hidden px-(--body-gutter)">
							{#each [0, 1, 2, 3] as c (c)}
								<div class="w-[144px] shrink-0">
									<div class="aspect-square animate-shimmer rounded-artwork-md bg-quinary"></div>
									<div class="mt-2 h-3.5 w-24 animate-shimmer rounded-sm bg-quinary"></div>
								</div>
							{/each}
						</div>
					</section>
				{/each}
			{:else if error && shelves.length === 0}
				<PageState title="Couldn’t load Home" detail={error} onretry={() => void load(auth.signedIn)} />
			{:else}
				{#each shelves as shelf, i (`${shelf.title}-${i}`)}
					<ShelfRow {shelf} />
				{/each}
				{#if continuation}
					<div bind:this={sentinel}></div>
					{#if loadingMore}<PageState loading />{/if}
				{/if}
			{/if}
		{/if}
	</div>
</MarkRefresh>
