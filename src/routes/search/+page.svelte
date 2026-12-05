<script lang="ts" module>
	import type { SearchResults } from '$lib/ipc';
	let cachedQuery = '';
	let cachedResults: SearchResults | null = null;
</script>

<script lang="ts">
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import {
		api,
		artistLine,
		itemHref,
		trackFromMusicItem,
		type MusicItem,
		type Suggestions
	} from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	let query = $state(cachedQuery);
	let recent = $state<string[]>([]);
	let suggestions = $state<Suggestions>({ queries: [], items: [] });
	let results = $state<SearchResults | null>(cachedResults);
	let loading = $state(false);
	let error = $state<string | null>(null);
	let filter = $state<'all' | 'songs' | 'albums' | 'artists' | 'playlists'>('all');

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
		filter = 'all';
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
		player.play(trackFromMusicItem(item), tracks, `Search: ${query}`);
	}

	const filterTabs: { id: typeof filter; label: string }[] = [
		{ id: 'all', label: 'All' },
		{ id: 'songs', label: 'Songs' },
		{ id: 'albums', label: 'Albums' },
		{ id: 'artists', label: 'Artists' },
		{ id: 'playlists', label: 'Playlists' }
	];
</script>

<header class="sticky top-0 z-10 flex items-center gap-1 bg-background px-2 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] pb-2">
	<a href="/" aria-label="Back" class="grid size-12 shrink-0 place-items-center rounded-full active:bg-on-surface/10">
		<Icon name="back" />
	</a>
	<form
		class="relative flex flex-1 items-center"
		onsubmit={(e) => {
			e.preventDefault();
			void runSearch();
		}}
	>
		<input
			type="text"
			inputmode="search"
			enterkeyhint="search"
			bind:value={query}
			oninput={onInput}
			placeholder="Search songs, albums, artists"
			aria-label="Search"
			class="h-12 w-full rounded-full bg-surface-container-high pr-12 pl-4 text-body-lg text-on-surface placeholder:text-on-surface-variant focus:outline-none"
		/>
		{#if query}
			<button
				type="button"
				aria-label="Clear search"
				class="absolute right-0 grid size-12 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10"
				onclick={() => {
					query = '';
					results = null;
					cachedQuery = '';
					cachedResults = null;
					suggestions = { queries: [], items: [] };
				}}
			>
				<Icon name="close" size={20} />
			</button>
		{/if}
	</form>
</header>

{#if loading}
	<div class="space-y-3 px-4 pt-4">
		{#each [0, 1, 2, 3, 4] as i (i)}
			<div class="flex items-center gap-3.5 py-1.5">
				<div class="size-13 animate-pulse rounded-sm bg-surface-container-high"></div>
				<div class="flex-1 space-y-2">
					<div class="h-4 w-44 animate-pulse rounded-xs bg-surface-container-high"></div>
					<div class="h-3.5 w-28 animate-pulse rounded-xs bg-surface-container"></div>
				</div>
			</div>
		{/each}
	</div>
{:else if error}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Search failed</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
		<button
			class="mt-4 h-12 rounded-full bg-surface-container-high px-6 text-title-sm"
			onclick={() => void runSearch()}
		>
			Retry
		</button>
	</div>
{:else if results}
	<div class="flex gap-2 overflow-x-auto px-4 pt-1 pb-3 [scrollbar-width:none]">
		{#each filterTabs as tab (tab.id)}
			<button
				class="h-12 shrink-0 rounded-full px-4 text-title-sm transition-colors {filter === tab.id
					? 'bg-on-surface text-background'
					: 'bg-surface-container-high'}"
				aria-pressed={filter === tab.id}
				onclick={() => (filter = tab.id)}
			>
				{tab.label}
			</button>
		{/each}
	</div>

	{#if filter === 'all' && results.top.length > 0}
		<section class="pb-4">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Top results</h2>
			{#each results.top as item (item.id)}
				{@const href = itemHref(item)}
				{#if href}
					<a {href} class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
						<Artwork
							src={item.thumbnail}
							seed={item.id}
							class="size-14 {item.kind === 'artist' ? 'rounded-full' : 'rounded-sm'}"
						/>
						<div class="min-w-0 flex-1">
							<div class="truncate text-body-lg">{item.title}</div>
							<div class="truncate text-body-md text-on-surface-variant">
								{item.subtitle || item.kind}
							</div>
						</div>
					</a>
				{:else}
					<TrackRow
						track={trackFromMusicItem(item)}
						onplay={() => playSong(item, results?.songs ?? [item])}
					/>
				{/if}
			{/each}
		</section>
	{/if}

	{#if (filter === 'all' || filter === 'songs') && results.songs.length > 0}
		<section class="pb-4">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Songs</h2>
			{#each filter === 'all' ? results.songs.slice(0, 6) : results.songs as song (song.id)}
				<TrackRow
					track={trackFromMusicItem(song)}
					onplay={() => playSong(song, results?.songs ?? [song])}
				/>
			{/each}
		</section>
	{/if}

	{#if (filter === 'all' || filter === 'albums') && results.albums.length > 0}
		<section class="pb-4">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Albums</h2>
			{#each filter === 'all' ? results.albums.slice(0, 5) : results.albums as item (item.id)}
				<a href="/album/{encodeURIComponent(item.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={item.thumbnail} seed={item.id} class="size-14 rounded-sm" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{item.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">
							{item.subtitle || artistLine(item.artists)}
						</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}

	{#if (filter === 'all' || filter === 'artists') && results.artists.length > 0}
		<section class="pb-4">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Artists</h2>
			{#each filter === 'all' ? results.artists.slice(0, 5) : results.artists as item (item.id)}
				<a href="/artist/{encodeURIComponent(item.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={item.thumbnail} seed={item.id} class="size-14 rounded-full" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{item.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">{item.subtitle || 'Artist'}</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}

	{#if (filter === 'all' || filter === 'playlists') && results.playlists.length > 0}
		<section class="pb-4">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Playlists</h2>
			{#each filter === 'all' ? results.playlists.slice(0, 5) : results.playlists as item (item.id)}
				<a href="/playlist/{encodeURIComponent(item.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={item.thumbnail} seed={item.id} class="size-14 rounded-sm" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{item.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">{item.subtitle || 'Playlist'}</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}
{:else if query.trim() && (suggestions.queries.length > 0 || suggestions.items.length > 0)}
	<ul class="px-2 pt-1">
		{#each suggestions.queries as sug (sug.text)}
			<li>
				<button
					class="flex h-12 w-full items-center gap-3.5 rounded-sm px-3 text-left active:bg-on-surface/10"
					onclick={() => void runSearch(sug.text)}
				>
					<Icon name="search" size={20} />
					<span class="truncate text-body-lg">
						<span class="font-semibold text-on-surface">{sug.typed}</span><span class="text-on-surface-variant">{sug.rest || (sug.typed ? '' : sug.text)}</span>
					</span>
				</button>
			</li>
		{/each}
		{#each suggestions.items as item (item.id)}
			{@const href = itemHref(item)}
			<li>
				{#if href}
					<a {href} class="flex items-center gap-3.5 rounded-sm px-3 py-2 active:bg-on-surface/10">
						<Artwork
							src={item.thumbnail}
							seed={item.id}
							class="size-11 {item.kind === 'artist' ? 'rounded-full' : 'rounded-sm'}"
						/>
						<div class="min-w-0 flex-1">
							<div class="truncate text-body-md">{item.title}</div>
							<div class="truncate text-body-sm text-on-surface-variant">{item.subtitle}</div>
						</div>
					</a>
				{:else}
					<button
						class="flex w-full items-center gap-3.5 rounded-sm px-3 py-2 text-left active:bg-on-surface/10"
						onclick={() => playSong(item, [item])}
					>
						<Artwork src={item.thumbnail} seed={item.id} class="size-11 rounded-sm" />
						<div class="min-w-0 flex-1">
							<div class="truncate text-body-md">{item.title}</div>
							<div class="truncate text-body-sm text-on-surface-variant">
								{artistLine(item.artists, item.subtitle)}
							</div>
						</div>
					</button>
				{/if}
			</li>
		{/each}
	</ul>
{:else}
	<div class="px-4 pt-3">
		{#if recent.length > 0}
			<div class="flex items-center justify-between px-2 pb-2">
				<h2 class="text-title-md text-on-surface-variant">Recent searches</h2>
				<button
					class="flex h-12 items-center px-3 text-label-lg text-on-surface-variant active:text-on-surface"
					onclick={() => void clearRecent()}
				>
					Clear
				</button>
			</div>
			<ul>
				{#each recent as item (item)}
					<li class="flex items-center">
						<button
							class="flex h-12 min-w-0 flex-1 items-center gap-3.5 rounded-sm px-2 text-left active:bg-on-surface/10"
							onclick={() => void runSearch(item)}
						>
							<Icon name="history" size={20} />
							<span class="truncate text-body-lg">{item}</span>
						</button>
						<button
							class="grid size-12 shrink-0 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10"
							aria-label="Remove {item}"
							onclick={() => void removeRecent(item)}
						>
							<Icon name="close" size={18} />
						</button>
					</li>
				{/each}
			</ul>
		{:else}
			<p class="px-2 pt-8 text-center text-body-md text-on-surface-variant">
				Search YouTube Music for songs, albums, artists and playlists.
			</p>
		{/if}
	</div>
{/if}
