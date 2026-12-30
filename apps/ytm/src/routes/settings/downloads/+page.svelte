<script lang="ts">
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Segmented from '$lib/components/settings/Segmented.svelte';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import type { DownloadQuality } from '$lib/ipc';
	import { downloads, formatBytes } from '$lib/state/downloads.svelte';

	let status = $state<string | null>(null);
	let busy = $state(false);

	const s = $derived(downloads.snapshot.settings);
	const stats = $derived(downloads.snapshot.stats);

	const qualityOptions: [DownloadQuality, string][] = [
		['low', 'Low'],
		['medium', 'Medium'],
		['high', 'High'],
		['highest', 'Highest']
	];
	const qualityLabels: Record<DownloadQuality, string> = {
		low: 'Up to 96 kbps',
		medium: 'Up to 160 kbps',
		high: 'Up to 256 kbps',
		highest: 'Best available bitrate'
	};

	const smartLimits = [25, 50, 100, 250, 500] as const;
	const batteryLimits = [10, 20, 30, 50] as const;
	const cacheLimits = [0, 100, 256, 512, 1024] as const;

	async function runSmartNow() {
		busy = true;
		status = null;
		try {
			const added = await downloads.runSmartNow();
			status = added > 0 ? `Queued ${added} smart download${added === 1 ? '' : 's'}.` : 'Smart downloads are already up to date.';
		} catch (e) {
			status = `Failed: ${String(e)}`;
		} finally {
			busy = false;
		}
	}

	async function clearCache() {
		busy = true;
		status = null;
		try {
			await downloads.clearCache();
			status = 'Cleared song cache.';
		} catch (e) {
			status = `Failed: ${String(e)}`;
		} finally {
			busy = false;
		}
	}
</script>

<PageTitle title="Downloads & Storage" back={{ href: '/settings', label: 'Settings' }} />

<div class={settingsUi.body}>
	<h3 class={settingsUi.sectionHeader}>Downloads</h3>
	<section class={settingsUi.group} aria-label="Download quality and network">
		<div class={settingsUi.row}>
			<span class={settingsUi.rowText}>
				<span>Default download quality</span>
				<span class={settingsUi.rowDetail}>{qualityLabels[s.quality]} for saved offline songs</span>
			</span>
			<Segmented
				title="Default download quality"
				value={s.quality}
				options={qualityOptions}
				onchange={(quality) => void downloads.updateSettings({ quality: quality as DownloadQuality })}
			/>
		</div>
		<Toggle
			label="Download on Wi-Fi only"
			detail="Pause queued downloads when on cellular data"
			checked={s.wifiOnly}
			onchange={(wifiOnly) => void downloads.updateSettings({ wifiOnly })}
		/>
		<Toggle
			label="Stream downloads when online"
			detail="Play online streams when connected instead of local files"
			checked={s.streamDownloadsWhenOnline}
			onchange={(streamDownloadsWhenOnline) => void downloads.updateSettings({ streamDownloadsWhenOnline })}
		/>
		<Toggle
			label="Export compatible downloads"
			detail="Save AAC (.m4a) copies to your Music/Spotibai folder"
			checked={s.exportCompatibleDownloads}
			onchange={(exportCompatibleDownloads) => void downloads.updateSettings({ exportCompatibleDownloads })}
		/>
		<Toggle
			label="Save Opus downloads as .ogg"
			detail="Use the .ogg extension instead of .webm for Opus audio files"
			checked={s.saveOpusAsOgg ?? false}
			onchange={(saveOpusAsOgg) => void downloads.updateSettings({ saveOpusAsOgg })}
		/>
	</section>

	<h3 class={settingsUi.sectionHeader}>Smart downloads</h3>
	<section class={settingsUi.group} aria-label="Smart downloads">
		<Toggle
			label="Smart downloads"
			detail="Automatically keep liked songs and recent history offline"
			checked={s.smartDownloads}
			onchange={(smartDownloads) => void downloads.updateSettings({ smartDownloads })}
		/>
		{#if s.smartDownloads}
			<div class={settingsUi.row}>
				<span class={settingsUi.rowText}>
					<span>Smart download limit</span>
					<span class={settingsUi.rowDetail}>Maximum auto-managed songs</span>
				</span>
				<Segmented
					title="Smart download limit"
					value={String(s.smartDownloadLimit)}
					options={smartLimits.map((n) => [String(n), String(n)])}
					onchange={(v) => void downloads.updateSettings({ smartDownloadLimit: Number(v) })}
				/>
			</div>
			<div class={settingsUi.row}>
				<span class={settingsUi.rowText}>
					<span>Minimum battery</span>
					<span class={settingsUi.rowDetail}>Pause smart downloads below this level on battery</span>
				</span>
				<Segmented
					title="Minimum battery"
					value={String(s.smartDownloadMinBattery)}
					options={batteryLimits.map((n) => [String(n), `${n}%`])}
					onchange={(v) => void downloads.updateSettings({ smartDownloadMinBattery: Number(v) })}
				/>
			</div>
			<Toggle
				label="Keep today's mixes offline"
				detail="Include daily mix candidates when refreshing smart downloads"
				checked={s.smartDownloadMixes}
				onchange={(smartDownloadMixes) => void downloads.updateSettings({ smartDownloadMixes })}
			/>
			<button
				class="{settingsUi.row} w-full text-start active:bg-quaternary disabled:opacity-50"
				disabled={busy}
				onclick={() => void runSmartNow()}
			>
				<span class={settingsUi.rowText}>
					<span class="text-key">Refresh smart downloads now</span>
					<span class={settingsUi.rowDetail}>Queue missing liked and recent songs up to your limit</span>
				</span>
			</button>
		{/if}
	</section>

	<h3 class={settingsUi.sectionHeader}>Space used</h3>
	<section class={settingsUi.group} aria-label="Storage usage">
		<div class={settingsUi.row}>
			<span>Downloaded songs ({stats.downloadsCount})</span>
			<span class={settingsUi.value}>{formatBytes(stats.downloadsBytes)}</span>
		</div>
		<div class={settingsUi.row}>
			<span>Song cache ({stats.cacheCount})</span>
			<span class={settingsUi.value}>{formatBytes(stats.cacheBytes)}</span>
		</div>
		<div class={settingsUi.row}>
			<span class={settingsUi.rowText}>
				<span>Song cache limit</span>
				<span class={settingsUi.rowDetail}>Keep recently streamed songs ready for instant replay</span>
			</span>
			<Segmented
				title="Song cache limit"
				value={String(s.songCacheLimitMb)}
				options={cacheLimits.map((mb) => [
					String(mb),
					mb === 0 ? 'Off' : mb >= 1024 ? '1 GB' : `${mb} MB`
				])}
				onchange={(v) => void downloads.updateSettings({ songCacheLimitMb: Number(v) })}
			/>
		</div>
		<button
			class="{settingsUi.row} w-full text-start active:bg-quaternary disabled:opacity-50"
			disabled={busy || stats.cacheCount === 0}
			onclick={() => void clearCache()}
		>
			<span class={settingsUi.rowText}>
				<span class="text-red">Clear song cache</span>
				<span class={settingsUi.rowDetail}>Removes cached streams without deleting downloaded songs</span>
			</span>
		</button>
	</section>

	{#if status}
		<p role="status" aria-live="polite" class={settingsUi.footer}>{status}</p>
	{/if}
</div>
