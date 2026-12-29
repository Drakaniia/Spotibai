<script lang="ts">
	import AlertCircle from '@lucide/svelte/icons/alert-circle';
	import Download from '@lucide/svelte/icons/download';
	import FolderPlus from '@lucide/svelte/icons/folder-plus';
	import HardDrive from '@lucide/svelte/icons/hard-drive';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import Artwork from '$lib/components/Artwork.svelte';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import MoreButton from '$lib/components/music/MoreButton.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import { seeAllGrid } from '$lib/components/music/shelf';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackList from '$lib/components/TrackList.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, type Track } from '$lib/ipc';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { downloads, formatBytes } from '$lib/state/downloads.svelte';
	import { player } from '$lib/state/player.svelte';

	const doneTracks = $derived(downloads.doneEntries.map((e) => e.track));
	const lists = $derived(downloads.snapshot.lists);
	const active = $derived(downloads.activeEntries);
	const failed = $derived(downloads.failedEntries);

	let localTracks = $state<Track[]>([]);
	let showLocalAdd = $state(false);
	let localPathInput = $state('');
	let localBusy = $state(false);
	let localError = $state<string | null>(null);

	const isEmpty = $derived(
		doneTracks.length === 0 &&
			lists.length === 0 &&
			active.length === 0 &&
			failed.length === 0 &&
			localTracks.length === 0
	);

	$effect(() => {
		void api
			.localAudioList()
			.then((rows) => (localTracks = rows))
			.catch(() => {});
	});

	async function importLocalPaths(e: SubmitEvent) {
		e.preventDefault();
		const paths = localPathInput
			.split(/\r?\n/)
			.map((line) => line.trim())
			.filter(Boolean);
		if (paths.length === 0) return;
		localBusy = true;
		localError = null;
		try {
			localTracks = await api.localAudioImport(paths);
			localPathInput = '';
			showLocalAdd = false;
		} catch (err) {
			localError = String(err);
		} finally {
			localBusy = false;
		}
	}

	async function removeLocalTrack(videoId: string) {
		await api.localAudioRemove(videoId);
		localTracks = localTracks.filter((t) => t.videoId !== videoId);
	}

	const listHref = (kind: string, id: string) =>
		kind === 'album' ? `/album/${encodeURIComponent(id)}` : `/playlist/${encodeURIComponent(id)}`;

	function openListMenu(list: (typeof lists)[number], summary: { done: number; total: number }, e: MouseEvent) {
		const key = `dl:${list.id}`;
		if (contextMenu.isOpen(key) && e.type !== 'contextmenu') return contextMenu.close();
		contextMenu.openItem(
			{
				kind: list.kind === 'album' ? 'album' : 'playlist',
				id: list.id,
				title: list.title,
				subtitle: `${summary.done}/${summary.total} downloaded`,
				artists: [],
				album: null,
				thumbnail: list.thumbnail,
				wide: false,
				durationSec: null,
				explicit: false
			},
			e,
			key
		);
	}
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

<div class="mx-(--body-gutter) mt-3 flex flex-wrap items-center gap-2.5">
	<a
		href="/library/offline-backup"
		class="ot-press inline-flex min-h-9 items-center gap-2 rounded-pill border-[0.75px] border-quaternary bg-quinary px-3.5 py-1.5 type-callout-emphasized text-primary hover:bg-quaternary"
	>
		<HardDrive size={15} class="text-key" />
		<span>Offline Backup</span>
	</a>
	<button
		type="button"
		class="ot-press inline-flex min-h-9 items-center gap-2 rounded-pill border-[0.75px] border-quaternary bg-quinary px-3.5 py-1.5 type-callout-emphasized text-primary hover:bg-quaternary"
		onclick={() => (showLocalAdd = !showLocalAdd)}
	>
		<FolderPlus size={15} class="text-key" />
		<span>Add local FLAC / audio</span>
	</button>
</div>

