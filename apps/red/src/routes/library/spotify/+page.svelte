<script lang="ts">
	import { tick } from 'svelte';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ArrowUpRight from '@lucide/svelte/icons/arrow-up-right';
	import ListMusic from '@lucide/svelte/icons/list-music';
	import Play from '@lucide/svelte/icons/play';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { api, type SpotifyLibraryItem, type SpotifySection } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import { spotify } from '$lib/state/spotify.svelte';

	const sections = [
		{ id: 'playlists', label: 'Playlists' },
		{ id: 'likedSongs', label: 'Liked Songs' },
		{ id: 'albums', label: 'Albums' }
	] as const;

	let selected = $state<(typeof sections)[number]['id']>('playlists');
	let collection = $state<SpotifyLibraryItem | null>(null);
	let items = $state<SpotifyLibraryItem[]>([]);
	let nextOffset = $state<number | null>(null);
	let failedOffset = $state(0);
	let loading = $state(false);
	let error = $state<string | null>(null);
	let openError = $state<string | null>(null);
	let resolvingId = $state<string | null>(null);
	let heading = $state<HTMLHeadingElement>();
	let request = 0;

	$effect(() => {
		const profile = spotify.account?.profile;
		const source = selected;
		const item = collection;
		if (profile) {
			void load(source, item, 0);
		} else {
			items = [];
			nextOffset = null;
			collection = null;
		}
		return () => { request += 1; };
	});

	async function load(source: SpotifySection, item: SpotifyLibraryItem | null, offset: number) {
		const current = ++request;
		const section = item ? (item.kind === 'playlist' ? 'playlistTracks' : 'albumTracks') : source;
		if (offset === 0) {
			items = [];
			nextOffset = null;
			openError = null;
		}
		loading = true;
		error = null;
		try {
			const page = await api.spotifyLibraryPage(section, item?.id ?? null, offset);
			if (request !== current) return;
			items = offset === 0 ? page.items : [...items, ...page.items];
			nextOffset = page.nextOffset;
		} catch (cause) {
			if (request !== current) return;
			error = String(cause);
			failedOffset = offset;
		} finally {
			if (request === current) loading = false;
		}
	}

	async function browse(item: SpotifyLibraryItem) {
		collection = item;
		await tick();
		heading?.focus();
	}

	async function closeCollection() {
		collection = null;
		await tick();
		document.getElementById(`spotify-filter-${selected}`)?.focus();
	}

	async function open(event: MouseEvent, item: SpotifyLibraryItem) {
		event.preventDefault();
		openError = null;
		try {
			await api.spotifyOpen(item.kind, item.id);
		} catch (cause) {
			openError = String(cause);
		}
	}

	async function playTrack(item: SpotifyLibraryItem) {
		if (resolvingId === item.id) return;
		openError = null;
		resolvingId = item.id;
		try {
			const album = item.album ?? (collection?.kind === 'album' ? collection.title : null);
			const track = await api.spotifyResolveTrack({
				spotifyId: item.id,
				title: item.title,
				artist: item.subtitle,
				album,
				durationSec: item.durationSec ?? null
			});
			player.play(track, undefined, collection?.title ?? 'Spotify library');
		} catch (cause) {
			openError = String(cause);
		} finally {
			if (resolvingId === item.id) resolvingId = null;
		}
	}

	const pill = 'ot-press inline-flex min-h-10 items-center justify-center gap-2 rounded-pill border-[0.75px] border-quaternary px-4 py-1.5 type-callout-emphasized transition-colors';
</script>

<PageTitle title="Spotify library" back={{ href: '/library', label: 'Library' }} />

