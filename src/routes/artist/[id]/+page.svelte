<script lang="ts">
	import { page } from '$app/state';
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon from '$lib/components/Icon.svelte';
	import ShelfRow from '$lib/components/ShelfRow.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, type ArtistPage } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let artist = $state<ArtistPage | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);

	const id = $derived(decodeURIComponent(page.params.id ?? ''));
	const saved = $derived(id ? library.isSaved('artist', id) : false);

	$effect(() => {
		if (!id) return;
		let cancelled = false;
		loading = true;
		error = null;
		artist = null;
		void api
			.getArtist(id)
			.then((data) => {
				if (!cancelled) artist = data;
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
		if (!artist) return;
		void library.toggleSave({
			kind: 'artist',
			id: artist.id,
			title: artist.name,
			subtitle: artist.audience ?? 'Artist',
			thumbnail: artist.heroImage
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
	<span class="min-w-0 flex-1 truncate text-title-md">{artist?.name ?? ''}</span>
</header>

{#if loading}
	<div class="space-y-4 px-6 pt-2">
		<div class="aspect-[16/9] w-full animate-pulse rounded-lg bg-surface-container-high"></div>
		<div class="h-8 w-48 animate-pulse rounded-sm bg-surface-container-high"></div>
	</div>
{:else if error}
	<div class="px-6 py-12 text-center">
		<p class="text-body-lg text-on-surface">Could not load artist</p>
		<p class="mt-1 text-body-sm text-on-surface-variant">{error}</p>
	</div>
{:else if artist}
	<div class="px-4 pb-6">
		<div class="relative overflow-hidden rounded-lg">
			<Artwork src={artist.heroImage} seed={artist.id} class="aspect-[16/10] w-full" />
			<div class="absolute inset-0 bg-gradient-to-t from-black/90 via-black/30 to-transparent"></div>
			<div class="absolute right-4 bottom-4 left-4">
				<h1 class="text-headline-lg">{artist.name}</h1>
				{#if artist.audience}
					<p class="mt-0.5 text-body-md text-on-surface/80">{artist.audience}</p>
				{/if}
			</div>
		</div>

		<div class="mt-4 flex items-center gap-3 px-2">
			{#if artist.topSongs.length > 0}
				<button
					class="flex h-12 items-center gap-2 rounded-full bg-on-surface px-7 text-title-md text-background active:scale-95 transition-transform"
					onclick={() => player.play(artist!.topSongs[0]!, artist!.topSongs, artist!.name)}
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

	{#if artist.topSongs.length > 0}
		<section class="pb-6">
			<h2 class="px-6 pb-2 text-title-lg">Top songs</h2>
			{#each artist.topSongs as track (track.videoId)}
				<TrackRow
					{track}
					onplay={() => player.play(track, artist!.topSongs, artist!.name)}
				/>
			{/each}
		</section>
	{/if}

	{#each artist.shelves as shelf, i (`${shelf.title}-${i}`)}
		<ShelfRow {shelf} />
	{/each}

	{#if artist.description}
		<section class="px-6 pb-6">
			<h2 class="pb-2 text-title-lg">About</h2>
			<p class="text-body-md text-on-surface-variant">{artist.description}</p>
		</section>
	{/if}
{/if}
