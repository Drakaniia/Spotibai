<script lang="ts" module>
	const filters = ['All', 'Songs', 'Playlists', 'Albums', 'Artists', 'Cached'] as const;
	type Filter = (typeof filters)[number];
	let savedFilter: Filter = 'All';
</script>

<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Check from '@lucide/svelte/icons/check';
	import Download from '@lucide/svelte/icons/download';
	import HardDrive from '@lucide/svelte/icons/hard-drive';
	import Import from '@lucide/svelte/icons/import';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Pin from '@lucide/svelte/icons/pin';
	import Plus from '@lucide/svelte/icons/plus';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Artwork from '$lib/components/Artwork.svelte';
	import MoreButton from '$lib/components/music/MoreButton.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import SpotifyImport from '$lib/components/music/SpotifyImport.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import NearViewport from '$lib/components/NearViewport.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackList from '$lib/components/TrackList.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, type OfflineBackup } from '$lib/ipc';
	import { auth } from '$lib/state/auth.svelte';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { downloads, formatBytes } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { pins } from '$lib/state/pins.svelte';
	import { player } from '$lib/state/player.svelte';
	import { spotify } from '$lib/state/spotify.svelte';

	let active = $state<Filter>(savedFilter);
	$effect(() => {
		if (page.url.searchParams.get('tab') === 'liked') {
			active = 'Songs';
		}
	});
	$effect(() => {
		savedFilter = active;
	});
	let cachedBackup = $state<OfflineBackup | null>(null);
	let cachedLoading = $state(false);
	$effect(() => {
		if (active !== 'Cached') return;
		cachedLoading = true;
		void api
			.getOfflineBackup()
			.then((res) => (cachedBackup = res))
			.catch(() => (cachedBackup = null))
			.finally(() => (cachedLoading = false));
	});
	const cachedTracks = $derived(cachedBackup?.tracks.map((t) => t.track) ?? []);
	let creating = $state(false);
	let newTitle = $state('');
	let importing = $state(false);
	let importButton = $state<HTMLButtonElement>();

	function closeImport() {
		importing = false;
		importButton?.focus();
	}

	async function createPlaylist(e: SubmitEvent) {
		e.preventDefault();
		const title = newTitle.trim();
		if (!title) return;
		await library.createPlaylist(title);
		newTitle = '';
		creating = false;
	}

	const snap = $derived(library.snapshot);
	const loadingRemote = $derived(auth.signedIn && (!snap.isRemote || library.refreshing) && !library.error);
	const isEmpty = $derived(
		snap.likedSongs.length === 0 &&
			snap.localPlaylists.length === 0 &&
			snap.savedAlbums.length === 0 &&
			snap.savedArtists.length === 0 &&
			snap.savedPlaylists.length === 0 &&
			pins.items.length === 0
	);

	const collections = $derived.by(() => {
		type Card = {
			kind: 'playlist' | 'album' | 'artist';
			href: string;
			id: string;
			title: string;
			subtitle: string;
			thumbnail: string | null;
			round: boolean;
			pinRank: number;
		};
		const list: Card[] = [];
		const seen = new Set<string>();
		const norm = (k: string, id: string) => `${k}:${id.replace(/^VL/, '')}`;
		const push = (c: Omit<Card, 'pinRank'>) => {
			const key = norm(c.kind, c.id);
			if (seen.has(key)) return;
			seen.add(key);
			const pinRank = c.kind === 'artist' ? -1 : pins.rank(c.kind, c.id);
			list.push({ ...c, pinRank });
		};

		if (active === 'All' || active === 'Playlists') {
			for (const p of snap.localPlaylists) {
				push({ kind: 'playlist', href: `/playlist/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: `On this device · ${p.trackCount} ${p.trackCount === 1 ? 'song' : 'songs'}`, thumbnail: p.thumbnail, round: false });
			}
			for (const p of snap.savedPlaylists) {
				push({ kind: 'playlist', href: `/playlist/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: p.subtitle || 'Playlist', thumbnail: p.thumbnail, round: false });
			}
			for (const p of pins.items) {
				if (p.kind === 'playlist') {
					push({ kind: 'playlist', href: `/playlist/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: p.subtitle || 'Playlist', thumbnail: p.thumbnail, round: false });
				}
			}
		}
		if (active === 'All' || active === 'Albums') {
			for (const a of snap.savedAlbums) {
				push({ kind: 'album', href: `/album/${encodeURIComponent(a.id)}`, id: a.id, title: a.title, subtitle: a.subtitle || 'Album', thumbnail: a.thumbnail, round: false });
			}
			for (const p of pins.items) {
				if (p.kind === 'album') {
					push({ kind: 'album', href: `/album/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: p.subtitle || 'Album', thumbnail: p.thumbnail, round: false });
				}
			}
		}
		if (active === 'All' || active === 'Artists') {
			for (const a of snap.savedArtists) {
				push({ kind: 'artist', href: `/artist/${encodeURIComponent(a.id)}`, id: a.id, title: a.title, subtitle: a.subtitle || 'Artist', thumbnail: a.thumbnail, round: true });
			}
		}

		// Pinned items first in pin order.
		return list.sort((a, b) => {
			if (a.pinRank >= 0 && b.pinRank >= 0) return a.pinRank - b.pinRank;
			if (a.pinRank >= 0) return -1;
			if (b.pinRank >= 0) return 1;
			return 0;
		});
	});
	const circle = 'ot-circle-button disabled:opacity-50';

	function openCardMenu(c: (typeof collections)[number], e: MouseEvent) {
		const key = `item:${c.kind}:${c.id}`;
		if (contextMenu.isOpen(key) && e.type !== 'contextmenu') return contextMenu.close();
		contextMenu.openItem(
			{ kind: c.kind, id: c.id, title: c.title, subtitle: c.subtitle, artists: [], album: null, thumbnail: c.thumbnail, wide: false, durationSec: null, explicit: false },
			e,
			key
		);
	}
