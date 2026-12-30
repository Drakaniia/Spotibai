<script lang="ts">
	import { page } from '$app/state';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackList from '$lib/components/TrackList.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import DetailHeader from '$lib/components/music/DetailHeader.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, artistLine, type AlbumPage } from '$lib/ipc';
	import { downloads } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { pins } from '$lib/state/pins.svelte';
	import { player } from '$lib/state/player.svelte';

	let album = $state<AlbumPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let attempt = $state(0);

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('album', id) : false);
	const pinned = $derived(id ? pins.isPinned('album', id) : false);
	const downloadSummary = $derived(album ? downloads.listSummary(album.tracks) : null);

	$effect(() => {
		if (!id) return;
		const force = attempt > 0;
		const key = `album:${id}`;
		const hit = force ? null : cacheGet<AlbumPage>(key);
		let cancelled = false;
		error = null;
		if (hit) {
			album = hit.data;
			loading = false;
			if (!hit.stale) return;
		} else {
			loading = true;
			album = null;
		}
		void api
			.getAlbum(id)
			.then((data) => {
				cacheSet(key, data);
				if (!cancelled) album = data;
			})
			.catch(async (e) => {
				if (hit) return;
				const offline = await api.downloadsGetList(id).catch(() => null);
				if (!cancelled && offline) {
					album = {
						id: offline.id,
						title: offline.title,
						subtitle: offline.subtitle,
						meta: offline.meta,
						thumbnail: offline.thumbnail,
						explicit: false,
						artists: [],
						description: null,
						tracks: offline.tracks,
						playlistId: null,
						library: null,
						more: []
					};
					return;
				}
				if (!cancelled) error = String(e);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

	function downloadAlbum() {
		if (!album) return;
		void downloads.enqueueList({
			id: album.id,
			kind: 'album',
			title: album.title,
			subtitle: album.subtitle || artistLine(album.artists),
			thumbnail: album.thumbnail,
			meta: album.meta,
			tracks: album.tracks
		});
	}

	function toggleSave() {
		if (!album) return;
		void library.toggleSave({
			kind: 'album',
			id: album.id,
			title: album.title,
			subtitle: album.subtitle || artistLine(album.artists),
			thumbnail: album.thumbnail,
			playlistId: album.library?.playlistId ?? album.playlistId ?? null
		});
	}
	function togglePin() {
		if (!album) return;
		pins.toggle({
			kind: 'album',
			id: album.id,
			title: album.title,
			subtitle: album.subtitle || artistLine(album.artists) || 'Album',
			thumbnail: album.thumbnail
		});
	}
</script>

{#if loading && !album}
	<ListSkeleton variant="detail" label="Loading album" />
{:else if error}
	<PageState title="Couldn’t load this album" detail={error} onretry={() => attempt++} />
{:else if album}
	{@const a = album}
	<DetailHeader
		info={a}
		canPlay={a.tracks.length > 0}
		onplay={() => player.play(a.tracks[0]!, a.tracks, a.title, `/album/${encodeURIComponent(a.id)}`)}
		onshuffle={() => player.shufflePlay(a.tracks, a.title, `/album/${encodeURIComponent(a.id)}`)}
		{saved}
		ontogglesave={toggleSave}
		{pinned}
		ontogglepin={togglePin}
		{downloadSummary}
		ondownload={downloadAlbum}
		onremovedownload={() => void downloads.removeList(a.id)}
	/>
	<TrackList tracks={a.tracks} rowHeight={50}>
		{#snippet children(track, i)}
			<TrackRow {track} index={track.index ?? i + 1} showArtwork={false} onplay={() => player.play(track, a.tracks, a.title, `/album/${encodeURIComponent(a.id)}`)} />
		{/snippet}
	</TrackList>
	{#each a.more as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{/if}
