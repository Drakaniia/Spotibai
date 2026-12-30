<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Segmented from '$lib/components/settings/Segmented.svelte';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { liquidGlassSupported } from '$lib/visual/liquidGlass';
	import { SEED_COLORS, SPECTRUM_LEADS_MS, settings } from '$lib/state/settings.svelte';

	const glass = liquidGlassSupported();
</script>

<PageTitle title="Appearance" back={{ href: '/settings', label: 'Settings' }} />

<div class={settingsUi.body}>
	<section class={settingsUi.group} aria-label="Appearance">
		<Toggle label="Pure black" detail="True black surfaces for OLED screens." checked={settings.pureBlack} onchange={(v) => settings.setPureBlack(v)} />
		<Toggle
			label="Liquid Glass"
			detail={glass ? 'The dock and mini player bend what’s behind them, like a lens.' : 'Needs a Chromium WebView. This device keeps frosted glass.'}
			checked={settings.liquidGlass && glass}
			disabled={!glass}
			onchange={(v) => settings.setLiquidGlass(v)}
		/>
		<Toggle label="Colors from artwork" detail="Let the playing song color Spotibai." checked={settings.artworkAccent} onchange={(v) => settings.setArtworkAccent(v)} />
		<Segmented
			title="Page color"
			value={settings.pageTone}
			options={[
				['auto', 'Automatic'],
				['dark', 'Dark'],
				['light', 'Light']
			]}
			onchange={(v) => settings.setPageTone(v)}
		/>
		<Segmented
			title="Window material"
			value={settings.windowMaterial}
			options={[
				['off', 'Off'],
				['mica', 'Mica'],
				['acrylic', 'Acrylic']
			]}
			onchange={(v) => settings.setWindowMaterial(v)}
		/>
		<fieldset class="ot-accent-picker hairline-[16px]">
			<legend>
				Accent color
				{#if settings.artworkAccent}<span>Picking one turns off colors from artwork.</span>{/if}
			</legend>
			<div>
				{#each SEED_COLORS as swatch (swatch.hex)}
					{@const picked = !settings.artworkAccent && settings.seedColor.toLowerCase() === swatch.hex.toLowerCase()}
					<button
						aria-label={swatch.name}
						title={swatch.name}
						aria-pressed={picked}
						style="background: {swatch.hex}"
						onclick={() => {
							settings.setSeedColor(swatch.hex);
							settings.setArtworkAccent(false);
						}}
					>
						{#if picked}<Check size={16} strokeWidth={3} />{/if}
					</button>
				{/each}
			</div>
		</fieldset>
	</section>
	<h3 class={settingsUi.sectionHeader}>Now Playing</h3>
	<section class={settingsUi.group} aria-label="Now Playing">
		<Toggle
			label="Quality beside song name"
			detail="Move the audio quality pill next to the title in Now Playing and the player bar."
			checked={settings.qualityBesideTitle}
			onchange={(v) => settings.setQualityBesideTitle(v)}
		/>
		<Toggle
			label="Show playlist track numbers"
			detail="Show row numbers beside artwork in playlists."
			checked={settings.showTrackNumbers}
			onchange={(v) => settings.setShowTrackNumbers(v)}
		/>
		<Toggle
			label="Compact header buttons"
			detail="Use compact icon-only Play and Downloaded buttons on album and playlist headers."
			checked={settings.compactHeaderActions}
			onchange={(v) => settings.setCompactHeaderActions(v)}
		/>
		<Toggle
			label="Always show scrollbars"
			detail="Keep thin scrollbars visible instead of hiding them."
			checked={settings.alwaysShowScrollbars}
			onchange={(v) => settings.setAlwaysShowScrollbars(v)}
		/>
		<Toggle
			label="Up next beside lyrics"
			detail="On wide screens, keep Up Next open in a column beside the lyrics in Now Playing."
			checked={settings.upNextBesideLyrics}
			onchange={(v) => settings.setUpNextBesideLyrics(v)}
		/>
		<Toggle
			label="Hide cover art"
			detail="Hide album and track covers and stop fetching them from the network."
			checked={settings.hideCoverArt}
			onchange={(v) => settings.setHideCoverArt(v)}
		/>
		<Toggle
			label="Keep window on top (desktop)"
			detail="Keep the main Spotibai window floating above other apps."
			checked={settings.alwaysOnTop}
			onchange={(v) => settings.setAlwaysOnTop(v)}
		/>
		<Toggle
			label="Animations"
			detail="The moving mesh, the player's waves and page motion. Your system's reduced-motion setting also applies."
			checked={!settings.reducedMotion}
			onchange={(v) => settings.setReducedMotion(!v)}
		/>
		<Toggle
			label="Spectrum"
			detail="Sound-reactive visuals while playing. Off when animations are off."
			checked={settings.seekbarVisualizer}
			onchange={(v) => settings.setSeekbarVisualizer(v)}
		/>
		{#if settings.seekbarVisualizer}
			<Segmented
				title="Visualizer style"
				value={settings.spectrumStyle}
				options={[
					['waves', 'Waves'],
					['bars', 'Bars'],
					['mirror', 'Mirror'],
					['dots', 'Dots']
				]}
				onchange={(v) => settings.setSpectrumStyle(v)}
			/>
			<Toggle
				label="Full-screen spectrum"
				detail="A large, faint spectrum behind the full-screen player on wide screens."
				checked={settings.spectrumBackdrop}
				onchange={(v) => settings.setSpectrumBackdrop(v)}
			/>
			<Toggle
				label="Artwork ring"
				detail="A circular spectrum on the full-screen album art."
				checked={settings.artworkRing}
				onchange={(v) => settings.setArtworkRing(v)}
			/>
			{#if settings.artworkRing}
				<Segmented
					title="Ring style"
					value={settings.ringStyle}
					options={[
						['waves', 'Waves'],
						['bars', 'Bars'],
						['mirror', 'Mirror'],
						['dots', 'Dots']
					]}
					onchange={(v) => settings.setRingStyle(v)}
				/>
			{/if}
			<Segmented
				title="Sync (Android)"
				value={String(settings.spectrumLeadMs)}
				options={SPECTRUM_LEADS_MS.map((ms): [string, string] => [String(ms), ms ? `+${ms} ms` : 'Off'])}
				onchange={(v) => settings.setSpectrumLeadMs(Number(v))}
			/>
		{/if}
	</section>
	<p class={settingsUi.footer}>Saved on this device.</p>
</div>
