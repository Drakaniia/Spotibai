<script lang="ts" module>
	import type { SearchResults } from '$lib/ipc';
	let cachedQuery = '';
	let cachedResults: SearchResults | null = null;
</script>

<script lang="ts">
	import Clock from '@lucide/svelte/icons/clock';
	import Mic from '@lucide/svelte/icons/mic';
	import SearchIcon from '@lucide/svelte/icons/search';
	import { page } from '$app/state';
	import X from '@lucide/svelte/icons/x';
	import Artwork from '$lib/components/Artwork.svelte';
	import MoreButton from '$lib/components/music/MoreButton.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import {
		api,
		artistLine,
		itemHref,
		trackFromMusicItem,
		type MusicItem,
		type Shelf,
		type Suggestions
	} from '$lib/ipc';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { player } from '$lib/state/player.svelte';

	let query = $state(cachedQuery);
	let recent = $state<string[]>([]);
	let suggestions = $state<Suggestions>({ queries: [], items: [] });
	let results = $state<SearchResults | null>(cachedResults);
	let loading = $state(false);
	let error = $state<string | null>(null);

	let debounceTimer: ReturnType<typeof setTimeout> | undefined;

	$effect(() => {
		void api
			.getRecentSearches()
			.then((r) => (recent = r))
			.catch(() => {});
	});

	function onInput() {
		clearTimeout(debounceTimer);
		const q = query.trim();
		if (!q) {
			results = null;
			cachedQuery = '';
			cachedResults = null;
			suggestions = { queries: [], items: [] };
			error = null;
			return;
		}
		debounceTimer = setTimeout(() => {
			void api
				.searchSuggestions(q)
				.then((s) => {
					if (query.trim() === q && !results) suggestions = s;
				})
				.catch(() => {});
		}, 200);
	}

	async function runSearch(term?: string) {
		const q = (term ?? query).trim();
		if (!q) return;
		query = q;
		clearTimeout(debounceTimer);
		loading = true;
		error = null;
		try {
			const [res, rec] = await Promise.all([
				api.searchCatalog(q),
				api.addRecentSearch(q).catch(() => recent)
			]);
			results = res;
			cachedQuery = q;
			cachedResults = res;
			recent = rec;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	// The desktop top bar navigates here with ?q=.
	$effect(() => {
		const q = page.url.searchParams.get('q')?.trim();
		if (q && q !== cachedQuery) void runSearch(q);
	});

	async function removeRecent(item: string) {
		try {
			recent = await api.removeRecentSearch(item);
		} catch {
			recent = recent.filter((r) => r !== item);
		}
	}

	async function clearRecent() {
		try {
			await api.clearRecentSearches();
		} catch {}
		recent = [];
	}

	function playSong(item: MusicItem, pool: MusicItem[]) {
		const tracks = pool.map(trackFromMusicItem);
		const href = query.trim() ? `/search?q=${encodeURIComponent(query.trim())}` : '/search';
		player.play(trackFromMusicItem(item), tracks, `Search: ${query}`, href);
	}

	const KIND_LABEL: Record<string, string> = { song: 'Song', video: 'Video', album: 'Album', playlist: 'Playlist', artist: 'Artist', podcast: 'Podcast', episode: 'Episode' };

	/** Results grouped by kind, as shelves in Apple's order. */
	const shelves = $derived.by((): Shelf[] => {
		if (!results) return [];
		const shelf = (title: string, items: MusicItem[], layout: Shelf['layout']): Shelf | null =>
			items.length ? { title, strapline: null, layout, items, seeAll: null } : null;
		return [
			shelf('Songs', results.songs, 'tracks'),
			shelf('Playlists', results.playlists, 'square'),
			shelf('Albums', results.albums, 'square'),
			shelf('Artists', results.artists, 'circle'),
			shelf('Videos', results.videos, 'video')
		].filter((x): x is Shelf => !!x);
	});

	function clearQuery() {
		query = '';
		results = null;
		cachedQuery = '';
		cachedResults = null;
		suggestions = { queries: [], items: [] };
	}

	const supportsMenu = (item: MusicItem) =>
		item.kind === 'song' ||
		item.kind === 'video' ||
		item.kind === 'album' ||
		item.kind === 'playlist' ||
		item.kind === 'artist';

	function openItemMenu(item: MusicItem, key: string, e: MouseEvent) {
		if (!supportsMenu(item)) return;
		if (contextMenu.isOpen(key) && e.type !== 'contextmenu') {
			contextMenu.close();
			return;
		}
		contextMenu.openItem(item, e, key);
	}

	const top =
		'grid min-h-[96px] w-full grid-cols-[72px_minmax(0,1fr)] items-center gap-x-3.5 rounded-[12px] bg-quinary px-3 py-3 pr-11 text-left active:bg-quaternary';
	const row = 'flex w-full items-center gap-3 rounded-[10px] px-2 py-2 text-left active:bg-quinary';
</script>

<!-- The sticky bar holding the field; its glass sits on a layer behind it so what's inside blurs the page. -->
<div class="sticky top-0 z-10 md:hidden px-(--body-gutter) pt-3 pb-3 before:absolute before:inset-0 before:-z-1 before:bg-header-material before:[backdrop-filter:saturate(180%)_blur(20px)]">
	<form
		class="relative flex items-center"
		role="search"
		onsubmit={(e) => {
			e.preventDefault();
			void runSearch();
		}}
	>
		<SearchIcon size={16} strokeWidth={2.4} class="pointer-events-none absolute left-3 text-secondary" aria-hidden="true" />
		<!-- svelte-ignore a11y_autofocus -->
		<input
			id="catalog-search"
			type="search"
			enterkeyhint="search"
			autofocus={!results}
			bind:value={query}
			oninput={onInput}
			placeholder="Artists, Songs, Albums and More"
			aria-label="Search"
			class="h-11 w-full rounded-pill border border-search-border bg-page pr-18 pl-9 type-body text-primary placeholder:text-tertiary [&::-webkit-search-cancel-button]:hidden"
		/>
		{#if query}
			<button type="button" aria-label="Clear search" class="absolute right-10 grid size-5 place-items-center after:absolute after:-inset-2.5 after:content-[''] rounded-full bg-tertiary text-page" onclick={clearQuery}>
				<X size={12} strokeWidth={3} />
			</button>
		{/if}
		<a
			href="/recognize?listen=1"
			aria-label="Recognize song"
			class="absolute right-2 grid size-7 place-items-center rounded-full text-secondary active:bg-quinary hover:text-primary"
		>
			<Mic size={17} />
		</a>
	</form>
</div>

{#if loading}
	<ListSkeleton variant="tracks" count={8} label="Searching" />
{:else if error}
	<PageState title="Search failed" detail={error} onretry={() => void runSearch()} />
{:else if results}
	{#if !results.top.length && !shelves.length}
		<PageState title="No Results" detail="Try a new search for something other than “{query}”." />
	{/if}
	{#if results.top.length > 0}
		<section aria-label="Top Results">
			<h2 class="mx-(--body-gutter) mt-3 type-title-2-emphasized">Top Results</h2>
			<div class="mx-(--body-gutter) mt-3 mb-2 grid grid-cols-[minmax(0,1fr)] gap-2 sm:grid-cols-2">
				{#each results.top as item (item.id)}
					{@const href = itemHref(item)}
					{@const key = `search-top:${item.kind}:${item.id}`}
					{@const hasMenu = supportsMenu(item)}
					{#snippet body()}
						<div class="w-[72px]">
							<Artwork src={item.thumbnail} width={72} radius={item.kind === 'artist' ? '50%' : 'var(--radius-artwork-small)'} />
						</div>
						<div class="flex min-w-0 flex-col gap-0.5">
							<span class="line-clamp-2 type-title-3">{item.title}</span>
							<span class="truncate type-callout text-secondary">
								{[KIND_LABEL[item.kind], item.kind === 'artist' ? null : artistLine(item.artists, item.subtitle)].filter(Boolean).join(' · ')}
							</span>
						</div>
					{/snippet}
					<div
						class="group/top relative"
						role="group"
						oncontextmenu={(e) => {
							if (!hasMenu) return;
							e.preventDefault();
							openItemMenu(item, key, e);
						}}
					>
						{#if href}
							<a {href} class={top}>{@render body()}</a>
						{:else}
							<button class={top} onclick={() => playSong(item, [item])}>{@render body()}</button>
						{/if}
						{#if hasMenu}
							<MoreButton
								label="More options for {item.title}"
								open={contextMenu.isOpen(key)}
								class="absolute top-1/2 right-2 -translate-y-1/2 group-hover/top:opacity-100 group-has-focus-visible/top:opacity-100"
								onclick={(e) => openItemMenu(item, key, e)}
							/>
						{/if}
					</div>
				{/each}
			</div>
		</section>
	{/if}
	{#each shelves as shelf (shelf.title)}
		<ShelfRow {shelf} singleTrack />
	{/each}
{:else if query.trim() && (suggestions.queries.length > 0 || suggestions.items.length > 0)}
	<ul class="mx-(--body-gutter) mt-1">
		{#each suggestions.queries as sug (sug.text)}
			<li>
				<button class="{row} type-body" onclick={() => void runSearch(sug.text)}>
					<SearchIcon size={16} class="flex-none text-tertiary" />
					<span class="truncate">{sug.text}</span>
				</button>
			</li>
		{/each}
		{#each suggestions.items as item (item.id)}
			{@const href = itemHref(item)}
			{@const key = `search-sug:${item.kind}:${item.id}`}
			{@const hasMenu = supportsMenu(item)}
			{#snippet body()}
				<div class="w-10 flex-none">
					<Artwork src={item.thumbnail} width={40} radius={item.kind === 'artist' ? '50%' : 'var(--radius-artwork-small)'} />
				</div>
				<div class="flex min-w-0 flex-col">
					<span class="truncate type-body">{item.title}</span>
					<span class="truncate type-callout text-secondary">{[KIND_LABEL[item.kind], artistLine(item.artists, item.subtitle)].filter(Boolean).join(' · ')}</span>
				</div>
			{/snippet}
			<li
				class="group/sug flex items-center"
				oncontextmenu={(e) => {
					if (!hasMenu) return;
					e.preventDefault();
					openItemMenu(item, key, e);
				}}
			>
				{#if href}
					<a {href} class="{row} flex-1 min-w-0">{@render body()}</a>
				{:else}
					<button class="{row} flex-1 min-w-0" onclick={() => playSong(item, [item])}>{@render body()}</button>
				{/if}
				{#if hasMenu}
					<MoreButton
						label="More options for {item.title}"
						open={contextMenu.isOpen(key)}
						class="group-hover/sug:opacity-100 group-has-focus-visible/sug:opacity-100"
						onclick={(e) => openItemMenu(item, key, e)}
					/>
				{/if}
			</li>
		{/each}
	</ul>
{:else if recent.length > 0}
	<section class="mx-(--body-gutter) mt-4" aria-label="Recent searches">
		<div class="mb-1 flex items-center justify-between px-2">
			<h2 class="type-title-2-emphasized">Recent</h2>
			<button class="type-body text-key active:opacity-75" onclick={() => void clearRecent()}>Clear</button>
		</div>
		<ul>
			{#each recent as item (item)}
				<li class="flex items-center">
					<button class="{row} flex-1 type-body" onclick={() => void runSearch(item)}>
						<Clock size={16} class="flex-none text-tertiary" />
						<span class="truncate">{item}</span>
					</button>
					<button class="grid size-10 flex-none place-items-center rounded-full text-tertiary active:bg-quinary" aria-label="Remove {item}" onclick={() => void removeRecent(item)}>
						<X size={16} />
					</button>
				</li>
			{/each}
		</ul>
	</section>
{:else}
	<PageState title="Search YouTube Music" detail="Find songs, albums, artists and playlists." />
{/if}
