<script lang="ts">
	import { plural } from '$lib/format';
	import { onDestroy, onMount } from 'svelte';
	import { api, artistLine, type SpotifyImportDestination, type SpotifyImportRequest } from '$lib/ipc';
	import { parseSpotifyPlaylists, previewSpotifyPlaylist, type SpotifyPlaylist, type SpotifyPreview } from '$lib/features/playlistImport/spotifyExport';
	import { auth } from '$lib/state/auth.svelte';

	interface Target {
		id: string;
		title: string;
		sourceTitle: string;
		isLocal: boolean;
	}

	let { target = null, oncancel, oncomplete }: {
		target?: Target | null;
		oncancel: () => void;
		oncomplete: (id: string) => Promise<void>;
	} = $props();

	let root = $state<HTMLElement>();
	let playlists = $state<SpotifyPlaylist[]>([]);
	let selected = $state(-1);
	let destination = $state<SpotifyImportDestination>('device');
	let preview = $state<SpotifyPreview | null>(null);
	let expected = $state<SpotifyImportRequest['expected']>([]);
	let busy = $state<'file' | 'preview' | 'apply' | null>(null);
	let progress = $state('');
	let error = $state('');
	let partial = $state<{ id: string; message: string } | null>(null);
	let operation: AbortController | undefined;

	const source = $derived(playlists[selected]);
	const targetDestination = $derived(target ? (target.isLocal ? 'device' : 'youtube') : destination);
	const canSave = $derived(targetDestination === 'device' || auth.signedIn);
	const skipsEverything = $derived(preview && source && preview.tracks.length === 0 && source.tracks.length + source.unsupported > 0);
	const newIds = $derived(new Set(preview?.added.map(({ videoId }) => videoId)));
	const primary = 'inline-flex min-h-10 items-center rounded-pill bg-key-bg px-4 type-callout-emphasized text-white enabled:cursor-pointer disabled:opacity-50';
	const secondary = 'inline-flex min-h-10 items-center rounded-pill border border-quaternary px-4 type-callout-emphasized text-primary enabled:cursor-pointer enabled:hover:bg-quinary disabled:opacity-50';

	onMount(() => root?.focus());
	onDestroy(() => operation?.abort());

	function resetPreview() {
		preview = null;
		expected = [];
		error = '';
		progress = '';
	}

	async function pickFiles(event: Event) {
		const input = event.currentTarget as HTMLInputElement;
		const files = Array.from(input.files ?? []);
		if (!files.length) return;
		resetPreview();
		playlists = [];
		selected = -1;
		busy = 'file';
		try {
			if (files.reduce((sum, file) => sum + file.size, 0) > 32 * 1024 * 1024) {
				throw new Error('Choose playlist files totaling 32 MB or less.');
			}
			playlists = parseSpotifyPlaylists(await Promise.all(files.map((file) => file.text())));
			if (!playlists.length) throw new Error('This export contains no playlists.');
			const matching = playlists.flatMap((playlist, i) => playlist.title === target?.sourceTitle ? [i] : []);
			selected = playlists.length === 1 ? 0 : matching.length === 1 ? matching[0]! : -1;
		} catch (cause) {
			error = cause instanceof SyntaxError ? 'This file contains invalid JSON. Choose a Playlist JSON file from your Spotify export.' : String(cause).replace(/^Error: /, '');
		} finally {
			busy = null;
		}
	}

	async function prepare() {
		if (busy || !source || !canSave) return;
		resetPreview();
		busy = 'preview';
		progress = 'Finding matches on YouTube Music…';
		const controller = new AbortController();
		operation = controller;
		try {
			const current = target ? await api.getSpotifyRefreshTracks(target.id) : [];
			controller.signal.throwIfAborted();
			preview = await previewSpotifyPlaylist(source, current, api.searchSpotifyImportSongs, (done, total) => {
				progress = `Checked ${done} of ${total} songs…`;
			}, controller.signal);
			expected = current.map((track) => [track.videoId, track.setVideoId ?? null]);
		} catch (cause) {
			if (!controller.signal.aborted) error = String(cause).replace(/^Error: /, '');
		} finally {
			busy = null;
			progress = '';
		}
	}

	async function apply() {
		if (busy || !preview || !source || !canSave || skipsEverything) return;
		error = '';
		busy = 'apply';
		try {
			const result = await api.applySpotifyImport({
				sourceTitle: source.title,
				description: source.description || null,
				destination: targetDestination,
				targetId: target?.id ?? null,
				expected: $state.snapshot(expected),
				tracks: $state.snapshot(preview.tracks)
			});
			if (result.warning) {
				partial = { id: result.id, message: result.warning };
				return;
			}
			await oncomplete(result.id);
		} catch (cause) {
			preview = null;
			error = String(cause).replace(/^Error: /, '');
		} finally {
			busy = null;
		}
	}
</script>

<section
	bind:this={root}
	tabindex="-1"
	aria-labelledby="spotify-import-heading"
	class="mx-(--body-gutter) my-5 max-w-2xl rounded-artwork-lg border border-quaternary bg-quinary p-4 focus:outline-none sm:p-5"