{#if showLocalAdd}
	<form class="mx-(--body-gutter) mt-3 flex max-w-xl flex-col gap-2 rounded-card border-[0.75px] border-quaternary bg-quinary/40 p-3.5" onsubmit={importLocalPaths}>
		<label class="type-callout-emphasized text-primary" for="local-audio-paths">
			Audio file or folder paths (FLAC, WAV, M4A, MP3, OGG, Opus)
		</label>
		<textarea
			id="local-audio-paths"
			rows="2"
			bind:value={localPathInput}
			placeholder="Paste a file or music folder path (one per line)"
			class="w-full resize-none rounded-[10px] bg-quaternary px-3 py-2 type-callout text-primary placeholder:text-tertiary focus:outline-none"
		></textarea>
		{#if localError}
			<p role="alert" class="type-caption text-red">{localError}</p>
		{/if}
		<div class="flex justify-end gap-2">
			<button type="button" class="ot-link type-callout text-secondary" onclick={() => (showLocalAdd = false)}>
				Cancel
			</button>
			<button
				type="submit"
				disabled={localBusy || !localPathInput.trim()}
				class="ot-press rounded-pill bg-key px-4 py-1.5 type-callout-emphasized text-white disabled:opacity-45"
			>
				{localBusy ? 'Scanning…' : 'Import'}
			</button>
		</div>
	</form>
{/if}

{#if !downloads.loaded}
	<ListSkeleton variant="tracks" label="Loading downloads" />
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
					<li
						class="group/dlcard relative"
						oncontextmenu={(e) => {
							e.preventDefault();
							openListMenu(list, summary, e);
						}}
					>
						<a href={listHref(list.kind, list.id)} class="ot-lockup-art block min-w-0 rounded-artwork-md">
							<Artwork src={list.thumbnail} width={180} radius="var(--radius-artwork-medium)" />
						</a>
						<button
							class="absolute top-2 right-2 grid size-7 place-items-center rounded-full bg-media-chip text-white opacity-0 transition-opacity group-hover/dlcard:opacity-100 focus-visible:opacity-100"
							aria-label="Remove {list.title} from downloads"
							title="Remove downloaded {list.kind}"
							onclick={() => void downloads.removeList(list.id)}
						>
							<Trash2 size={14} />
						</button>
						<MoreButton
							label="More options for {list.title}"
							open={contextMenu.isOpen(`dl:${list.id}`)}
							class="absolute top-2 left-2 bg-media-chip text-white hover:bg-media-chip-hover hover:text-white group-hover/dlcard:opacity-100 group-has-focus-visible/dlcard:opacity-100"
							onclick={(e) => openListMenu(list, summary, e)}
						/>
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
			<TrackList tracks={doneTracks}>
				{#snippet children(track)}
					<TrackRow {track} onplay={() => player.play(track, doneTracks, 'Downloads')} />
				{/snippet}
			</TrackList>
		</section>
	{/if}

	{#if localTracks.length > 0}
		<section class="pt-6 pb-8" aria-label="Local audio files">
			<div class="mx-(--body-gutter) mb-3 flex items-center justify-between gap-2">
				<h2 class="flex items-center gap-2 type-title-2-emphasized">
					<HardDrive size={18} class="text-key" />
					<span>Local Lossless &amp; Audio ({localTracks.length})</span>
				</h2>
				<button
					type="button"
					class="ot-press inline-flex h-8 items-center gap-1.5 rounded-pill bg-pill-bg px-3.5 type-caption-emphasized text-pill"
					onclick={() => player.play(localTracks[0]!, localTracks, 'Local Audio')}
				>
					<PlayIcon size={13} />
					<span>Play all</span>
				</button>
			</div>
			<TrackList tracks={localTracks}>
				{#snippet children(track)}
					<div class="flex items-center">
						<div class="min-w-0 flex-1">
							<TrackRow {track} onplay={() => player.play(track, localTracks, 'Local Audio')} />
						</div>
						<button
							type="button"
							class="ot-link ms-2 flex-none p-2 text-tertiary hover:text-red"
							aria-label="Remove {track.title}"
							onclick={() => void removeLocalTrack(track.videoId)}
						>
							<Trash2 size={15} />
						</button>
					</div>
				{/snippet}
			</TrackList>
		</section>
	{/if}
{/if}