<div class="mx-(--body-gutter) mt-2 max-w-[720px] pb-8">
	{#if !spotify.loaded}
		<ListSkeleton variant="tracks" count={6} label="Loading Spotify" />
	{:else if !spotify.account?.profile}
		<div class="mt-6 flex flex-col items-start gap-3">
			<p class="type-body-tall text-secondary">
				{spotify.account && !spotify.account.configured
					? 'Spotify sign-in is an ongoing feature and is optional for now.'
					: 'Connect your Spotify account to browse your library (optional).'}
			</p>
			<a href="/settings" class="{pill} bg-quinary text-primary hover:bg-quaternary">Account settings</a>
		</div>
	{:else}
		<div class="mt-4 flex items-center justify-between gap-4">
			<img src="/spotify-logo-white.png" alt="Spotify" class="h-6 w-auto object-contain" />
			<a href="/settings" class="ot-link min-w-0 truncate type-callout text-secondary hover:text-primary" aria-label="{spotify.account.profile.display_name || 'Connected account'}, Spotify account settings">
				{spotify.account.profile.display_name || 'Connected account'}
			</a>
		</div>

		{#if collection}
			<div class="mt-5">
				<button type="button" class="ot-link inline-flex min-h-10 items-center gap-2 type-callout-emphasized text-secondary" onclick={() => void closeCollection()}>
					<ArrowLeft size={16} /> {collection.kind === 'playlist' ? 'Back to playlists' : 'Back to albums'}
				</button>
				<h2 class="mt-2 break-words type-title-2-emphasized" tabindex="-1" bind:this={heading}>{collection.title}</h2>
				<a href={collection.url} class="ot-link inline-flex min-h-10 items-center gap-1.5 type-callout-emphasized text-key" rel="noreferrer" onclick={(event) => collection && void open(event, collection)}>
					Open in Spotify <ArrowUpRight size={15} />
				</a>
			</div>
		{:else}
			<div class="mt-5 flex flex-wrap gap-2" role="group" aria-label="Spotify library sections">
				{#each sections as section (section.id)}
					<button
						type="button"
						id="spotify-filter-{section.id}"
						class="{pill} {selected === section.id ? 'bg-pill-bg text-pill' : 'bg-quinary text-primary hover:bg-quaternary'}"
						aria-pressed={selected === section.id}
						onclick={() => (selected = section.id)}
					>{section.label}</button>
				{/each}
			</div>
		{/if}

		{#if openError}<p class="mt-3 type-callout text-secondary" role="alert">{openError}</p>{/if}
		{#if loading && items.length === 0}
			<ListSkeleton variant="tracks" count={6} label="Loading Spotify items" />
		{:else if error && items.length === 0}
			<PageState title="Couldn’t load Spotify library" detail={error} onretry={() => void load(selected, collection, failedOffset)} />
		{:else if items.length === 0 && nextOffset === null}
			<PageState title={collection ? 'No available items' : 'Nothing saved here'} />
		{:else}
			<ul class="mt-4 divide-y divide-quaternary border-y border-quaternary">
				{#each items as item}
					<li class="flex min-h-14 items-center gap-2 py-1">
						{#if item.kind === 'playlist' || item.kind === 'album'}
							<button type="button" class="ot-link flex min-h-11 min-w-0 flex-1 items-center gap-3 text-start" onclick={() => void browse(item)}>
								<ListMusic size={19} class="shrink-0 text-secondary" />
								<span class="min-w-0">
									<span class="block truncate type-body-emphasized">{item.title}</span>
									{#if item.subtitle}<span class="block truncate type-callout text-secondary">{item.subtitle}</span>{/if}
								</span>
							</button>
							<a href={item.url} rel="noreferrer" class="ot-link grid size-11 shrink-0 place-items-center text-secondary" aria-label="Open {item.title} in Spotify" onclick={(event) => void open(event, item)}>
								<ArrowUpRight size={18} />
							</a>
						{:else if item.kind === 'track'}
							<button type="button" class="ot-link flex min-h-11 min-w-0 flex-1 items-center gap-3 text-start" disabled={resolvingId === item.id} onclick={() => void playTrack(item)}>
								{#if resolvingId === item.id}
									<LoaderCircle size={18} class="shrink-0 animate-spin text-key" />
								{:else}
									<Play size={18} class="shrink-0 text-secondary" />
								{/if}
								<span class="min-w-0">
									<span class="block truncate type-body-emphasized">{item.title}</span>
									{#if item.subtitle}<span class="block truncate type-callout text-secondary">{item.subtitle}</span>{/if}
								</span>
							</button>
							<a href={item.url} rel="noreferrer" class="ot-link grid size-11 shrink-0 place-items-center text-secondary" aria-label="Open {item.title} in Spotify" onclick={(event) => void open(event, item)}>
								<ArrowUpRight size={18} />
							</a>
						{:else}
							<a href={item.url} rel="noreferrer" class="ot-link flex min-h-11 min-w-0 flex-1 items-center justify-between gap-3" aria-label="Open {item.title} in Spotify" onclick={(event) => void open(event, item)}>
								<span class="min-w-0">
									<span class="block truncate type-body-emphasized">{item.title}</span>
									{#if item.subtitle}<span class="block truncate type-callout text-secondary">{item.subtitle}</span>{/if}
								</span>
								<ArrowUpRight size={18} class="me-3 shrink-0 text-secondary" />
							</a>
						{/if}
					</li>
				{/each}
			</ul>
			{#if error}<p class="mt-3 type-callout text-secondary" role="alert">{error}</p>{/if}
			{#if nextOffset !== null}
				<button type="button" class="{pill} mt-4 bg-quinary text-primary hover:bg-quaternary" disabled={loading} onclick={() => nextOffset !== null && void load(selected, collection, nextOffset)}>
					{loading ? 'Loading…' : error ? 'Try again' : 'Load more'}
				</button>
			{/if}
		{/if}
	{/if}
</div>
