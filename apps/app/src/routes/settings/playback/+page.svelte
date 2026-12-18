<script lang="ts">
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Segmented from '$lib/components/settings/Segmented.svelte';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { api, type DownloadQuality } from '$lib/ipc';
	import { downloads } from '$lib/state/downloads.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

	let status = $state<string | null>(null);
	let busy = $state(false);

	const dlSettings = $derived(downloads.snapshot.settings);
	const qualityOptions: [DownloadQuality, string][] = [
		['low', 'Low'],
		['medium', 'Medium'],
		['high', 'High'],
		['highest', 'Highest']
	];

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
	<h3 class={settingsUi.sectionHeader}>Audio quality</h3>
	<section class={settingsUi.group} aria-label="Streaming audio quality">
		<div class={settingsUi.row}>
			<span class={settingsUi.rowText}>
				<span>Wi-Fi streaming</span>
				<span class={settingsUi.rowDetail}>Best available rendition on Wi-Fi (up to 256 kbps AAC / Opus)</span>
			</span>
			<Segmented
				title="Wi-Fi streaming quality"
				value={dlSettings.streamQualityWifi ?? 'highest'}
				options={qualityOptions}
				onchange={(v) => void downloads.updateSettings({ streamQualityWifi: v as DownloadQuality })}
			/>
		</div>
		<div class={settingsUi.row}>
			<span class={settingsUi.rowText}>
				<span>Cellular streaming</span>
				<span class={settingsUi.rowDetail}>Bitrate ceiling on mobile data</span>
			</span>
			<Segmented
				title="Cellular streaming quality"
				value={dlSettings.streamQualityCellular ?? 'medium'}
				options={qualityOptions}
				onchange={(v) => void downloads.updateSettings({ streamQualityCellular: v as DownloadQuality })}
			/>
		</div>
		<div class={settingsUi.row}>
			<span class={settingsUi.rowText}>
				<span>Lossless audio</span>
				<span class={settingsUi.rowDetail}>Local FLAC &amp; WAV files play bit-exact (up to 24-bit) from Library → Downloads</span>
			</span>
			<span class={settingsUi.value}>FLAC / WAV</span>
		</div>
	</section>

	<h3 class={settingsUi.sectionHeader}>Queue behavior</h3>
	<section class={settingsUi.group} aria-label="Queue behavior">
		<Toggle
			label="Autoplay"
			detail="Keep playing similar songs when the queue ends."
			checked={settings.autoplay}
			onchange={(v) => player.setAutoplay(v)}
		/>
		<Toggle
			label="Crossfade"
			detail="Blend the end of a song into the next one when it plays on its own."
			checked={settings.crossfade}
			onchange={(v) => player.setCrossfade(v)}
		/>
		{#if settings.crossfade}
			<label class={settingsUi.controlRow}>
				<span>Crossfade length</span>
				<input
					type="range"
					min="1"
					max="12"
					step="1"
					value={settings.crossfadeSec}
					aria-valuetext="{settings.crossfadeSec} seconds"
					class="h-1.5 min-w-0 flex-1 accent-[var(--ot-seed)]"
					oninput={(e) => player.setCrossfade(true, Number(e.currentTarget.value))}
				/>
				<span class="{settingsUi.value} w-8 tabular-nums">{settings.crossfadeSec}s</span>
			</label>
		{/if}
	</section>

	<h3 class={settingsUi.sectionHeader}>Audio engine</h3>
	<section class={settingsUi.group} aria-label="Audio engine">
		{#each [
			['Player', 'Media3 / ExoPlayer'],
			['Active stream', player.audioBadge?.label ?? 'Idle'],
			['Stream cache', `${dlSettings.songCacheLimitMb} MB on device`],
			['Expired streams', 'Resolved again once'],
			['Queue', `${player.shuffle ? 'Shuffle' : 'In order'} · Repeat ${player.repeat}`]
		] as [name, value] (name)}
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
