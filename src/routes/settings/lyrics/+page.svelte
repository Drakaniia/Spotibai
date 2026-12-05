<script lang="ts">
	import Icon from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { settings } from '$lib/state/settings.svelte';

	const sources = $derived(settings.orderedLyricsMeta);
</script>

<header class="sticky top-0 z-10 flex items-center justify-between bg-background px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+10px)] pb-2">
	<a
		href="/settings"
		aria-label="Back to settings"
		class="grid size-12 place-items-center rounded-full bg-surface-container-high active:opacity-80"
	>
		<Icon name="back" />
	</a>
	<button
		type="button"
		class="flex h-12 items-center rounded-full bg-surface-container-high px-4 text-title-sm active:opacity-80"
		onclick={() => settings.resetLyricsSources()}
	>
		Reset order
	</button>
</header>

<PageTitle title="Lyrics sources" />

<div class="space-y-5 px-4 pb-8">
	<section class="overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
		<button
			type="button"
			role="switch"
			aria-checked={settings.wordHighlight}
			class="flex min-h-16 w-full items-center justify-between gap-4 px-4 py-3 text-left active:bg-on-surface/10"
			onclick={() => settings.setWordHighlight(!settings.wordHighlight)}
		>
			<div class="min-w-0">
				<div class="text-title-md">Word-by-word highlight</div>
				<div class="text-body-sm text-on-surface-variant">
					Follow syllable and word timings when a provider includes them
				</div>
			</div>
			<span
				class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {settings.wordHighlight
					? 'bg-on-surface'
					: 'bg-surface-container-highest'}"
				aria-hidden="true"
			>
				<span
					class="size-5 rounded-full transition-transform {settings.wordHighlight
						? 'translate-x-6 bg-background'
						: 'translate-x-1 bg-on-surface-variant'}"
				></span>
			</span>
		</button>

		<button
			type="button"
			role="switch"
			aria-checked={settings.lyricsLargeText}
			class="flex min-h-16 w-full items-center justify-between gap-4 px-4 py-3 text-left active:bg-on-surface/10"
			onclick={() => settings.setLyricsLargeText(!settings.lyricsLargeText)}
		>
			<div class="min-w-0">
				<div class="text-title-md">Larger lyric text</div>
				<div class="text-body-sm text-on-surface-variant">
					Increase line size in the full-screen lyrics view
				</div>
			</div>
			<span
				class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {settings.lyricsLargeText
					? 'bg-on-surface'
					: 'bg-surface-container-highest'}"
				aria-hidden="true"
			>
				<span
					class="size-5 rounded-full transition-transform {settings.lyricsLargeText
						? 'translate-x-6 bg-background'
						: 'translate-x-1 bg-on-surface-variant'}"
				></span>
			</span>
		</button>
	</section>

	<section aria-labelledby="priority-heading">
		<h2
			id="priority-heading"
			class="px-2 pb-2 text-label-md tracking-wider text-on-surface-variant uppercase"
		>
			Provider priority ({settings.enabledLyricsCount} of {sources.length} enabled)
		</h2>
		<p class="px-2 pb-3 text-body-sm text-on-surface-variant">
			Spotibai queries enabled providers in Rust and picks the highest-ranked match.
		</p>

		<div class="overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
			{#each sources as src, i (src.id)}
				{@const enabled = settings.isLyricsSourceEnabled(src.id)}
				<div class="flex min-h-18 items-center gap-2 px-3 py-2.5">
					<div class="flex flex-col">
						<button
							type="button"
							class="grid size-12 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10 disabled:opacity-30"
							aria-label={`Move ${src.label} up`}
							disabled={i === 0}
							onclick={() => settings.moveLyricsSource(src.id, -1)}
						>
							<Icon name="arrowUp" size={20} />
						</button>
						<button
							type="button"
							class="grid size-12 place-items-center rounded-full text-on-surface-variant active:bg-on-surface/10 disabled:opacity-30"
							aria-label={`Move ${src.label} down`}
							disabled={i === sources.length - 1}
							onclick={() => settings.moveLyricsSource(src.id, 1)}
						>
							<Icon name="down" size={20} />
						</button>
					</div>

					<button
						type="button"
						role="switch"
						aria-checked={enabled}
						class="flex min-h-14 min-w-0 flex-1 items-center justify-between gap-3 rounded-sm px-1 text-left"
						onclick={() => settings.toggleLyricsSource(src.id)}
					>
						<div class="min-w-0">
							<div class="flex items-center gap-2">
								<span class="truncate text-title-md">{src.label}</span>
								{#if src.wordSynced}
									<span class="shrink-0 rounded-full bg-surface-container-highest px-2 py-0.5 text-label-sm text-on-surface-variant">
										Word
									</span>
								{/if}
							</div>
							<div class="mt-0.5 text-body-sm text-on-surface-variant">{src.detail}</div>
						</div>
						<span
							class="relative inline-flex h-7 w-12 shrink-0 items-center rounded-full transition-colors {enabled
								? 'bg-on-surface'
								: 'bg-surface-container-highest'}"
							aria-hidden="true"
						>
							<span
								class="size-5 rounded-full transition-transform {enabled
									? 'translate-x-6 bg-background'
									: 'translate-x-1 bg-on-surface-variant'}"
							></span>
						</span>
					</button>
				</div>
			{/each}
		</div>
	</section>
</div>
