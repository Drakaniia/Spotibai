<script lang="ts">
	import Play from '@lucide/svelte/icons/play';
	import Search from '@lucide/svelte/icons/search';
	import X from '@lucide/svelte/icons/x';
	import Artwork from '$lib/components/Artwork.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import {
		api,
		PODCAST_TOPICS,
		type EpisodeProgress,
		type PodcastEpisode,
		type PodcastHome,
		type PodcastShow
	} from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	let home = $state<PodcastHome | null>(null);
	let subscribed = $state<PodcastShow[]>([]);
	let progress = $state<EpisodeProgress[]>([]);
	let latest = $state<PodcastEpisode[]>([]);
	let loading = $state(true);
	let error = $state<string | null>(null);

	let query = $state('');
	let activeTopic = $state<string | null>(null);
	let searching = $state(false);
	let showResults = $state<PodcastShow[]>([]);
	let episodeResults = $state<PodcastEpisode[]>([]);

	const inProgress = $derived(progress.filter((p) => !p.finished && p.positionMs >= 30_000));
	const progressById = $derived(new Map(progress.map((p) => [p.episode.videoId, p])));
	const showingSearch = $derived(query.trim().length > 0 || activeTopic !== null);

	async function loadAll() {
		loading = true;
		error = null;
		try {
			const [h, subs, prog] = await Promise.all([
				api.getPodcastHome(),
				api.listSubscribedPodcasts(),
				api.listPodcastProgress()
			]);
			home = h;
			subscribed = subs;
			progress = prog;
			if (subs.length > 0) {
				api.getPodcastLatestEpisodes(3).then((eps) => (latest = eps)).catch(() => {});
			} else {
				latest = [];
			}
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void loadAll();
	});

	async function runSearch(term: string, topic: string | null = null) {
		const trimmed = term.trim();
		activeTopic = topic;
		if (!trimmed) {
			showResults = [];
			episodeResults = [];
			return;
		}
		searching = true;
		try {
			const [shows, episodes] = await Promise.all([
				api.searchPodcastShows(trimmed),
				topic ? Promise.resolve<PodcastEpisode[]>([]) : api.searchPodcastEpisodes(trimmed)
			]);
			showResults = shows;
			episodeResults = episodes;
		} catch (e) {
			error = String(e);
		} finally {
			searching = false;
		}
	}

	function selectTopic(topic: string) {
		if (activeTopic === topic) {
			activeTopic = null;
			query = '';
			showResults = [];
			episodeResults = [];
			return;
		}
		query = '';
		void runSearch(topic, topic);
	}

	function clearSearch() {
		query = '';
		activeTopic = null;
		showResults = [];
		episodeResults = [];
	}

	function formatRemaining(p: EpisodeProgress): string {
		if (p.durationMs <= 0) return `${Math.floor(p.positionMs / 60_000)} min in`;
		const leftMin = Math.max(1, Math.round((p.durationMs - p.positionMs) / 60_000));
		return `${leftMin} min left`;
	}
</script>

<PageTitle title="Podcasts" />

<form
	class="mx-(--body-gutter) mt-4 flex items-center gap-2 rounded-full bg-quinary px-3.5 py-2"
	onsubmit={(e) => {
		e.preventDefault();
		void runSearch(query, null);
	}}
