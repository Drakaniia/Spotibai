<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Play from '@lucide/svelte/icons/play';
	import Plus from '@lucide/svelte/icons/plus';
	import { page } from '$app/state';
	import Artwork from '$lib/components/Artwork.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { api, type EpisodeProgress, type PodcastShowPage } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const browseId = $derived(decodeURIComponent(page.params.id ?? ''));
	let data = $state<PodcastShowPage | null>(null);
	let subscribed = $state(false);
	let progressById = $state(new Map<string, EpisodeProgress>());
	let loading = $state(true);
	let loadingMore = $state(false);
	let error = $state<string | null>(null);

	async function load(id: string) {
		if (!id) return;
		loading = true;
		error = null;
		try {
			const [showPage, isSub, prog] = await Promise.all([
				api.getPodcastShow(id),
				api.isPodcastSubscribed(id),
				api.listPodcastProgress()
			]);
			data = showPage;
			subscribed = isSub;
			progressById = new Map(prog.map((p) => [p.episode.videoId, p]));
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void load(browseId);
	});

	async function toggleFollow() {
		if (!data) return;
		try {
			subscribed = await api.togglePodcastSubscription(data.show);
		} catch (e) {
			error = String(e);
		}
	}

	async function loadMore() {
		if (!data?.continuation || loadingMore) return;
		loadingMore = true;
		try {
			const more = await api.getPodcastMoreEpisodes(data.show, data.continuation);
			data = {
				...data,
				episodes: [...data.episodes, ...more.episodes],
				continuation: more.continuation
			};
		} catch (e) {
			error = String(e);
		} finally {
			loadingMore = false;
		}
	}
</script>

{#if loading && !data}
	<ListSkeleton variant="detail" label="Loading podcast" />
{:else if error && !data}
	<PageState title="Couldn’t load show" detail={error} onretry={() => void load(browseId)} />
{:else if data}
	<header class="mx-(--body-gutter) mt-4 flex flex-col gap-5 sm:flex-row sm:items-end">
		<Artwork
			src={data.show.thumbnailUrl}
			width={400}
			eager
			class="!w-44 flex-none self-center rounded-artwork-lg sm:!w-52 sm:self-auto"
		/>
		<div class="min-w-0 flex-1">
			<p class="type-callout-emphasized text-key">Podcast</p>
			<h1 class="mt-1 type-title-1-emphasized text-primary">{data.show.title}</h1>
			{#if data.show.author}
				<p class="mt-1 type-body text-secondary">{data.show.author}</p>
			{/if}
			{#if data.show.description}
				<p class="mt-2 line-clamp-3 type-callout text-secondary">{data.show.description}</p>
			{/if}
			<div class="mt-4 flex flex-wrap items-center gap-2.5">
				{#if data.episodes[0]}
					<button
						type="button"
						onclick={() => data?.episodes[0] && player.playPodcastEpisode(data.episodes[0])}
						class="ot-press inline-flex items-center gap-2 rounded-full bg-key px-5 py-2 type-body-emphasized text-white"
					>
						<Play size={16} fill="currentColor" />
						Latest episode
					</button>
				{/if}
				<button
					type="button"
					onclick={toggleFollow}
					class="ot-press inline-flex items-center gap-2 rounded-full px-4 py-2 type-body-emphasized {subscribed
						? 'bg-quinary text-primary'
						: 'bg-quaternary text-primary'}"
				>
					{#if subscribed}
						<Check size={16} /> Following
					{:else}
						<Plus size={16} /> Follow
					{/if}
				</button>
			</div>
		</div>
	</header>

	<section class="mx-(--body-gutter) mt-7 pb-8">
		<h2 class="mb-3 type-title-2-emphasized">Episodes</h2>
		{#if data.episodes.length === 0}
			<p class="type-body text-secondary">No episodes listed for this show.</p>
		{:else}
			<div class="flex flex-col divide-y divide-white/5">
				{#each data.episodes as ep (ep.videoId)}
					{@const prog = progressById.get(ep.videoId)}
					{@const pct = prog ? Math.round(prog.fraction * 100) : ep.playedPercent}
					<button
						type="button"
						onclick={() => player.playPodcastEpisode(ep)}
						class="ot-press flex items-start gap-3 py-3 text-left"
					>
						<Artwork src={ep.thumbnailUrl ?? data.show.thumbnailUrl} width={96} class="!w-13 flex-none rounded-artwork-sm" />
						<div class="min-w-0 flex-1">
							<p class="type-body-emphasized text-primary">{ep.title}</p>
							{#if ep.description}
								<p class="mt-0.5 line-clamp-2 type-callout text-secondary">{ep.description}</p>
							{/if}
							<p class="mt-1 type-caption text-tertiary">
								{#if ep.published}{ep.published}{/if}
								{#if ep.published && ep.durationText} · {/if}
								{#if ep.durationText}{ep.durationText}{/if}
								{#if prog?.finished} · Played{/if}
							</p>
							{#if pct > 0 && !prog?.finished}
								<div class="mt-1.5 h-1 w-32 overflow-hidden rounded-full bg-quaternary">
									<div class="h-full rounded-full bg-key" style="width: {pct}%"></div>
								</div>
							{/if}
						</div>
						<span class="grid size-9 flex-none place-items-center rounded-full bg-quinary text-primary">
							<Play size={16} fill="currentColor" />
						</span>
					</button>
				{/each}
			</div>

			{#if data.continuation}
				<div class="mt-4 flex justify-center">
					<button
						type="button"
						disabled={loadingMore}
						onclick={loadMore}
						class="ot-press rounded-full bg-quinary px-5 py-2 type-body-emphasized text-primary disabled:opacity-50"
					>
						{loadingMore ? 'Loading…' : 'Load more episodes'}
					</button>
				</div>
			{/if}
		{/if}
	</section>
{/if}
