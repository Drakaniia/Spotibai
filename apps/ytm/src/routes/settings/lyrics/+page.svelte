<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronUp from '@lucide/svelte/icons/chevron-up';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import Toggle from '$lib/components/settings/Toggle.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { settings } from '$lib/state/settings.svelte';

	const sources = $derived(settings.orderedLyricsMeta);
	const arrow = 'grid size-8 place-items-center rounded-[8px] text-tertiary transition-colors active:bg-quaternary active:text-primary disabled:opacity-30';
</script>

<PageTitle title="Lyrics" back={{ href: '/settings', label: 'Settings' }} />

<div class={settingsUi.body}>
	<section class={settingsUi.group} aria-label="Display">
		<Toggle label="Word by word" detail="Follow word timings when a source has them." checked={settings.wordHighlight} onchange={(v) => settings.setWordHighlight(v)} />
		<Toggle label="Larger text" detail="Bigger lines in the full-screen lyrics." checked={settings.lyricsLargeText} onchange={(v) => settings.setLyricsLargeText(v)} />
		<Toggle label="Hide controls in lyrics" detail="Auto-hide the player controls while lyrics are open; hover near the bottom edge to bring them back." checked={settings.hideBarInLyrics} onchange={(v) => settings.setHideBarInLyrics(v)} />
	</section>

	<div class="mx-4 mt-7 mb-2 flex items-center justify-between">
		<h3 class="type-body-emphasized text-secondary">Sources · {settings.enabledLyricsCount} of {sources.length} on</h3>
		<button class={settingsUi.inlineButton} onclick={() => settings.resetLyricsSources()}>Reset</button>
	</div>
	<ol class={settingsUi.group} aria-label="Lyrics sources, first tried first">
		{#each sources as src, i (src.id)}
			{@const enabled = settings.isLyricsSourceEnabled(src.id)}
			<li class="relative grid grid-cols-[16px_minmax(0,1fr)_44px_32px] items-center gap-x-3 py-[11px] ps-4 pe-3 hairline-[16px]">
				<span class="ot-source-index">{i + 1}</span>
				<label class="flex min-w-0 cursor-pointer flex-col gap-0.5" for="src-{src.id}">
					<span class="flex items-center gap-2 type-title-3">
						<span class="truncate">{src.label}</span>
						{#if src.wordSynced}<span class="flex-none rounded-pill bg-quaternary px-1.5 py-px type-caption-2 text-secondary">Word</span>{/if}
					</span>
					<span class={settingsUi.rowDetail}>{src.detail}</span>
				</label>
				<input id="src-{src.id}" type="checkbox" class={settingsUi.switch} checked={enabled} onchange={() => settings.toggleLyricsSource(src.id)} />
				<span class="flex flex-col">
					<button class={arrow} aria-label="Move {src.label} up" disabled={i === 0} onclick={() => settings.moveLyricsSource(src.id, -1)}>
						<ChevronUp size={18} />
					</button>
					<button class={arrow} aria-label="Move {src.label} down" disabled={i === sources.length - 1} onclick={() => settings.moveLyricsSource(src.id, 1)}>
						<ChevronDown size={18} />
					</button>
				</span>
			</li>
		{/each}
	</ol>
	<p class={settingsUi.footer}>Spotibai asks the sources that are on, in this order, and shows the first good match.</p>
</div>
