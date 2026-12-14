<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { liquidGlassSupported } from '$lib/visual/liquidGlass';
	import { SEED_COLORS, type OnboardingAppearance } from '$lib/state/settings.svelte';

	let { appearance = $bindable() }: { appearance: OnboardingAppearance } = $props();
	const glassSupported = liquidGlassSupported();
</script>

<div class="controls {settingsUi.group}">
	<Toggle label="Pure black" detail="Use true black on dark surfaces." checked={appearance.pureBlack} onchange={(value) => (appearance.pureBlack = value)} />
	<Toggle
		label="Liquid Glass"
		detail={glassSupported ? 'Bend artwork behind the dock and mini player.' : 'This device uses frosted glass.'}
		checked={appearance.liquidGlass && glassSupported}
		disabled={!glassSupported}
		onchange={(value) => (appearance.liquidGlass = value)}
	/>
</div>

<fieldset class="colors">
	<legend>Accent color</legend>
	<div class="choices">
		<button class="artwork-color" aria-pressed={appearance.artworkAccent} onclick={() => (appearance.artworkAccent = true)}>
			From artwork
		</button>
		{#each SEED_COLORS as color (color.hex)}
			{@const selected = !appearance.artworkAccent && color.hex.toLowerCase() === appearance.seedColor.toLowerCase()}
			<button
				class="swatch"
				style:--swatch={color.hex}
				aria-label={color.name}
				aria-pressed={selected}
				title={color.name}
				onclick={() => {
					appearance.seedColor = color.hex;
					appearance.artworkAccent = false;
				}}
			>
				{#if selected}<Check size={15} strokeWidth={3} />{/if}
			</button>
		{/each}
	</div>
</fieldset>

<style>
	.controls, .colors { width: 100%; }
	.colors { min-width: 0; margin: 24px 0 0; padding: 0; border: 0; }
	.colors legend { margin-bottom: 9px; color: var(--ob-text); font-size: .92rem; font-weight: 650; }
	.choices { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
	.artwork-color { min-height: 40px; padding-inline: 13px; border: 1px solid #ffffff2b; border-radius: 99px; color: var(--ob-muted); font-size: .82rem; font-weight: 650; }
	.artwork-color[aria-pressed='true'] { color: var(--ob-accent); border-color: var(--ob-accent); background: #ffffff08; }
	.swatch { display: grid; width: 40px; height: 40px; place-items: center; border-radius: 50%; color: white; background: var(--swatch); box-shadow: inset 0 0 0 1px #ffffff29; }
	.swatch[aria-pressed='true'] { outline: 2px solid var(--ob-accent); outline-offset: 2px; }
</style>
