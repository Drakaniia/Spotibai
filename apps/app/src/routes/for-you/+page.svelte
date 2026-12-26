<script lang="ts">
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import MarkRefresh from '$lib/components/MarkRefresh.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import { cacheDelete, cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, type ForYouPage, type HomeChip, type Shelf } from '$lib/ipc';
	import { auth } from '$lib/state/auth.svelte';

	interface ForYouCache {
		page: ForYouPage;
		signedIn: boolean;
	}

	const CACHE_KEY = 'for-you:feed:v1';
	const initial = cacheGet<ForYouCache>(CACHE_KEY, { persist: true });

	let feed = $state<ForYouPage | null>(initial?.data.page ?? null);
	let chips = $state<HomeChip[]>(initial?.data.page.chips ?? []);
	let activeParams = $state<string | null>(null);
	let loading = $state(!initial);
	let filtering = $state(false);
	let refreshing = $state(false);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);
	let sentinel: HTMLDivElement | undefined = $state();

	const hasAnyShelves = $derived(
		!!feed &&
			(feed.recapShelves.length > 0 ||
				feed.mixedShelves.length > 0 ||
				feed.homeShelves.length > 0 ||
				feed.historyShelves.length > 0)
	);

	async function load(
		signedInSnapshot: boolean,
		opts: { silent?: boolean; manual?: boolean; params?: string | null } = {}
	) {
		const nextParams = opts.params === undefined ? activeParams : opts.params;
		if (opts.manual) refreshing = true;
		else if (opts.params !== undefined) filtering = true;
		else if (!opts.silent) loading = true;
		error = null;

		try {
			const page = await api.getForYou(nextParams);
			feed = page;
			if (page.chips.length > 0) {
				chips = page.chips;
			}
			if (!nextParams) {
				cacheSet<ForYouCache>(CACHE_KEY, { page, signedIn: signedInSnapshot }, { persist: true });
			}
		} catch (e) {
			if (!feed) error = String(e);
		} finally {
			loading = false;
			filtering = false;
			refreshing = false;
		}
	}

	function refresh() {
		if (refreshing) return;
		cacheDelete(CACHE_KEY, { persist: true });
		void load(auth.signedIn, { manual: true, params: activeParams });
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
		const token = feed?.continuation;
		if (!token || loadingMore) return;
		loadingMore = true;
		try {
			const next = await api.getHomeContinuation(token);
			if (feed) {
				feed = {
					...feed,
					homeShelves: [...feed.homeShelves, ...next.shelves],
					continuation: next.continuation
				};
			}
		} catch {
			if (feed) feed = { ...feed, continuation: null };
		} finally {
			loadingMore = false;
		}
	}

	$effect(() => {
		const el = sentinel;
		if (!el || !feed?.continuation) return;
		const observer = new IntersectionObserver(
			([entry]) => {
				if (entry?.isIntersecting) void loadMore();
			},
			{ root: document.getElementById('scrollable-page'), rootMargin: '600px' }
		);
		observer.observe(el);
		return () => observer.disconnect();
	});

	$effect(() => {
		if (!auth.loaded) return;
		const signedIn = auth.signedIn;
		const hit = cacheGet<ForYouCache>(CACHE_KEY, { persist: true });
		if (!hit || hit.data.signedIn !== signedIn) {
			if (hit && hit.data.signedIn !== signedIn) {
				feed = null;
				chips = [];
				cacheDelete(CACHE_KEY, { persist: true });
			}
			void load(signedIn);
		} else if (hit.stale) {
			void load(signedIn, { silent: true });
		}
	});
</script>

<MarkRefresh {refreshing} onrefresh={refresh}>
	<PageTitle title="For You" />

	{#if auth.loaded && !auth.signedIn}
		<div class="mx-(--body-gutter) mt-6 rounded-artwork-lg bg-quinary p-6 md:p-8">
			<div class="flex max-w-lg flex-col gap-3">
				<span class="grid size-10 place-items-center rounded-full bg-key/15 text-key">
					<Sparkles size={20} />
				</span>
				<h2 class="type-title-2-emphasized">Your private YouTube Music mixes & Recap</h2>
				<p class="type-body text-secondary">
					Sign in to YouTube Music to see your yearly Recap, My Supermix, My Mixes, mood filters,
					Speed dial, and listening history. Public Home and Explore stay available without signing in.
				</p>
				<div class="pt-1">
					<a
						href="/login"
						class="ot-press inline-flex items-center rounded-full bg-key px-5 py-2.5 type-body-emphasized text-white"
					>
						Sign in to YouTube Music
					</a>
				</div>
			</div>
		</div>
	{:else if loading && !feed}
		<div class="pt-4">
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
		</div>
	{:else if error && !hasAnyShelves}
		<PageState title="Couldn’t load For You" detail={error} onretry={() => void load(auth.signedIn)} />
	{:else if feed}
		{#if chips.length > 0}
			<div
				class="flex gap-2 overflow-x-auto px-(--body-gutter) pt-3 pb-1 no-scrollbar"
				role="group"
				aria-label="Mood and activity filters"
			>
				{#each chips as chip (chip.title)}
					<button
						type="button"
						disabled={filtering}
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

		{#if filtering}
			<div class="px-(--body-gutter) pt-4">
				<PageState loading />
			</div>
		{:else if !hasAnyShelves}
			<PageState
				title="Nothing personalized yet"
				detail="Listen to a few tracks on YouTube Music or pull down to refresh."
				onretry={() => void load(auth.signedIn, { manual: true })}
			/>
		{:else}
			{#each feed.recapShelves as shelf, i (`recap-${shelf.title}-${i}`)}
				<ShelfRow {shelf} />
			{/each}

			{#each feed.mixedShelves as shelf, i (`mixed-${shelf.title}-${i}`)}
				<ShelfRow {shelf} />
			{/each}

			{#each feed.homeShelves as shelf, i (`home-${shelf.title}-${i}`)}
				<ShelfRow {shelf} />
			{/each}

			{#each feed.historyShelves as shelf, i (`history-${shelf.title}-${i}`)}
				<ShelfRow {shelf} singleTrack />
			{/each}

			{#if feed.continuation}
				<div bind:this={sentinel}></div>
				{#if loadingMore}<PageState loading />{/if}
			{/if}
		{/if}
	{/if}
</MarkRefresh>
