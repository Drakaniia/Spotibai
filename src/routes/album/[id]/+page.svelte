<!-- Layout from OpenTune (GPL-3.0): web/app/src/pages/AlbumPage.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { page } from '$app/state';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import DetailHeader from '$lib/components/music/DetailHeader.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { api, artistLine, type AlbumPage } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let album = $state<AlbumPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let attempt = $state(0);

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('album', id) : false);

	$effect(() => {
		if (!id) return;
		void attempt;
		let cancelled = false;
		loading = true;
		error = null;
		album = null;
		void api
			.getAlbum(id)
			.then((data) => {
				if (!cancelled) album = data;
			})
			.catch((e) => {
				if (!cancelled) error = String(e);
			})
			.finally(() => {
				if (!cancelled) loading = false;
			});
		return () => {
			cancelled = true;
		};
	});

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
</script>

{#if loading}
	<PageState loading />
{:else if error}
	<PageState title="Couldn’t load this album" detail={error} onretry={() => attempt++} />
{:else if album}
	{@const a = album}
	<DetailHeader
		info={a}
		canPlay={a.tracks.length > 0}
		onplay={() => player.play(a.tracks[0]!, a.tracks, a.title)}
		onshuffle={() => player.shufflePlay(a.tracks, a.title)}
		{saved}
		ontogglesave={toggleSave}
	/>
	<div class="px-(--body-gutter)" role="list">
		{#each a.tracks as track, i (track.videoId)}
			<TrackRow {track} index={track.index ?? i + 1} showArtwork={false} onplay={() => player.play(track, a.tracks, a.title)} />
		{/each}
	</div>
	{#each a.more as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{/if}
