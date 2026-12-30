<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Plus from '@lucide/svelte/icons/plus';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import Artwork from '$lib/components/Artwork.svelte';
	import { api, type SavedItem } from '$lib/ipc';
	import { artistPicks, MAX_ARTIST_PICKS, starterArtists } from '$lib/features/onboarding/artists';

	let { picks, onpick }: { picks: SavedItem[]; onpick: (artist: SavedItem) => void } = $props();
	let query = $state('');
	let searchField = $state<HTMLInputElement>();
	let results = $state<SavedItem[]>([]);
	let related = $state<SavedItem[]>([]);
	let loading = $state(false);
	let failed = $state(false);
	let retry = $state(0);
	const term = $derived(query.trim());
	const latest = $derived(picks.at(-1));

	$effect(() => {
		void retry;
		const input = term;
		results = [];
		failed = false;
		loading = input.length > 0;
		if (!input.length) return;
		let active = true;
		const timer = setTimeout(() => {
			void api.searchCatalog(input).then((data) => {
				if (active) results = artistPicks([...data.artists, ...data.top]);
			}).catch(() => {
				if (active) failed = true;
			}).finally(() => {
				if (active) loading = false;
			});
		}, 250);
		return () => {
			active = false;
			clearTimeout(timer);
		};
	});

	$effect(() => {
		const artist = latest;
		related = [];
		if (!artist) return;
		let active = true;
		void api.getArtist(artist.id).then(({ shelves }) => {
			if (active) related = artistPicks(shelves.flatMap(({ items }) => items));
		}).catch(() => {});
		return () => { active = false; };
	});

	const suggestions = $derived(related.filter(({ id }) =>
		!starterArtists.some((artist) => artist.id === id) && !picks.some((artist) => artist.id === id)
	).slice(0, 4));
</script>

{#snippet artistGrid(artists: SavedItem[])}
	<ul class="artist-grid">
		{#each artists as artist (artist.id)}
			{@const selected = picks.some(({ id }) => id === artist.id)}
			<li>
				<button
					class="artist"
					aria-pressed={selected}
					disabled={!selected && picks.length >= MAX_ARTIST_PICKS}
					onclick={() => onpick(artist)}
				>
					<span class="portrait" aria-hidden="true">
						<span class="initial">{artist.title.slice(0, 1).toUpperCase()}</span>
						<span class="picture"><Artwork src={artist.thumbnail} width={144} radius="50%" eager /></span>
						<span class="badge">
							{#if selected}<Check size={13} strokeWidth={3} />{:else}<Plus size={13} strokeWidth={2.4} />{/if}
						</span>
					</span>
					<span class="artist-name">{artist.title}</span>
				</button>
			</li>
		{/each}
	</ul>
{/snippet}

<div class="artist-search">
	<Search size={18} aria-hidden="true" />
	<input type="search" aria-label="Search artists" placeholder="Search artists" bind:this={searchField} bind:value={query} />
	{#if query}
		<button class="clear-search" aria-label="Clear artist search" onclick={() => { query = ''; searchField?.focus(); }}>
			<X size={16} />
		</button>
	{/if}
</div>

{#if picks.length}
	<ul class="chosen" aria-label="Selected artists">
		{#each picks as pick (pick.id)}
			<li><button aria-label={'Remove ' + pick.title} onclick={() => onpick(pick)}>{pick.title}<X size={13} /></button></li>
		{/each}
	</ul>
{/if}

{#if term}
	{#if loading}
		<p class="status" role="status">Searching artists…</p>
	{:else if failed}
		<p class="status" role="status">Couldn’t load artists. <button class="retry" onclick={() => retry++}>Try again</button></p>
	{:else if results.length}
		{@render artistGrid(results.slice(0, 16))}
	{:else}
		<p class="status" role="status">No artists found. Try another name.</p>
	{/if}
{:else}
	{@render artistGrid(starterArtists)}
	{#if latest && suggestions.length}
		<h2 class="suggestion-title">Similar to {latest.title}</h2>
		{@render artistGrid(suggestions)}
	{/if}
{/if}

<style>
	.artist-search { display: flex; align-items: center; gap: 10px; width: 100%; min-height: 48px; padding-inline: 14px; border: 1px solid #ffffff20; border-radius: 13px; color: var(--ob-muted); background: #ffffff08; }
	.artist-search:focus-within { border-color: var(--ob-accent); }
	.artist-search input { appearance: none; width: 100%; min-width: 0; padding: 0; border: 0; background: transparent; color: var(--ob-text); font: inherit; outline: none; }
	.artist-search input::-webkit-search-cancel-button { display: none; }
	.artist-search input::placeholder { color: var(--ob-muted); }
	.clear-search { display: grid; min-width: 42px; min-height: 42px; margin-right: -10px; place-items: center; border-radius: 9px; }
	.artist-grid { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px 8px; width: 100%; margin-top: 14px; }
	.artist { display: grid; justify-items: center; align-content: start; gap: 8px; width: 100%; min-height: 72px; padding: 3px 2px; border-radius: 12px; }
	.artist:disabled { opacity: .5; }
	.portrait { position: relative; display: grid; place-items: center; width: min(100%, 76px); aspect-ratio: 1; border-radius: 50%; isolation: isolate; }
	.initial { position: absolute; inset: 0; z-index: 1; display: grid; place-items: center; border-radius: 50%; background: #3a2731; color: var(--ob-accent); font-size: 30px; font-weight: 700; }
	.picture { position: absolute; inset: 0; z-index: 2; width: 100%; }
	.picture :global(.artwork-stroke) { background: transparent; }
	.artist[aria-pressed='true'] .portrait { outline: 2px solid var(--ob-accent); outline-offset: 2px; }
	.badge { z-index: 3; position: absolute; right: -2px; bottom: -1px; display: grid; width: 23px; aspect-ratio: 1; place-items: center; border: 1px solid #ffffff29; border-radius: 50%; color: var(--ob-text); background: #261923; }
	.artist[aria-pressed='true'] .badge { border-color: var(--ob-accent); color: var(--ob-on-accent); background: var(--ob-accent); }
	.artist-name { max-width: 100%; color: var(--ob-muted); font-size: .76rem; line-height: 1.22; font-weight: 650; text-align: center; overflow-wrap: anywhere; }
	.chosen { display: flex; gap: 6px; width: 100%; overflow-x: auto; margin-top: 10px; }
	.chosen button { display: inline-flex; align-items: center; gap: 6px; min-height: 36px; padding-inline: 10px; border: 1px solid #f9d4ba42; border-radius: 99px; color: var(--ob-accent); white-space: nowrap; font-size: .76rem; }
	.suggestion-title { margin-top: 19px; color: var(--ob-muted); font-weight: 650; font-size: .92rem; }
	.status { padding-block: 20px; color: var(--ob-muted); font-size: .91rem; }
	.retry { margin-inline-start: 4px; color: var(--ob-accent); text-decoration: underline; }
	@media (min-width: 820px) {
		.artist-grid { gap: 14px 12px; }
		.artist-name { font-size: .825rem; }
	}
</style>
