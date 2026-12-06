<!-- Layout from OpenTune (GPL-3.0): web/app/src/pages/HomePage.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts" module>
	import type { Shelf } from '$lib/ipc';
	// Cache across tab switches so navigating back to Home is instant; invalidated on auth changes.
	let cachedShelves: Shelf[] = [];
	let cachedContinuation: string | null = null;
	let cachedSignedIn: boolean | null = null;
</script>

<script lang="ts">
	import ListMusic from '@lucide/svelte/icons/list-music';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Search from '@lucide/svelte/icons/search';
	import PageState from '$lib/components/music/PageState.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { api } from '$lib/ipc';
	import { artistShelf } from '$lib/onboarding/artists';
	import { auth } from '$lib/state/auth.svelte';

	let shelves = $state<Shelf[]>(cachedShelves);
	let continuation = $state<string | null>(cachedContinuation);
	let loading = $state(cachedShelves.length === 0);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);
	let sentinel: HTMLDivElement | undefined = $state();
	let fromArtists = $state<Shelf | null>(null);
	let refreshCount = $state(0);

	const hour = new Date().getHours();
	const greeting = hour < 5 ? 'Late night' : hour < 12 ? 'Good morning' : hour < 17 ? 'Good afternoon' : 'Good evening';

	$effect(() => {
		void refreshCount;
		let active = true;
		void api.getOnboarding().then(async ({ artists }) => {
			if (!active) return;
			fromArtists = artistShelf(artists, []);
			if (!artists.length) return;
			const tracks = await Promise.all(artists.map(({ id }) =>
				api.getArtist(id).then((artist) => artist.topSongs).catch(() => [])
			));
			if (active) fromArtists = artistShelf(artists, tracks);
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
		refreshCount++;
		cachedShelves = [];
		cachedContinuation = null;
		continuation = null;
		void load(auth.signedIn);
	}

	async function load(signedInSnapshot: boolean) {
		loading = true;
		error = null;
		try {
			const page = await api.getHome();
			shelves = page.shelves;
			continuation = page.continuation;
			cachedShelves = page.shelves;
			cachedContinuation = page.continuation;
			cachedSignedIn = signedInSnapshot;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	async function loadMore() {
		if (!continuation || loadingMore) return;
		loadingMore = true;
		try {
			const next = await api.getHomeContinuation(continuation);
			shelves = [...shelves, ...next.shelves];
			continuation = next.continuation;
			cachedShelves = shelves;
			cachedContinuation = continuation;
		} catch {
			continuation = null;
			cachedContinuation = null;
		} finally {
			loadingMore = false;
		}
	}

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		if (cachedSignedIn !== signedIn || shelves.length === 0) {
			shelves = [];
			continuation = null;
			cachedShelves = [];
			cachedContinuation = null;
			void load(signedIn);
		}
	});
</script>

<div class="ot-home">
	<!-- The accent glow behind the top of the page (dark mode). -->
	<div class="ot-home-glow" aria-hidden="true"><i></i><i></i><i></i></div>
	<header class="ot-home-heading">
		<div>
			<p>{greeting}</p>
			<h1>What's playing?</h1>
		</div>
		<div>
			<button class="ot-circle-button" aria-label="Refresh recommendations" disabled={loading} onclick={refresh}>
				<RefreshCw size={20} class={loading ? 'animate-spin' : ''} />
			</button>
		</div>
	</header>
	<div class="ot-home-links">
		<a href="/search"><Search size={18} />Search</a>
		<a href="/library"><ListMusic size={18} />Your library</a>
	</div>

	{#if fromArtists}<ShelfRow shelf={fromArtists} />{/if}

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
