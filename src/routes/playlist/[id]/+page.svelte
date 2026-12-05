<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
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

<header class="sticky top-0 z-10 flex items-center gap-3 bg-background/90 px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] pb-2 backdrop-blur-md">
	<button
		aria-label="Back"
		class="grid size-12 shrink-0 place-items-center rounded-full bg-surface-container-high active:opacity-80"
		onclick={() => history.back()}
	>
		<Icon name="back" />
	</button>
	<span class="min-w-0 flex-1 truncate text-title-md">{playlist?.title ?? ''}</span>
	{#if playlist?.isLocal}
		<button
			aria-label="Rename playlist"
			class="grid size-12 place-items-center rounded-full active:bg-on-surface/10"
			onclick={() => (renaming = !renaming)}
		>
			<Icon name="edit" size={20} />
		</button>
		<button
			aria-label="Delete playlist"
			class="grid size-12 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10"
			onclick={() => void deleteLocal()}
		>
			<Icon name="delete" size={20} />
		</button>
	{/if}
</header>

{#if loading}
	<div class="flex flex-col items-center px-6 pt-4">
		<div class="size-52 animate-pulse rounded-lg bg-surface-container-high"></div>
		<div class="mt-4 h-7 w-44 animate-pulse rounded-sm bg-surface-container-high"></div>
	</div>
{:else if error}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load playlist</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
	</div>
{:else if playlist}
	<div class="flex flex-col items-center px-6 pt-2 pb-6 text-center">
		<Artwork src={playlist.thumbnail} seed={playlist.id} class="size-52 rounded-lg shadow-xl" />
		{#if renaming}
			<form class="mt-4 flex w-full max-w-xs gap-2" onsubmit={submitRename}>
				<input
					type="text"
					bind:value={draftTitle}
					aria-label="Playlist title"
					class="h-12 flex-1 rounded-full bg-surface-container-high px-4 text-body-md text-on-surface focus:outline-none"
				/>
				<button type="submit" class="h-12 rounded-full bg-on-surface px-5 text-title-sm text-background">
					Save
				</button>
			</form>
		{:else}
			<h1 class="mt-5 text-headline-sm">{playlist.title}</h1>
		{/if}
		{#if playlist.subtitle}
			<p class="mt-1 text-body-md text-on-surface-variant">{playlist.subtitle}</p>
		{/if}
		{#if playlist.meta}
			<p class="mt-0.5 text-body-sm text-on-surface-variant">{playlist.meta}</p>
		{/if}

		<div class="mt-5 flex items-center gap-3">
			{#if playlist.tracks.length > 0}
				<button
					class="flex h-12 items-center gap-2 rounded-full bg-on-surface px-7 text-title-md text-background active:scale-95 transition-transform"
					onclick={() => player.play(playlist!.tracks[0]!, playlist!.tracks, playlist!.title)}
				>
					<Icon name="play" size={22} />
					Play
				</button>
			{/if}
			{#if !playlist.isLocal}
				<button
					class="flex h-12 items-center gap-2 rounded-full bg-surface-container-high px-5 text-title-sm active:opacity-80"
					aria-pressed={saved}
					onclick={toggleSave}
				>
					<Icon name={saved ? 'check' : 'add'} size={20} />
					{saved ? 'Saved' : 'Save'}
				</button>
			{/if}
		</div>
	</div>

	{#if playlist.tracks.length === 0}
		<p class="px-6 py-8 text-center text-body-md text-on-surface-variant">
			No tracks yet.{playlist.isLocal ? ' Use the playlist button in the player to add songs.' : ''}
		</p>
	{:else}
		<div class="pb-6">
			{#each playlist.tracks as track (track.videoId)}
				<TrackRow
					{track}
					removable={playlist.isLocal || (library.snapshot.isRemote && Boolean(track.setVideoId))}
					onplay={() => player.play(track, playlist!.tracks, playlist!.title)}
					onremove={() => void removeTrack(track.videoId, track.setVideoId)}
				/>
			{/each}
		</div>
	{/if}
{/if}
