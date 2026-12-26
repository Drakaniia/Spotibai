<script lang="ts">
	import ListMusic from '@lucide/svelte/icons/list-music';
	import Search from '@lucide/svelte/icons/search';
	import MarkRefresh from '$lib/components/MarkRefresh.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import ProfileMenu from '$lib/components/shell/ProfileMenu.svelte';
	import { cacheDelete, cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, type HomeChip, type Shelf } from '$lib/ipc';
	import { artistShelf } from '$lib/features/onboarding/artists';
	import { auth } from '$lib/state/auth.svelte';
	import { region } from '$lib/state/region.svelte';

	interface HomeCache {
		chips?: HomeChip[];
		shelves: Shelf[];
		continuation: string | null;
		signedIn: boolean;
	}

	const initialFeed = cacheGet<HomeCache>('home:feed:v2', { persist: true });
	const initialArtists = cacheGet<Shelf | null>('home:artists', { persist: true });

	let chips = $state<HomeChip[]>(initialFeed?.data.chips ?? []);
	let activeParams = $state<string | null>(null);
	let shelves = $state<Shelf[]>(initialFeed?.data.shelves ?? []);
	let continuation = $state<string | null>(initialFeed?.data.continuation ?? null);
	let loading = $state(!initialFeed);
	let refreshing = $state(false);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);
	let sentinel: HTMLDivElement | undefined = $state();
	let fromArtists = $state<Shelf | null>(initialArtists?.data ?? null);
	let refreshCount = $state(0);

	const hour = new Date().getHours();
	const greeting = hour < 5 ? 'Late night' : hour < 12 ? 'Good morning' : hour < 17 ? 'Good afternoon' : 'Good evening';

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

	// Loads the next shelves before the bottom comes into view.
	$effect(() => {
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

	function refresh() {
		if (refreshing) return;
		refreshCount++;
		cacheDelete('home:feed:v2', { persist: true });
		cacheDelete('home:artists', { persist: true });
		void load(auth.signedIn, { manual: true });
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
					'home:feed:v2',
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

	function selectChip(chip: HomeChip) {
		const nextParams = chip.selected ? null : chip.params;
		activeParams = nextParams;
		chips = chips.map((c) => ({
			...c,
			selected: !chip.selected && c.title === chip.title
		}));
		void load(auth.signedIn, { params: nextParams });
	}

	async function loadMore() {
		if (!continuation || loadingMore) return;
		loadingMore = true;
		try {
			const next = await api.getHomeContinuation(continuation);
			shelves = [...shelves, ...next.shelves];
			continuation = next.continuation;
			cacheSet<HomeCache>(
				'home:feed:v2',
				{ shelves, continuation, signedIn: auth.signedIn },
				{ persist: true }
			);
		} catch {
			continuation = null;
		} finally {
			loadingMore = false;
		}
	}

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		const hit = cacheGet<HomeCache>('home:feed:v2', { persist: true });
		if (!hit || hit.data.signedIn !== signedIn) {
			if (hit && hit.data.signedIn !== signedIn) {
				shelves = [];
				continuation = null;
				cacheDelete('home:feed:v2', { persist: true });
			}
			void load(signedIn);
		} else if (hit.stale) {
			void load(signedIn, { silent: true });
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
	</div>
</MarkRefresh>
