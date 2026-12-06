<script lang="ts">
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { api } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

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

	const actions: { label: string; detail: string; done: string; run: () => Promise<unknown> }[] = [
		{ label: 'Clear cached lyrics', detail: 'Fetch synced lyrics from your sources again next time.', done: 'Cleared cached lyrics.', run: () => api.clearLyricsCache() },
		{ label: 'Clear recent searches', detail: 'Remove search history on this device.', done: 'Cleared recent searches.', run: () => api.clearRecentSearches() },
		{ label: 'Clear local play history', detail: 'Doesn’t touch your likes, playlists or YouTube Music history.', done: 'Cleared local play history.', run: () => api.clearPlayHistory() }
	];
</script>

<PageTitle title="Playback & Storage" back={{ href: '/settings', label: 'Settings' }} />

<div class={settingsUi.body}>
	<section class={settingsUi.group} aria-label="Queue behavior">
		<Toggle
			label="Autoplay"
			detail="Keep playing similar songs when the queue ends."
			checked={settings.autoplay}
			onchange={(v) => player.setAutoplay(v)}
		/>
	</section>

	<h3 class={settingsUi.sectionHeader}>Audio engine</h3>
	<section class={settingsUi.group} aria-label="Audio engine">
		{#each [['Player', 'Media3 / ExoPlayer'], ['Stream cache', '100 MB on device'], ['Expired streams', 'Resolved again once'], ['Queue', `${player.shuffle ? 'Shuffle' : 'In order'} · Repeat ${player.repeat}`]] as [name, value] (name)}
			<div class={settingsUi.row}>
				<span>{name}</span>
				<span class={settingsUi.value}>{value}</span>
			</div>
		{/each}
	</section>

	<h3 class={settingsUi.sectionHeader}>Data on this device</h3>
	<section class={settingsUi.group} aria-label="Data on this device">
		{#each actions as action (action.label)}
			<button class="{settingsUi.row} w-full gap-4 text-start active:bg-quaternary disabled:opacity-50" disabled={busy} onclick={() => void runAction(action.done, action.run)}>
				<span class={settingsUi.rowText}>
					<span class="text-red">{action.label}</span>
					<span class={settingsUi.rowDetail}>{action.detail}</span>
				</span>
			</button>
		{/each}
	</section>
	{#if status}<p role="status" aria-live="polite" class={settingsUi.footer}>{status}</p>{/if}
</div>
