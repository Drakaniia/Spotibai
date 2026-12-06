<script lang="ts">
	import AlertCircle from '@lucide/svelte/icons/alert-circle';
	import Download from '@lucide/svelte/icons/download';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import Artwork from '$lib/components/Artwork.svelte';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { downloads, formatBytes } from '$lib/state/downloads.svelte';
	import { player } from '$lib/state/player.svelte';

	const doneTracks = $derived(downloads.doneEntries.map((e) => e.track));
	const lists = $derived(downloads.snapshot.lists);
	const active = $derived(downloads.activeEntries);
	const failed = $derived(downloads.failedEntries);
	const isEmpty = $derived(doneTracks.length === 0 && lists.length === 0 && active.length === 0 && failed.length === 0);

	const listHref = (kind: string, id: string) =>
		kind === 'album' ? `/album/${encodeURIComponent(id)}` : `/playlist/${encodeURIComponent(id)}`;
</script>

<header class="flex items-end justify-between pe-(--body-gutter)">
	<PageTitle title="Downloads" back={{ href: '/library', label: 'Library' }} />
	{#if doneTracks.length > 0}
		<div class="flex items-center gap-2 pb-1">
			<button
				class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
				aria-label="Shuffle downloads"
				onclick={() => player.shufflePlay(doneTracks, 'Downloads')}
			>
				<Shuffle size={17} />
			</button>
			<button
				class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill bg-pill-bg px-4 type-callout-emphasized text-pill hover:brightness-110"
				onclick={() => player.play(doneTracks[0]!, doneTracks, 'Downloads')}
			>
				<PlayIcon size={15} />
				<span>Play</span>
			</button>
		</div>
	{/if}
</header>

<p class="mx-(--body-gutter) mt-1 type-callout text-secondary">
	{downloads.doneEntries.length} {downloads.doneEntries.length === 1 ? 'song' : 'songs'} · {formatBytes(downloads.snapshot.stats.downloadsBytes)}
	{#if downloads.snapshot.settings.exportCompatibleDownloads}
		· Exporting to Music/Spotibai
	{/if}
</p>

{#if !downloads.loaded}
	<PageState loading />
{:else if isEmpty}
	<PageState
		title="No downloads yet"
		detail="Download songs, albums, or playlists to listen offline."
	/>
{:else}
	{#if active.length > 0}
		<section class="mx-(--body-gutter) mt-5" aria-label="Downloading">
			<h2 class="mb-2.5 type-title-3-emphasized">In progress ({active.length})</h2>
			<div class="flex flex-col divide-y divide-divider rounded-card border-[0.75px] border-quaternary bg-quinary/40 px-3">
				{#each active as entry (entry.videoId)}
					{@const pct = entry.totalBytes && entry.totalBytes > 0 ? Math.round((entry.bytesDownloaded / entry.totalBytes) * 100) : null}
					<div class="flex items-center justify-between gap-3 py-2.5">
						<div class="flex min-w-0 items-center gap-2.5">
							<LoaderCircle size={16} class="shrink-0 animate-spin text-key" />
							<div class="min-w-0">
								<p class="truncate type-body text-primary">{entry.track.title}</p>
								<p class="truncate type-callout text-secondary">
									{entry.state === 'queued' ? 'Queued' : pct !== null ? `${pct}% · ${formatBytes(entry.bytesDownloaded)}` : formatBytes(entry.bytesDownloaded)}
								</p>
							</div>
						</div>
						<button
							class="ot-link shrink-0 type-callout text-secondary hover:text-primary"
							onclick={() => void downloads.removeTrack(entry.videoId)}
						>
							Cancel
						</button>
					</div>
				{/each}
			</div>
		</section>
	{/if}

	{#if failed.length > 0}
		<section class="mx-(--body-gutter) mt-5" aria-label="Failed downloads">
			<h2 class="mb-2.5 type-title-3-emphasized text-red">Failed ({failed.length})</h2>
			<div class="flex flex-col divide-y divide-divider rounded-card border-[0.75px] border-quaternary bg-quinary/40 px-3">
				{#each failed as entry (entry.videoId)}
					<div class="flex items-center justify-between gap-3 py-2.5">
						<div class="flex min-w-0 items-center gap-2.5">
							<AlertCircle size={16} class="shrink-0 text-red" />
							<div class="min-w-0">
								<p class="truncate type-body text-primary">{entry.track.title}</p>
								<p class="truncate type-callout text-secondary">{entry.error || 'Download failed'}</p>
							</div>
						</div>
						<div class="flex shrink-0 items-center gap-3">
							<button class="ot-link type-callout-emphasized text-key" onclick={() => void downloads.retryTrack(entry.videoId)}>
								Retry
							</button>
							<button class="ot-link type-callout text-secondary" onclick={() => void downloads.removeTrack(entry.videoId)}>
								Remove
							</button>
						</div>
					</div>
				{/each}
			</div>
		</section>
	{/if}

	{#if lists.length > 0}
		<section class="pt-5" aria-label="Downloaded albums and playlists">
			<h2 class="mx-(--body-gutter) mb-3 type-title-2-emphasized">Albums & Playlists</h2>
			<ul class="{seeAllGrid} ot-shelf">
				{#each lists as list (list.id)}
					{@const summary = downloads.listSummary(list.tracks)}
					<li class="group/dlcard relative">
						<a href={listHref(list.kind, list.id)} class="ot-lockup-art block min-w-0 rounded-artwork-md">
							<Artwork src={list.thumbnail} width={180} radius="var(--radius-artwork-medium)" />
						</a>
						<button
							class="absolute top-2 right-2 grid size-7 place-items-center rounded-full bg-[rgb(0_0_0/0.6)] text-white opacity-0 transition-opacity group-hover/dlcard:opacity-100 focus-visible:opacity-100"
							aria-label="Remove {list.title} from downloads"
							title="Remove downloaded {list.kind}"
							onclick={() => void downloads.removeList(list.id)}
						>
							<Trash2 size={14} />
						</button>
						<a href={listHref(list.kind, list.id)} class="mt-2 flex min-w-0 flex-col gap-px">
							<span class="truncate type-callout">{list.title}</span>
							<span class="truncate type-callout text-secondary">
								{summary.done}/{summary.total} downloaded
							</span>
						</a>
					</li>
				{/each}
			</ul>
		</section>
	{/if}

	{#if doneTracks.length > 0}
		<section class="pt-5" aria-label="Downloaded songs">
			<h2 class="mx-(--body-gutter) mb-3.5 flex items-center gap-2 type-title-2-emphasized">
				<Download size={18} class="text-key" />
				<span>Downloaded Songs</span>
			</h2>
			<div class="px-(--body-gutter)" role="list">
				{#each doneTracks as track (track.videoId)}
					<TrackRow {track} onplay={() => player.play(track, doneTracks, 'Downloads')} />
				{/each}
			</div>
		</section>
	{/if}
{/if}