</script>

<header class="flex items-end justify-between pe-(--body-gutter)">
	<PageTitle title="Library" />
	<div class="flex items-center gap-2 pb-1">
		{#if auth.signedIn}
			<button class={circle} aria-label="Refresh library" disabled={library.refreshing} onclick={() => void library.forceRefresh()}>
				<RefreshCw size={19} class={library.refreshing ? 'animate-spin' : ''} />
			</button>
		{/if}
		<button class={circle} aria-label="New playlist" aria-pressed={creating} onclick={() => (creating = !creating)}>
			<Plus size={21} />
		</button>
	</div>
</header>
<p class="mx-(--body-gutter) mt-1 truncate type-callout text-secondary">
	{#if auth.signedIn}
		YouTube Music{auth.account?.name ? ` · ${auth.account.name}` : ''}
	{:else}
		On this device · <a href="/login" class="text-key">Sign in</a> for your YouTube Music library
	{/if}
</p>
{#if auth.error}
	<p role="alert" class="mx-(--body-gutter) mt-2 type-callout text-red">
		{auth.error} <a href="/login" class="underline text-key">Sign in</a>
	</p>
{/if}

<div class="mx-(--body-gutter) mt-3 flex flex-wrap items-center gap-3">
	{#if spotify.account?.configured}
		<a
			href="/library/spotify"
			class="ot-press inline-flex min-h-10 items-center rounded-pill border-[0.75px] border-quaternary bg-quinary px-4 py-1.5 type-callout-emphasized text-primary transition-colors hover:bg-quaternary"
		>Spotify library</a>
	{/if}
	<a
		href="/library/downloads"
		class="ot-press inline-flex min-h-10 items-center gap-2.5 rounded-pill border-[0.75px] border-quaternary bg-quinary px-4 py-1.5 type-callout-emphasized text-primary transition-colors hover:bg-quaternary"
	>
		<Download size={16} class="text-key" />
		<span>Downloads</span>
		<span class="type-callout text-secondary">
			{downloads.doneEntries.length > 0
				? `${downloads.doneEntries.length} · ${formatBytes(downloads.snapshot.stats.downloadsBytes)}`
				: 'Offline songs'}
		</span>
	</a>
	<a
		href="/library/offline-backup"
		class="ot-press inline-flex min-h-10 items-center gap-2 rounded-pill border-[0.75px] border-quaternary bg-quinary px-4 py-1.5 type-callout-emphasized text-primary transition-colors hover:bg-quaternary"
	>
		<HardDrive size={16} class="text-key" />
		<span>Offline Backup</span>
	</a>
	<button type="button" class="ot-link inline-flex min-h-10 cursor-pointer items-center gap-2 type-callout-emphasized text-primary"
		aria-expanded={importing} bind:this={importButton} onclick={() => (importing = !importing)}>
		<Import size={17} /> Import from Spotify
	</button>
</div>
{#if importing}
	<SpotifyImport oncancel={closeImport} oncomplete={async (id) => {
		await library.refresh();
		await goto(`/playlist/${encodeURIComponent(id)}`);
	}} />
{/if}

{#if creating}
	<form class="mx-(--body-gutter) mt-4 flex max-w-md gap-2" onsubmit={createPlaylist}>
		<!-- svelte-ignore a11y_autofocus -->
		<input
			type="text"
			bind:value={newTitle}
			placeholder={auth.signedIn ? 'New YouTube Music playlist' : 'Playlist name'}
			aria-label="Playlist name"
			class="ot-field h-10 flex-1"
			autofocus
		/>
		<button type="submit" class="h-10 rounded-pill bg-key-bg px-5 type-body-emphasized text-white">Create</button>
	</form>
{/if}

<div class="mx-(--body-gutter) mt-5 overflow-x-auto [scrollbar-width:none]">
	<div class="ot-segmented" role="radiogroup" aria-label="Show">
		{#each filters as f (f)}
			<button role="radio" aria-checked={active === f} onclick={() => (active = f)}>{f}</button>
		{/each}
	</div>
</div>

{#if pins.notice}
	<p role="status" class="mx-(--body-gutter) mt-3 type-callout text-key">{pins.notice}</p>
{/if}

{#if library.error}
	<PageState title="Couldn’t load your library" detail={library.error} onretry={() => void library.forceRefresh()} />
{:else if loadingRemote && isEmpty}
	<ListSkeleton variant="grid" label="Loading library" />
{:else if isEmpty && library.loaded}
	<PageState
		title={auth.signedIn ? 'Your YouTube Music library is empty' : 'Nothing here yet'}
		detail="Like songs, save albums and artists, or make a playlist, and they’ll be here."
	/>
{:else}
	{#if collections.length > 0}
		<ul class="{seeAllGrid} ot-shelf">
			{#each collections as c, i (c.href)}
				<li
					class="group/libcard relative"
					oncontextmenu={(e) => {
						e.preventDefault();
						openCardMenu(c, e);
					}}
				>
					<NearViewport height="square" eager={i < 6}>
						{@const dlSummary = c.kind === 'playlist' || c.kind === 'album' ? downloads.listSummaryById(c.id) : null}
						<a href={c.href} class="ot-lockup-art group/card relative block min-w-0 {c.round ? 'rounded-full' : 'rounded-artwork-md'}">
							<Artwork src={c.thumbnail} width={180} radius={c.round ? '50%' : 'var(--radius-artwork-medium)'} />
							{#if c.pinRank >= 0}
								<span
									class="pointer-events-none absolute top-2 right-2 grid size-6 place-items-center rounded-full bg-black/60 text-key backdrop-blur-md"
									aria-label="Pinned"
								>
									<Pin size={12} strokeWidth={2.4} />
								</span>
							{/if}
							{#if dlSummary?.allDone}
								<span
									class="pointer-events-none absolute right-2 bottom-2 grid size-6 place-items-center rounded-full bg-key-bg text-white shadow-sm"
									aria-label="Downloaded"
									title="Downloaded"
								>
									<Check size={13} strokeWidth={2.8} />
								</span>
							{:else if dlSummary?.anyActive}
								<span
									class="pointer-events-none absolute right-2 bottom-2 inline-flex h-6 items-center gap-1 rounded-full bg-black/65 px-2 type-caption-1 font-semibold text-white tabular-nums backdrop-blur-md"
									aria-label="Downloading {dlSummary.done} of {dlSummary.total}"
									title="Downloading {dlSummary.done}/{dlSummary.total}"
								>
									<LoaderCircle size={12} class="animate-spin text-key" />
									<span>{dlSummary.done}/{dlSummary.total}</span>
								</span>
							{/if}
						</a>
						<MoreButton
							label="More options for {c.title}"
							open={contextMenu.isOpen(`item:${c.kind}:${c.id}`)}
							class="absolute top-2 left-2 bg-media-chip text-white hover:bg-media-chip-hover hover:text-white group-hover/libcard:opacity-100 group-has-focus-visible/libcard:opacity-100"
							onclick={(e) => openCardMenu(c, e)}
						/>
						<a href={c.href} class="mt-2 flex min-w-0 flex-col gap-px {c.round ? 'items-center text-center' : ''}">
							<span class="truncate type-callout">{c.title}</span>
							<span class="truncate type-callout text-secondary">{c.subtitle}</span>
						</a>
					</NearViewport>
				</li>
			{/each}
		</ul>
	{/if}

	{#if active === 'Cached'}
		<section class="pt-4" aria-label="Cached songs on disk">
			<div class="mx-(--body-gutter) mb-3.5 flex items-center justify-between gap-2">
				<div>
					<h2 class="type-title-2-emphasized">Cached on disk</h2>
					{#if cachedBackup}
						<p class="type-callout text-secondary">
							{cachedBackup.tracks.length} {cachedBackup.tracks.length === 1 ? 'song' : 'songs'} · {formatBytes(cachedBackup.totalBytes)}
						</p>
					{/if}
				</div>
				{#if cachedTracks.length > 0}
					<button
						type="button"
						class="ot-press rounded-pill bg-quinary px-4 py-1.5 type-callout-emphasized text-primary hover:bg-quaternary"
						onclick={() => player.shufflePlay(cachedTracks, 'Cached songs', '/library')}
					>
						Shuffle
					</button>
				{/if}
			</div>
			{#if cachedLoading && !cachedBackup}
				<ListSkeleton variant="tracks" label="Loading cached songs" />
			{:else if cachedTracks.length === 0}
				<PageState title="No cached songs yet" detail="Songs you stream or download stay available here for offline playback." />
			{:else}
				<TrackList tracks={cachedTracks}>
					{#snippet children(track)}
						<TrackRow {track} onplay={() => player.play(track, cachedTracks, 'Cached songs', '/library')} />
					{/snippet}
				</TrackList>
			{/if}
		</section>
	{/if}

	{#if (active === 'All' || active === 'Songs') && snap.likedSongs.length > 0}
		<section class="pt-4" aria-label="Liked songs">
			<h2 class="mx-(--body-gutter) mb-3.5 type-title-2-emphasized">Liked Songs</h2>
			<TrackList tracks={snap.likedSongs}>
				{#snippet children(track)}
					<TrackRow {track} onplay={() => player.play(track, snap.likedSongs, 'Liked Songs', '/library')} />
				{/snippet}
			</TrackList>
		</section>
	{/if}
{/if}
