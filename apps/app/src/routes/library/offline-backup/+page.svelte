<script lang="ts">
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Wifi from '@lucide/svelte/icons/wifi';
	import WifiOff from '@lucide/svelte/icons/wifi-off';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { api, type OfflineBackup } from '$lib/ipc';
	import { formatBytes } from '$lib/state/downloads.svelte';
	import { player } from '$lib/state/player.svelte';

	type OriginFilter = 'all' | 'downloaded' | 'cache' | 'local';

	let backup = $state<OfflineBackup | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let origin = $state<OriginFilter>('all');
	let artist = $state<string | null>(null);
	let online = $state(typeof navigator !== 'undefined' ? navigator.onLine : true);

	async function load() {
		loading = true;
		error = null;
		try {
			backup = await api.getOfflineBackup();
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	$effect(() => {
		void load();
	});

	$effect(() => {
		if (typeof window === 'undefined') return;
		const sync = () => (online = navigator.onLine);
		window.addEventListener('online', sync);
		window.addEventListener('offline', sync);
		return () => {
			window.removeEventListener('online', sync);
			window.removeEventListener('offline', sync);
		};
	});

	const filtered = $derived.by(() => {
		const items = backup?.tracks ?? [];
		return items.filter((item) => {
			if (origin === 'downloaded' && item.origin !== 'download' && item.origin !== 'smart') return false;
			if (origin === 'cache' && item.origin !== 'cache') return false;
			if (origin === 'local' && item.origin !== 'local') return false;
			if (artist) {
				const match = item.track.artists.some((a) => a.name.toLowerCase() === artist!.toLowerCase());
				if (!match) return false;
			}
			return true;
		});
	});

	const playableTracks = $derived(filtered.map((item) => item.track));

	const originLabel = (o: string) =>
		o === 'download' ? 'Downloaded' : o === 'smart' ? 'Smart' : o === 'local' ? 'Local' : 'Cached';
</script>

<header class="flex items-end justify-between pe-(--body-gutter)">
	<PageTitle title="Offline Backup" back={{ href: '/library', label: 'Library' }} />
	<div class="flex items-center gap-2 pb-1">
		<button
			class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
			aria-label="Refresh Offline Backup"
			onclick={() => void load()}
		>
			<RefreshCw size={16} class={loading ? 'animate-spin' : ''} />
		</button>
		{#if playableTracks.length > 0}
			<button
				class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
				aria-label="Shuffle Offline Backup"
				onclick={() => player.shufflePlay(playableTracks, 'Offline Backup')}
			>
				<Shuffle size={17} />
			</button>
			<button
				class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill bg-pill-bg px-4 type-callout-emphasized text-pill hover:brightness-110"
				onclick={() => player.play(playableTracks[0]!, playableTracks, 'Offline Backup')}
			>
				<PlayIcon size={15} />
				<span>Play</span>
			</button>
		{/if}
	</div>
</header>

<div class="mx-(--body-gutter) mt-1.5 flex flex-wrap items-center gap-2 type-callout text-secondary">
	<span
		class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[12px] font-medium {online
			? 'bg-quinary text-secondary'
			: 'bg-key/20 text-key'}"
	>
		{#if online}<Wifi size={13} /> Online{:else}<WifiOff size={13} /> Offline mode{/if}
	</span>
	{#if backup}
		<span>
			{backup.tracks.length} ready offline · {formatBytes(backup.totalBytes)} · zero extra data
		</span>
	{/if}
</div>

{#if loading && !backup}
	<ListSkeleton variant="tracks" label="Loading offline backup" />
{:else if error}
	<PageState title="Couldn’t build Offline Backup" detail={error} onretry={() => void load()} />
{:else if !backup || backup.tracks.length === 0}
	<PageState
		title="Offline Backup is empty"
		detail="Songs you listen to are cached automatically, and downloads or local FLAC files appear here too."
	/>
{:else}
	<div class="mx-(--body-gutter) mt-4 flex flex-wrap items-center gap-2" role="radiogroup" aria-label="Filter by source">
		{#each [
			['all', `All (${backup.tracks.length})`],
			['downloaded', `Downloaded (${backup.downloadedCount})`],
			['cache', `Cached (${backup.cachedCount})`],
			['local', `Local (${backup.localCount})`]
		] as [value, label] (value)}
			<button
				role="radio"
				aria-checked={origin === value}
				onclick={() => (origin = value as OriginFilter)}
				class="ot-press rounded-pill px-3.5 py-1.5 type-callout-emphasized transition-colors {origin === value
					? 'bg-pill-bg text-pill'
					: 'bg-quinary text-secondary hover:bg-quaternary hover:text-primary'}"
			>
				{label}
			</button>
		{/each}
	</div>

	{#if backup.artists.length > 0}
		<div class="mx-(--body-gutter) mt-3 flex flex-wrap items-center gap-1.5" aria-label="Filter by artist">
			{#if artist}
				<button
					type="button"
					onclick={() => (artist = null)}
					class="ot-press rounded-pill border border-key/40 bg-key/15 px-3 py-1 type-caption-emphasized text-key"
				>
					{artist} ×
				</button>
			{/if}
			{#each backup.artists as name (name)}
				{#if name !== artist}
					<button
						type="button"
						onclick={() => (artist = name)}
						class="ot-press rounded-pill bg-quinary px-3 py-1 type-caption text-secondary hover:bg-quaternary hover:text-primary"
					>
						{name}
					</button>
				{/if}
			{/each}
		</div>
	{/if}

	{#if filtered.length === 0}
		<PageState title="No matching offline songs" detail="Try clearing the source or artist filter." />
	{:else}
		<section class="pt-4 pb-8" aria-label="Offline Backup songs">
			{#each filtered as item (item.track.videoId)}
				<div class="flex items-center">
					<div class="min-w-0 flex-1">
						<TrackRow
							track={item.track}
							onplay={() => player.play(item.track, playableTracks, 'Offline Backup')}
						/>
					</div>
					<span class="me-(--body-gutter) flex-none rounded-full bg-quinary px-2 py-0.5 text-[11px] font-medium text-tertiary">
						{originLabel(item.origin)}
					</span>
				</div>
			{/each}
		</section>
	{/if}
{/if}
