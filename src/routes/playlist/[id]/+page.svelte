<!-- Layout from OpenTune (GPL-3.0): web/app/src/pages/PlaylistPage.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Pencil from '@lucide/svelte/icons/pencil';
	import Trash from '@lucide/svelte/icons/trash';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import DetailHeader from '$lib/components/music/DetailHeader.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { api, type PlaylistPage } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let playlist = $state<PlaylistPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let renaming = $state(false);
	let draftTitle = $state('');

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('playlist', id) : false);

	async function load(targetId: string) {
		loading = true;
		error = null;
		try {
			playlist = await api.getPlaylist(targetId);
			draftTitle = playlist.title;
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		if (!id) return;
		playlist = null;
		renaming = false;
		void load(id);
	});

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

{#if loading}
	<PageState loading />
{:else if error}
	<PageState title="Couldn’t load this playlist" detail={error} onretry={() => void load(id)} />
{:else if playlist}
	{@const p = playlist}
	{@const circle = 'ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary backdrop-blur-xl transition-[scale,background-color] enabled:hover:bg-quaternary'}
	<DetailHeader
		info={p}
		canPlay={p.tracks.length > 0}
		onplay={() => player.play(p.tracks[0]!, p.tracks, p.title)}
		onshuffle={() => player.shufflePlay(p.tracks, p.title)}
		saved={p.isLocal ? null : saved}
		ontogglesave={toggleSave}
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
		<div class="px-(--body-gutter)" role="list">
			{#each p.tracks as track (track.videoId)}
				<TrackRow
					{track}
					removable={p.isLocal || (library.snapshot.isRemote && Boolean(track.setVideoId))}
					onplay={() => player.play(track, p.tracks, p.title)}
					onremove={() => void removeTrack(track.videoId, track.setVideoId)}
				/>
			{/each}
		</div>
	{/if}
{/if}
