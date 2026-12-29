<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Pencil from '@lucide/svelte/icons/pencil';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Trash from '@lucide/svelte/icons/trash';
	import TrackList from '$lib/components/TrackList.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import DetailHeader from '$lib/components/music/DetailHeader.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import SpotifyImport from '$lib/components/music/SpotifyImport.svelte';
	import { cacheGet, cacheSet } from '$lib/platform/cache';
	import { api, isDailyMix, type PlaylistPage } from '$lib/ipc';
	import { downloads } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { pins } from '$lib/state/pins.svelte';
	import { player } from '$lib/state/player.svelte';

	let playlist = $state<PlaylistPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let renaming = $state(false);
	let draftTitle = $state('');
	let spotifySource = $state<string | null>(null);
	let refreshingSpotify = $state(false);
	let refreshedSpotify = $state(false);
	let refreshButton = $state<HTMLButtonElement>();
	let loadSequence = 0;

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('playlist', id) : false);
	const pinned = $derived(id ? pins.isPinned('playlist', id) : false);
	const downloadSummary = $derived(playlist ? downloads.listSummary(playlist.tracks) : null);

	async function load(targetId: string, useCache = false) {
		const loadId = ++loadSequence;
		const key = `playlist:${targetId}`;
		const hit = useCache ? cacheGet<{ result: PlaylistPage; source: string | null }>(key) : null;
		error = null;
		if (hit) {
			playlist = hit.data.result;
			spotifySource = hit.data.source;
			draftTitle = hit.data.result.title;
			loading = false;
			if (!hit.stale) return;
		} else {
			loading = true;
		}
		try {
			const [result, source] = await Promise.all([
				api.getPlaylist(targetId),
				api.getSpotifyPlaylistSource(targetId).catch(() => null)
			]);
			cacheSet(key, { result, source });
			if (loadId !== loadSequence) return;
			playlist = result;
			spotifySource = source;
			draftTitle = result.title;
		} catch (e) {
			if (hit) return;
			const offline = await api.downloadsGetList(targetId).catch(() => null);
			if (loadId === loadSequence && offline) {
				playlist = {
					id: offline.id,
					title: offline.title,
					subtitle: offline.subtitle,
					meta: offline.meta,
					thumbnail: offline.thumbnail,
					explicit: false,
					artists: [],
					description: null,
					tracks: offline.tracks,
					continuation: null,
					library: null,
					isLocal: false
				};
				draftTitle = offline.title;
			} else if (loadId === loadSequence) {
				error = String(e);
			}
		} finally {
			if (loadId === loadSequence) loading = false;
		}
	}

	function downloadPlaylist() {
		if (!playlist) return;
		void downloads.enqueueList({
			id: playlist.id,
			kind: 'playlist',
			title: playlist.title,
			subtitle: playlist.subtitle || playlist.meta || 'Playlist',
			thumbnail: playlist.thumbnail,
			meta: playlist.meta,
			tracks: playlist.tracks
		});
	}

	$effect(() => {
		if (!id) return;
		renaming = false;
		spotifySource = null;
		refreshingSpotify = false;
		refreshedSpotify = false;
		void load(id, true);
	});

	function togglePin() {
		if (!playlist) return;
		pins.toggle({
			kind: 'playlist',
			id: playlist.id,
			title: playlist.title,
			subtitle: playlist.subtitle || playlist.meta || 'Playlist',
			thumbnail: playlist.thumbnail
		});
	}

	async function submitRename(e: SubmitEvent) {
		e.preventDefault();
		if (!playlist || !draftTitle.trim()) return;
		await library.renamePlaylist(playlist.id, draftTitle.trim());
		renaming = false;
		await load(playlist.id);
	}

	async function removeTrack(videoId: string, setVideoId?: string | null) {
		if (!playlist) return;
		await library.removeFromPlaylist(playlist.id, videoId, setVideoId);
		await load(playlist.id);
	}

	async function deleteLocal() {
		if (!playlist) return;
		await library.deletePlaylist(playlist.id);
		await goto('/library');
	}

	function toggleSave() {
		if (!playlist) return;
		void library.toggleSave({
			kind: 'playlist',
			id: playlist.id,
			title: playlist.title,
			subtitle: playlist.subtitle || playlist.meta || 'Playlist',
			thumbnail: playlist.thumbnail,
			playlistId: playlist.library?.playlistId ?? playlist.id
		});
	}
