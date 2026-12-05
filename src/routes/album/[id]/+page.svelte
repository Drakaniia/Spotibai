<script lang="ts">
	import { page } from '$app/state';
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, artistLine, type AlbumPage } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let album = $state<AlbumPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('album', id) : false);

	$effect(() => {
		if (!id) return;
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

<header class="sticky top-0 z-10 flex items-center gap-3 bg-background/90 px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] pb-2 backdrop-blur-md">
	<button
		aria-label="Back"
		class="grid size-12 shrink-0 place-items-center rounded-full bg-surface-container-high active:opacity-80"
		onclick={() => history.back()}
	>
		<Icon name="back" />
	</button>
	<span class="min-w-0 flex-1 truncate text-title-md">{album?.title ?? ''}</span>
</header>

{#if loading}
	<div class="flex flex-col items-center px-6 pt-4">
		<div class="size-56 animate-pulse rounded-lg bg-surface-container-high"></div>
		<div class="mt-4 h-7 w-48 animate-pulse rounded-sm bg-surface-container-high"></div>
		<div class="mt-2 h-4 w-32 animate-pulse rounded-xs bg-surface-container"></div>
	</div>
{:else if error}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load album</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
	</div>
{:else if album}
	<div class="flex flex-col items-center px-6 pt-2 pb-6 text-center">
		<Artwork src={album.thumbnail} seed={album.id} class="size-56 rounded-lg shadow-xl" />
		<h1 class="mt-5 text-headline-sm">{album.title}</h1>
		{#if album.artists.length > 0}
			<div class="mt-1 flex flex-wrap justify-center gap-x-1.5 text-title-md text-on-surface-variant">
				{#each album.artists as artist, i (artist.name + i)}
					{#if artist.id}
						<a href="/artist/{encodeURIComponent(artist.id)}" class="underline-offset-2 active:underline">
							{artist.name}
						</a>
					{:else}
						<span>{artist.name}</span>
					{/if}
					{#if i < album.artists.length - 1}<span>•</span>{/if}
				{/each}
			</div>
		{:else if album.subtitle}
			<p class="mt-1 text-body-md text-on-surface-variant">{album.subtitle}</p>
		{/if}
		{#if album.meta}
			<p class="mt-1 text-body-sm text-on-surface-variant">{album.meta}</p>
		{/if}

		<div class="mt-5 flex items-center gap-3">
			{#if album.tracks.length > 0}
				<button
					class="flex h-12 items-center gap-2 rounded-full bg-on-surface px-7 text-title-md text-background active:scale-95 transition-transform"
					onclick={() => player.play(album!.tracks[0]!, album!.tracks, album!.title)}
				>
					<Icon name="play" size={22} />
					Play
				</button>
			{/if}
			<button
				class="flex h-12 items-center gap-2 rounded-full bg-surface-container-high px-5 text-title-sm active:opacity-80"
				aria-pressed={saved}
				onclick={toggleSave}
			>
				<Icon name={saved ? 'check' : 'add'} size={20} />
				{saved ? 'Saved' : 'Save'}
			</button>
		</div>
	</div>

	<div class="pb-6">
		{#each album.tracks as track, i (track.videoId)}
			<TrackRow
				{track}
				index={track.index ?? i + 1}
				showArtwork={false}
				onplay={() => player.play(track, album!.tracks, album!.title)}
			/>
		{/each}
	</div>

	{#if album.description}
		<p class="px-6 pb-6 text-body-md text-on-surface-variant">{album.description}</p>
	{/if}

	{#each album.more as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}
{/if}
