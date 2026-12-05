<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { api } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	let status = $state<string | null>(null);
	let busy = $state(false);

	async function runAction(label: string, fn: () => Promise<unknown>) {
		busy = true;
		status = null;
		try {
			await fn();
			status = label;
		} catch (e) {
			status = `Failed: ${String(e)}`;
		} finally {
			busy = false;
		}
	}
</script>

<header class="sticky top-0 z-10 flex items-center bg-background px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+10px)] pb-2">
	<a
		href="/settings"
		aria-label="Back to settings"
		class="grid size-12 place-items-center rounded-full bg-surface-container-high active:opacity-80"
	>
		<Icon name="back" />
	</a>
</header>

<PageTitle title="Playback" />

<div class="space-y-5 px-4 pb-8">
	<section class="rounded-lg bg-surface-container p-4" aria-labelledby="engine-heading">
		<h2 id="engine-heading" class="text-label-md tracking-wider text-on-surface-variant uppercase">
			Audio engine
		</h2>
		<dl class="mt-3 space-y-3 text-body-md">
			<div class="flex items-center justify-between gap-4">
				<dt class="text-on-surface-variant">Player</dt>
				<dd class="text-right text-on-surface">Native Media3 / ExoPlayer</dd>
			</div>
			<div class="flex items-center justify-between gap-4">
				<dt class="text-on-surface-variant">Stream cache</dt>
				<dd class="text-right text-on-surface">100 MB LRU on device</dd>
			</div>
			<div class="flex items-center justify-between gap-4">
				<dt class="text-on-surface-variant">Expiry recovery</dt>
				<dd class="text-right text-on-surface">Automatic re-resolve once</dd>
			</div>
			<div class="flex items-center justify-between gap-4">
				<dt class="text-on-surface-variant">Queue mode</dt>
				<dd class="text-right text-on-surface">
					{player.shuffle ? 'Shuffle on' : 'In order'} · Repeat {player.repeat}
				</dd>
			</div>
		</dl>
	</section>

	<section aria-labelledby="storage-heading">
		<h2
			id="storage-heading"
			class="px-2 pb-2 text-label-md tracking-wider text-on-surface-variant uppercase"
		>
			Local data & caches
		</h2>
		<div class="overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
			<button
				type="button"
				disabled={busy}
				class="flex min-h-16 w-full items-center justify-between gap-3 px-4 py-3 text-left active:bg-on-surface/10 disabled:opacity-50"
				onclick={() => void runAction('Cleared cached lyrics.', () => api.clearLyricsCache())}
			>
				<div>
					<div class="text-title-md">Clear cached lyrics</div>
					<div class="text-body-sm text-on-surface-variant">
						Re-fetch synced lyrics from your enabled providers next time
					</div>
				</div>
				<Icon name="delete" size={20} />
			</button>

			<button
				type="button"
				disabled={busy}
				class="flex min-h-16 w-full items-center justify-between gap-3 px-4 py-3 text-left active:bg-on-surface/10 disabled:opacity-50"
				onclick={() => void runAction('Cleared recent searches.', () => api.clearRecentSearches())}
			>
				<div>
					<div class="text-title-md">Clear recent searches</div>
					<div class="text-body-sm text-on-surface-variant">
						Remove saved search history on this device
					</div>
				</div>
				<Icon name="delete" size={20} />
			</button>

			<button
				type="button"
				disabled={busy}
				class="flex min-h-16 w-full items-center justify-between gap-3 px-4 py-3 text-left active:bg-on-surface/10 disabled:opacity-50"
				onclick={() => void runAction('Cleared local play history.', () => api.clearPlayHistory())}
			>
				<div>
					<div class="text-title-md">Clear local play history</div>
					<div class="text-body-sm text-on-surface-variant">
						Does not affect your likes, playlists, or YouTube Music history
					</div>
				</div>
				<Icon name="delete" size={20} />
			</button>
		</div>

		{#if status}
			<p role="status" aria-live="polite" class="mt-3 px-2 text-body-sm text-on-surface">
				{status}
			</p>
		{/if}
	</section>
</div>