>
	<Search size={18} class="flex-none text-secondary" />
	<input
		type="search"
		bind:value={query}
		placeholder="Search shows or episodes"
		aria-label="Search podcasts"
		class="min-w-0 flex-1 bg-transparent type-body text-primary placeholder:text-tertiary focus:outline-none"
	/>
	{#if showingSearch}
		<button
			type="button"
			onclick={clearSearch}
			aria-label="Clear search"
			class="grid size-7 place-items-center rounded-full text-secondary hover:text-primary"
		>
			<X size={16} />
		</button>
	{/if}
</form>

<div class="mx-(--body-gutter) mt-3 flex gap-2 overflow-x-auto pb-1">
	{#each PODCAST_TOPICS as topic (topic)}
		<button
			type="button"
			onclick={() => selectTopic(topic)}
			class="ot-press flex-none rounded-full px-3.5 py-1.5 type-callout-emphasized transition-colors {activeTopic === topic
				? 'bg-key text-white'
				: 'bg-quinary text-secondary hover:text-primary'}"
		>
			{topic}
		</button>
	{/each}
</div>

{#if showingSearch}
	{#if searching}
		<ListSkeleton variant="grid" label="Searching podcasts" />
	{:else if showResults.length === 0 && episodeResults.length === 0}
		<PageState title="No podcasts found" detail="Try another show name, topic, or episode title." />
	{:else}
		{#if showResults.length > 0}
			<section class="mx-(--body-gutter) pt-6">
				<h2 class="mb-3 type-title-2-emphasized">{activeTopic ? `${activeTopic} shows` : 'Shows'}</h2>
				<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
					{#each showResults as show (show.browseId)}
						<a href="/podcast/{encodeURIComponent(show.browseId)}" class="ot-press group flex flex-col gap-2">
							<Artwork src={show.thumbnailUrl} width={320} class="rounded-artwork-lg" />
							<div class="min-w-0">
								<p class="truncate type-body-emphasized text-primary">{show.title}</p>
								{#if show.author}<p class="truncate type-callout text-secondary">{show.author}</p>{/if}
							</div>
						</a>
					{/each}
				</div>
			</section>
		{/if}

		{#if episodeResults.length > 0}
			<section class="mx-(--body-gutter) pt-6">
				<h2 class="mb-3 type-title-2-emphasized">Episodes</h2>
				<div class="flex flex-col divide-y divide-white/5">
					{#each episodeResults as ep (ep.videoId)}
						<button
							type="button"
							onclick={() => player.playPodcastEpisode(ep)}
							class="ot-press flex items-center gap-3 py-2.5 text-left"
						>
							<Artwork src={ep.thumbnailUrl} width={96} class="!w-13 flex-none rounded-artwork-sm" />
							<div class="min-w-0 flex-1">
								<p class="truncate type-body-emphasized text-primary">{ep.title}</p>
								<p class="truncate type-callout text-secondary">
									{ep.showTitle}{#if ep.published} · {ep.published}{/if}{#if ep.durationText} · {ep.durationText}{/if}
								</p>
							</div>
							<span class="grid size-9 flex-none place-items-center rounded-full bg-quinary text-primary">
								<Play size={16} fill="currentColor" />
							</span>
						</button>
					{/each}
				</div>
			</section>
		{/if}
	{/if}
{:else if loading && !home}
	<ListSkeleton variant="shelf" label="Loading podcasts" />
{:else if error && !home}
	<PageState title="Couldn’t load Podcasts" detail={error} onretry={() => void loadAll()} />
{:else}
	{#if inProgress.length > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">Continue listening</h2>
			<div class="flex flex-col gap-2">
				{#each inProgress as item (item.episode.videoId)}
					<button
						type="button"
						onclick={() => player.playPodcastEpisode(item.episode)}
						class="ot-press flex items-center gap-3 rounded-artwork-lg bg-quinary p-3 text-left"
					>
						<Artwork src={item.episode.thumbnailUrl} width={96} class="!w-14 flex-none rounded-artwork-sm" />
						<div class="min-w-0 flex-1">
							<p class="truncate type-body-emphasized text-primary">{item.episode.title}</p>
							<p class="truncate type-callout text-secondary">{item.episode.showTitle} · {formatRemaining(item)}</p>
							<div class="mt-1.5 h-1 w-full overflow-hidden rounded-full bg-quaternary">
								<div class="h-full rounded-full bg-key" style="width: {Math.round(item.fraction * 100)}%"></div>
							</div>
						</div>
						<span class="grid size-9 flex-none place-items-center rounded-full bg-key text-white">
							<Play size={16} fill="currentColor" />
						</span>
					</button>
				{/each}
			</div>
		</section>
	{/if}

	{#if subscribed.length > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">Following</h2>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
				{#each subscribed as show (show.browseId)}
					<a href="/podcast/{encodeURIComponent(show.browseId)}" class="ot-press flex flex-col gap-2">
						<Artwork src={show.thumbnailUrl} width={320} class="rounded-artwork-lg" />
						<div class="min-w-0">
							<p class="truncate type-body-emphasized text-primary">{show.title}</p>
							{#if show.author}<p class="truncate type-callout text-secondary">{show.author}</p>{/if}
						</div>
					</a>
				{/each}
			</div>
		</section>
	{/if}

	{#if latest.length > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">New episodes</h2>
			<div class="flex flex-col divide-y divide-white/5">
				{#each latest as ep (ep.videoId)}
					{@const prog = progressById.get(ep.videoId)}
					<button
						type="button"
						onclick={() => player.playPodcastEpisode(ep)}
						class="ot-press flex items-center gap-3 py-2.5 text-left"
					>
						<Artwork src={ep.thumbnailUrl} width={96} class="!w-13 flex-none rounded-artwork-sm" />
						<div class="min-w-0 flex-1">
							<p class="truncate type-body-emphasized text-primary">{ep.title}</p>
							<p class="truncate type-callout text-secondary">
								{ep.showTitle}{#if ep.published} · {ep.published}{/if}{#if ep.durationText} · {ep.durationText}{/if}
							</p>
							{#if prog && prog.fraction > 0}
								<div class="mt-1 h-1 w-28 overflow-hidden rounded-full bg-quaternary">
									<div class="h-full rounded-full bg-key" style="width: {Math.round(prog.fraction * 100)}%"></div>
								</div>
							{/if}
						</div>
						<span class="grid size-9 flex-none place-items-center rounded-full bg-quinary text-primary">
							<Play size={16} fill="currentColor" />
						</span>
					</button>
				{/each}
			</div>
		</section>
	{/if}

	{#if (home?.popular.length ?? 0) > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">Popular episodes</h2>
			<div class="flex flex-col divide-y divide-white/5">
				{#each home?.popular ?? [] as ep (ep.videoId)}
					<button
						type="button"
						onclick={() => player.playPodcastEpisode(ep)}
						class="ot-press flex items-center gap-3 py-2.5 text-left"
					>
						<Artwork src={ep.thumbnailUrl} width={96} class="!w-13 flex-none rounded-artwork-sm" />
						<div class="min-w-0 flex-1">
							<p class="truncate type-body-emphasized text-primary">{ep.title}</p>
							<p class="truncate type-callout text-secondary">
								{ep.showTitle}{#if ep.published} · {ep.published}{/if}{#if ep.durationText} · {ep.durationText}{/if}
							</p>
						</div>
						<span class="grid size-9 flex-none place-items-center rounded-full bg-quinary text-primary">
							<Play size={16} fill="currentColor" />
						</span>
					</button>
				{/each}
			</div>
		</section>
	{/if}

	{#if (home?.shows.length ?? 0) > 0}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">Suggested shows</h2>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
				{#each home?.shows ?? [] as show (show.browseId)}
					<a href="/podcast/{encodeURIComponent(show.browseId)}" class="ot-press flex flex-col gap-2">
						<Artwork src={show.thumbnailUrl} width={320} class="rounded-artwork-lg" />
						<div class="min-w-0">
							<p class="truncate type-body-emphasized text-primary">{show.title}</p>
							{#if show.author}<p class="truncate type-callout text-secondary">{show.author}</p>{/if}
						</div>
					</a>
				{/each}
			</div>
		</section>
	{/if}

	{#each home?.more ?? [] as group (group.topic)}
		<section class="mx-(--body-gutter) pt-6">
			<h2 class="mb-3 type-title-2-emphasized">{group.topic}</h2>
			<div class="grid grid-cols-2 gap-3 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5">
				{#each group.shows as show (show.browseId)}
					<a href="/podcast/{encodeURIComponent(show.browseId)}" class="ot-press flex flex-col gap-2">
						<Artwork src={show.thumbnailUrl} width={320} class="rounded-artwork-lg" />
						<div class="min-w-0">
							<p class="truncate type-body-emphasized text-primary">{show.title}</p>
							{#if show.author}<p class="truncate type-callout text-secondary">{show.author}</p>{/if}
						</div>
					</a>
				{/each}
			</div>
		</section>
	{/each}
{/if}