</script>

{#if loading && !playlist}
	<ListSkeleton variant="detail" label="Loading playlist" />
{:else if error}
	<PageState title="Couldn’t load this playlist" detail={error} onretry={() => void load(id)} />
{:else if playlist}
	{@const p = playlist}
	{@const circle = 'ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary backdrop-blur-xl transition-[scale,background-color] enabled:hover:bg-quaternary'}
	<DetailHeader
		info={p}
		canPlay={p.tracks.length > 0}
		onplay={() => player.play(p.tracks[0]!, p.tracks, p.title, `/playlist/${encodeURIComponent(p.id)}`)}
		onshuffle={() => player.shufflePlay(p.tracks, p.title, `/playlist/${encodeURIComponent(p.id)}`)}
		saved={p.isLocal || isDailyMix(p.id) ? null : saved}
		ontogglesave={toggleSave}
		{pinned}
		ontogglepin={togglePin}
		{downloadSummary}
		ondownload={downloadPlaylist}
		onremovedownload={() => void downloads.removeList(p.id)}
	>
		{#snippet extra()}
			{#if p.isLocal}
				<button class={circle} aria-label="Rename playlist" aria-pressed={renaming} onclick={() => (renaming = !renaming)}>
					<Pencil size={17} strokeWidth={2.2} />
				</button>
				<button class={circle} aria-label="Delete playlist" onclick={() => void deleteLocal()}>
					<Trash size={17} strokeWidth={2.2} />
				</button>
			{/if}
		{/snippet}
	</DetailHeader>
	{#if spotifySource}
		<div class="mx-(--body-gutter) mb-3">
			<button type="button" class="ot-link inline-flex min-h-10 cursor-pointer items-center gap-2 type-callout-emphasized text-primary"
				aria-expanded={refreshingSpotify} bind:this={refreshButton} onclick={() => {
					refreshedSpotify = false;
					refreshingSpotify = !refreshingSpotify;
				}}>
				<RefreshCw size={17} /> Refresh from Spotify export
			</button>
			{#if refreshedSpotify}
				<p role="status" class="type-callout text-secondary">Playlist refreshed.</p>
			{/if}
		</div>
		{#if refreshingSpotify}
			<SpotifyImport target={{ id: p.id, title: p.title, isLocal: p.isLocal, sourceTitle: spotifySource }}
				oncancel={() => {
					refreshingSpotify = false;
					refreshButton?.focus();
				}}
				oncomplete={async (playlistId) => {
					refreshingSpotify = false;
					refreshedSpotify = true;
					await Promise.all([load(playlistId), library.refresh()]);
				}} />
		{/if}
	{/if}
	{#if renaming}
		<form class="mx-(--body-gutter) mb-6 flex max-w-md gap-2" onsubmit={submitRename}>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" bind:value={draftTitle} aria-label="Playlist title" class="ot-field h-10 flex-1" autofocus />
			<button type="submit" class="h-10 rounded-pill bg-key-bg px-5 type-body-emphasized text-white">Save</button>
		</form>
	{/if}

	{#if p.tracks.length === 0}
		<PageState title="No songs yet" detail={p.isLocal ? 'Add songs from the player’s menu.' : ''} />
	{:else}
		<TrackList tracks={p.tracks}>
			{#snippet children(track, i)}
				<TrackRow
					{track}
					index={i + 1}
					removable={p.isLocal || (library.snapshot.isRemote && Boolean(track.setVideoId))}
					onplay={() => player.play(track, p.tracks, p.title, `/playlist/${encodeURIComponent(p.id)}`)}
					onremove={() => void removeTrack(track.videoId, track.setVideoId)}
				/>
			{/snippet}
		</TrackList>
	{/if}
{/if}
