<!-- Layout from OpenTune (GPL-3.0): web/app/src/pages/LibraryPage.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import Import from '@lucide/svelte/icons/import';
	import Plus from '@lucide/svelte/icons/plus';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Artwork from '$lib/components/Artwork.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import SpotifyImport from '$lib/components/music/SpotifyImport.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	const filters = ['All', 'Songs', 'Playlists', 'Albums', 'Artists'] as const;
	let active = $state<(typeof filters)[number]>('All');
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
			snap.savedPlaylists.length === 0
	);

	const collections = $derived([
		...(active === 'All' || active === 'Playlists'
			? [
					...snap.localPlaylists.map((p) => ({ href: `/playlist/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: `On this device · ${p.trackCount} ${p.trackCount === 1 ? 'song' : 'songs'}`, thumbnail: p.thumbnail, round: false })),
					...snap.savedPlaylists.map((p) => ({ href: `/playlist/${encodeURIComponent(p.id)}`, id: p.id, title: p.title, subtitle: p.subtitle || 'Playlist', thumbnail: p.thumbnail, round: false }))
				]
			: []),
		...(active === 'All' || active === 'Albums'
			? snap.savedAlbums.map((a) => ({ href: `/album/${encodeURIComponent(a.id)}`, id: a.id, title: a.title, subtitle: a.subtitle || 'Album', thumbnail: a.thumbnail, round: false }))
			: []),
		...(active === 'All' || active === 'Artists'
			? snap.savedArtists.map((a) => ({ href: `/artist/${encodeURIComponent(a.id)}`, id: a.id, title: a.title, subtitle: a.subtitle || 'Artist', thumbnail: a.thumbnail, round: true }))
			: [])
	]);
	const circle = 'ot-circle-button disabled:opacity-50';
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

<div class="mx-(--body-gutter) mt-3">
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

{#if library.error}
	<PageState title="Couldn’t load your library" detail={library.error} onretry={() => void library.forceRefresh()} />
{:else if loadingRemote && isEmpty}
	<PageState loading />
{:else if isEmpty && library.loaded}
	<PageState
		title={auth.signedIn ? 'Your YouTube Music library is empty' : 'Nothing here yet'}
		detail="Like songs, save albums and artists, or make a playlist, and they’ll be here."
	/>
{:else}
	{#if collections.length > 0}
		<ul class="{seeAllGrid} ot-shelf">
			{#each collections as c (c.href)}
				<li>
					<a href={c.href} class="ot-lockup-art group/card block min-w-0 {c.round ? 'rounded-full' : 'rounded-artwork-md'}">
						<Artwork src={c.thumbnail} width={180} radius={c.round ? '50%' : 'var(--radius-artwork-medium)'} />
					</a>
					<a href={c.href} class="mt-2 flex min-w-0 flex-col gap-px {c.round ? 'items-center text-center' : ''}">
						<span class="truncate type-callout">{c.title}</span>
						<span class="truncate type-callout text-secondary">{c.subtitle}</span>
					</a>
				</li>
			{/each}
		</ul>
	{/if}

	{#if (active === 'All' || active === 'Songs') && snap.likedSongs.length > 0}
		<section class="pt-4" aria-label="Liked songs">
			<h2 class="mx-(--body-gutter) mb-3.5 type-title-2-emphasized">Liked Songs</h2>
			<div class="px-(--body-gutter)" role="list">
				{#each snap.likedSongs as track (track.videoId)}
					<TrackRow {track} onplay={() => player.play(track, snap.likedSongs, 'Liked Songs')} />
				{/each}
			</div>
		</section>
	{/if}
{/if}