>
	<h2 id="spotify-import-heading" class="type-title-3-emphasized">{target ? 'Refresh from Spotify export' : 'Import from Spotify'}</h2>
	{#if partial}
		<p class="mt-3 type-callout" role="alert">{partial.message}</p>
		<div class="mt-4 flex flex-wrap gap-2">
			<a class={primary} href="/playlist/{encodeURIComponent(partial.id)}">Open playlist</a>
			<button type="button" class={secondary} onclick={oncancel}>Close</button>
		</div>
	{:else}
		<p class="mt-1 type-callout text-secondary">
			Unzip your <a href="https://support.spotify.com/us/article/understanding-your-data/" target="_blank" rel="noreferrer" class="text-key underline">Spotify account data download</a> and choose its Playlist JSON files.
		</p>
		{#if target}
			<p class="mt-2 break-words type-callout">Updating <strong>{target.title}</strong> · {target.isLocal ? 'On this device' : 'YouTube Music'}</p>
		{/if}
		<div class="mt-4 grid gap-3">
			<label class="grid min-w-0 gap-1 type-callout-emphasized">
				Playlist files
				<input type="file" accept=".json,application/json" multiple disabled={busy !== null} onchange={pickFiles}
					class="ot-field min-w-0 max-w-full cursor-pointer px-2 py-2 type-callout file:me-2 file:cursor-pointer file:rounded-pill file:border-0 file:bg-quaternary file:px-3 file:py-1 file:text-primary" />
			</label>
			{#if playlists.length > 0}
				<label class="grid min-w-0 gap-1 type-callout-emphasized">
					Spotify playlist
					<select class="ot-field h-10 min-w-0 px-3" bind:value={selected} onchange={resetPreview} disabled={busy !== null}>
						<option value={-1} disabled>Choose a playlist</option>
						{#each playlists as playlist, i (i)}
							<option value={i}>{playlist.title} · {plural(playlist.tracks.length + playlist.unsupported, 'item')}{playlist.modified ? ` · ${playlist.modified}` : ''}</option>
						{/each}
					</select>
				</label>
				{#if !target}
					<label class="grid gap-1 type-callout-emphasized">
						Save to
						<select class="ot-field h-10 px-3" bind:value={destination} onchange={resetPreview} disabled={busy !== null}>
							<option value="device">On this device</option>
							<option value="youtube" disabled={!auth.signedIn}>YouTube Music{auth.signedIn ? '' : ' · Sign-in required'}</option>
						</select>
					</label>
				{/if}
			{/if}
		</div>
		{#if playlists.length > 0 && !auth.signedIn && (!target || !target.isLocal)}
			<p class="mt-2 type-callout text-secondary"><a href="/login" class="text-key underline">Sign in to YouTube Music</a> to save playlists to your account.</p>
		{/if}
		{#if preview && source}
			<div class="mt-4 grid gap-2 border-t border-quaternary pt-4" aria-live="polite">
				<h3 class="break-words type-headline">Preview · {source.title}</h3>
				<p class="type-callout">{preview.added.length} to add{target ? `, ${preview.removed.length} to remove${preview.reordered ? ', track order changes' : ''}` : ''}.</p>
				{#if target && preview.reordered && targetDestination === 'youtube'}
					<p class="type-callout text-secondary">Reordering switches this YouTube Music playlist to manual sort.</p>
				{/if}
				{#if preview.repeated > 0 || source.unsupported > 0}
					<p class="type-callout text-secondary">
						{#if preview.repeated > 0}
							{preview.repeated} repeated {preview.repeated === 1 ? 'track' : 'tracks'} skipped.
						{/if}
						{#if source.unsupported > 0}
							{source.unsupported} unsupported {source.unsupported === 1 ? 'item' : 'items'} skipped.
						{/if}
					</p>
				{/if}
				{#if skipsEverything}
					<p class="type-callout" role="alert">This export has items, but none matched. Choose another playlist or try a newer export.</p>
				{/if}
				{#if preview.removed.length > 0}
					<details>
						<summary class="cursor-pointer type-callout-emphasized">Tracks to remove</summary>
						<ul class="mt-1 max-h-48 list-disc overflow-y-auto overscroll-none ps-5 type-callout text-secondary">
							{#each preview.removed as track, i (i)}
								<li class="break-words">{track.title}{track.artists.length ? ` · ${artistLine(track.artists)}` : ''}</li>
							{/each}
						</ul>
					</details>
				{/if}
				{#if preview.tracks.length > 0}
					<details>
						<summary class="cursor-pointer type-callout-emphasized">Resulting track order · {preview.tracks.length}</summary>
						<ol class="mt-1 max-h-48 list-decimal overflow-y-auto overscroll-none ps-6 type-callout text-secondary">
							{#each preview.tracks as track (track.videoId)}
								<li class="break-words">{track.title} · {artistLine(track.artists)}{target && newIds.has(track.videoId) ? ' · New' : ''}</li>
							{/each}
						</ol>
					</details>
				{/if}
				{#if preview.unmatched.length > 0}
					<details>
						<summary class="cursor-pointer type-callout-emphasized">Tracks without a confident match · {preview.unmatched.length}</summary>
						<ul class="mt-1 max-h-48 list-disc overflow-y-auto overscroll-none ps-5 type-callout text-secondary">
							{#each preview.unmatched as track, i (i)}
								<li class="break-words">{track.title} · {track.artist}</li>
							{/each}
						</ul>
					</details>
				{/if}
			</div>
		{/if}
		{#if busy}
			<p class="mt-3 type-callout text-secondary" role="status">{progress || (busy === 'apply' ? 'Saving playlist…' : 'Reading export…')}</p>
		{/if}
		{#if error}
			<p class="mt-3 break-words type-callout" role="alert">{error}</p>
		{/if}
		<div class="mt-4 flex flex-wrap gap-2">
			{#if preview}
				<button type="button" class={primary} disabled={busy !== null || !canSave || Boolean(skipsEverything)} onclick={apply}>
					{target ? 'Apply refresh' : 'Import playlist'}
				</button>
			{:else}
				<button type="button" class={primary} disabled={!source || busy !== null || !canSave} onclick={prepare}>
					{target ? 'Preview refresh' : 'Preview import'}
				</button>
			{/if}
			<button type="button" class={secondary} disabled={busy === 'apply'} onclick={oncancel}>Cancel</button>
		</div>
	{/if}
</section>
