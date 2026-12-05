<script lang="ts">
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	const filters = ['All', 'Songs', 'Playlists', 'Albums', 'Artists'] as const;
	let active = $state<(typeof filters)[number]>('All');
	let creating = $state(false);
	let newTitle = $state('');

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
			snap.savedPlaylists.length === 0
	);
</script>

<div class="flex items-center justify-between pr-4">
	<PageTitle title="Library" />
	<div class="flex items-center gap-2">
		{#if auth.signedIn}
			<button
				aria-label="Refresh library"
				class="grid size-12 place-items-center rounded-full bg-surface-container-high active:opacity-80 disabled:opacity-50"
				disabled={library.refreshing}
				onclick={() => void library.forceRefresh()}
			>
				<Icon name="refresh" size={20} />
			</button>
		{/if}
		<button
			class="flex h-12 items-center gap-1.5 rounded-full bg-surface-container-high px-4 text-title-sm active:opacity-80"
			onclick={() => (creating = !creating)}
		>
			<Icon name="add" size={20} />
			New playlist
		</button>
	</div>
</div>

<div class="flex items-center justify-between px-6 pb-3">
	{#if auth.signedIn}
		<span class="truncate text-body-sm text-on-surface-variant">
			YouTube Music{auth.account?.name ? ` · ${auth.account.name}` : ''}
		</span>
	{:else}
		<span class="text-body-sm text-on-surface-variant">Local library</span>
		<a
			href="/login"
			class="flex h-12 items-center rounded-full bg-surface-container-high px-4 text-label-lg text-on-surface active:opacity-80"
		>
			Sign in
		</a>
	{/if}
</div>

{#if creating}
	<form class="mx-4 mb-4 flex gap-2" onsubmit={createPlaylist}>
		<input
			type="text"
			bind:value={newTitle}
			placeholder={auth.signedIn ? 'New YouTube Music playlist' : 'Playlist name'}
			aria-label="Playlist name"
			class="h-12 flex-1 rounded-full bg-surface-container-high px-4 text-body-md text-on-surface placeholder:text-on-surface-variant focus:outline-none"
		/>
		<button
			type="submit"
			class="h-12 rounded-full bg-on-surface px-5 text-title-sm text-background active:opacity-80"
		>
			Create
		</button>
	</form>
{/if}

<div class="flex gap-2 overflow-x-auto px-4 pb-4 [scrollbar-width:none]">
	{#each filters as f (f)}
		<button
			class="h-12 shrink-0 rounded-full px-4 text-title-sm transition-colors {active === f
				? 'bg-on-surface text-background'
				: 'bg-surface-container-high'}"
			aria-pressed={active === f}
			onclick={() => (active = f)}
		>
			{f}
		</button>
	{/each}
</div>

{#if library.error}
	<div role="alert" class="mx-4 mb-4 rounded-md bg-surface-container-high p-4">
		<p class="text-body-md text-on-surface">Could not load library</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{library.error}</p>
		<button
			class="mt-3 h-12 rounded-full bg-on-surface px-5 text-title-sm text-background active:opacity-80"
			onclick={() => void library.forceRefresh()}
		>
			Retry
		</button>
	</div>
{/if}

{#if loadingRemote && isEmpty}
	<div class="space-y-3 px-4 pt-2">
		{#each [0, 1, 2, 3, 4] as row (row)}
			<div class="flex items-center gap-3.5 py-2">
				<div class="size-14 animate-pulse rounded-sm bg-surface-container-high"></div>
				<div class="flex-1 space-y-2">
					<div class="h-4 w-44 animate-pulse rounded-xs bg-surface-container-high"></div>
					<div class="h-3.5 w-28 animate-pulse rounded-xs bg-surface-container"></div>
				</div>
			</div>
		{/each}
	</div>
{:else if isEmpty && library.loaded}
	<div class="px-6 py-12 text-center">
		<p class="text-title-md">
			{auth.signedIn ? 'Your YouTube Music library is empty' : 'Your local library is empty'}
		</p>
		<p class="mt-2 text-body-md text-on-surface-variant">
			Like songs, save albums or artists, or create a playlist to see them here.
		</p>
	</div>
{:else}
	{#if (active === 'All' || active === 'Playlists') && (snap.localPlaylists.length > 0 || snap.savedPlaylists.length > 0)}
		<section class="pb-5">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Playlists</h2>
			{#each snap.localPlaylists as pl (pl.id)}
				<a href="/playlist/{encodeURIComponent(pl.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={pl.thumbnail} seed={pl.id} class="size-14 rounded-sm" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{pl.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">
							Local • {pl.trackCount} {pl.trackCount === 1 ? 'song' : 'songs'}
						</div>
					</div>
				</a>
			{/each}
			{#each snap.savedPlaylists as pl (pl.id)}
				<a href="/playlist/{encodeURIComponent(pl.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={pl.thumbnail} seed={pl.id} class="size-14 rounded-sm" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{pl.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">{pl.subtitle || 'Playlist'}</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}

	{#if (active === 'All' || active === 'Albums') && snap.savedAlbums.length > 0}
		<section class="pb-5">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Albums</h2>
			{#each snap.savedAlbums as album (album.id)}
				<a href="/album/{encodeURIComponent(album.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={album.thumbnail} seed={album.id} class="size-14 rounded-sm" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{album.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">{album.subtitle || 'Album'}</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}

	{#if (active === 'All' || active === 'Artists') && snap.savedArtists.length > 0}
		<section class="pb-5">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Artists</h2>
			{#each snap.savedArtists as artist (artist.id)}
				<a href="/artist/{encodeURIComponent(artist.id)}" class="flex items-center gap-3.5 px-4 py-2 active:bg-on-surface/10">
					<Artwork src={artist.thumbnail} seed={artist.id} class="size-14 rounded-full" />
					<div class="min-w-0 flex-1">
						<div class="truncate text-body-lg">{artist.title}</div>
						<div class="truncate text-body-md text-on-surface-variant">{artist.subtitle || 'Artist'}</div>
					</div>
				</a>
			{/each}
		</section>
	{/if}

	{#if (active === 'All' || active === 'Songs') && snap.likedSongs.length > 0}
		<section class="pb-5">
			<h2 class="px-6 pb-2 text-title-md text-on-surface-variant">Liked songs</h2>
			{#each snap.likedSongs as track (track.videoId)}
				<TrackRow
					{track}
					onplay={() => player.play(track, snap.likedSongs, 'Liked songs')}
				/>
			{/each}
		</section>
	{/if}
{/if}
