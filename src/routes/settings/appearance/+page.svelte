<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { SEED_COLORS, settings } from '$lib/state/settings.svelte';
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

<PageTitle title="Appearance" />

<div class="space-y-5 px-4 pb-8">
	<section class="overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
		<button
			type="button"
			role="switch"
			aria-checked={settings.pureBlack}
			class="flex min-h-16 w-full items-center justify-between gap-4 px-4 py-3 text-left active:bg-on-surface/10"
			onclick={() => settings.setPureBlack(!settings.pureBlack)}
		>
			<div class="min-w-0">
				<div class="text-title-md">Pure black surface</div>
				<div class="text-body-sm text-on-surface-variant">
					True #000000 background for OLED displays
				</div>
			</div>
			<span
				class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {settings.pureBlack
					? 'bg-on-surface'
					: 'bg-surface-container-highest'}"
				aria-hidden="true"
			>
				<span
					class="size-5 rounded-full transition-transform {settings.pureBlack
						? 'translate-x-6 bg-background'
						: 'translate-x-1 bg-on-surface-variant'}"
				></span>
			</span>
		</button>

		<button
			type="button"
			role="switch"
			aria-checked={settings.artworkAccent}
			class="flex min-h-16 w-full items-center justify-between gap-4 px-4 py-3 text-left active:bg-on-surface/10"
			onclick={() => settings.setArtworkAccent(!settings.artworkAccent)}
		>
			<div class="min-w-0">
				<div class="text-title-md">Colour from every cover</div>
				<div class="text-body-sm text-on-surface-variant">
					Tint the player backdrop and accent from the playing artwork
				</div>
			</div>
			<span
				class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {settings.artworkAccent
					? 'bg-on-surface'
					: 'bg-surface-container-highest'}"
				aria-hidden="true"
			>
				<span
					class="size-5 rounded-full transition-transform {settings.artworkAccent
						? 'translate-x-6 bg-background'
						: 'translate-x-1 bg-on-surface-variant'}"
				></span>
			</span>
		</button>

		<button
			type="button"
			role="switch"
			aria-checked={settings.reducedMotion}
			class="flex min-h-16 w-full items-center justify-between gap-4 px-4 py-3 text-left active:bg-on-surface/10"
			onclick={() => settings.setReducedMotion(!settings.reducedMotion)}
		>
			<div class="min-w-0">
				<div class="text-title-md">Reduce motion</div>
				<div class="text-body-sm text-on-surface-variant">
					Disable sheet springs and smooth scrolling transitions
				</div>
			</div>
			<span
				class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {settings.reducedMotion
					? 'bg-on-surface'
					: 'bg-surface-container-highest'}"
				aria-hidden="true"
			>
				<span
					class="size-5 rounded-full transition-transform {settings.reducedMotion
						? 'translate-x-6 bg-background'
						: 'translate-x-1 bg-on-surface-variant'}"
				></span>
			</span>
		</button>
	</section>

	<section class="rounded-lg bg-surface-container p-4" aria-labelledby="accent-heading">
		<h2 id="accent-heading" class="text-label-md tracking-wider text-on-surface-variant uppercase">
			Fallback accent colour
		</h2>
		<p class="mt-1 text-body-sm text-on-surface-variant">
			Used when nothing is playing or cover tinting is turned off.
		</p>
		<div class="mt-4 flex flex-wrap gap-3">
			{#each SEED_COLORS as swatch (swatch.hex)}
				{@const selected = settings.seedColor.toLowerCase() === swatch.hex.toLowerCase()}
				<button
					type="button"
					class="grid size-12 place-items-center rounded-full transition-transform active:scale-95 {selected
						? 'ring-2 ring-on-surface ring-offset-2 ring-offset-surface-container'
						: ''}"
					style="background-color: {swatch.hex}"
					aria-label={swatch.name}
					aria-pressed={selected}
					onclick={() => settings.setSeedColor(swatch.hex)}
				>
					{#if selected}
						<span class="text-black">
							<Icon name="check" size={20} />
						</span>
					{/if}
				</button>
			{/each}
		</div>
	</section>
</div>
