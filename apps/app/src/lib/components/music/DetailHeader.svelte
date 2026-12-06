<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/DetailHeader.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import Bookmark from '@lucide/svelte/icons/bookmark';
	import Check from '@lucide/svelte/icons/check';
	import Download from '@lucide/svelte/icons/download';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import Plus from '@lucide/svelte/icons/plus';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import type { Snippet } from 'svelte';
	import type { HeaderInfo } from '$lib/ipc';
	import type { ListDownloadSummary } from '$lib/state/downloads.svelte';
	import { sizedArtwork } from '$lib/visual/artwork';
	import { usePageTint } from '$lib/visual/usePageTint.svelte';
	import Artwork from '../Artwork.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';
	import DetailBar from './DetailBar.svelte';
	import ExplicitBadge from './ExplicitBadge.svelte';

	let {
		info,
		onplay,
		onshuffle,
		canPlay,
		saved = null,
		ontogglesave,
		pinned = null,
		ontogglepin,
		downloadSummary = null,
		ondownload,
		onremovedownload,
		extra
	}: {
		info: HeaderInfo;
		onplay: () => void;
		onshuffle: () => void;
		canPlay: boolean;
		/** In the library: true/false; null hides the button. */
		saved?: boolean | null;
		ontogglesave?: () => void;
		/** Pinned to top of Library: true/false; null hides the button. */
		pinned?: boolean | null;
		ontogglepin?: () => void;
		downloadSummary?: ListDownloadSummary | null;
		ondownload?: () => void;
		onremovedownload?: () => void;
		extra?: Snippet;
	} = $props();

	let expanded = $state(false);
	let washLoaded = $state(false);
	let heading: HTMLHeadingElement | undefined = $state();

	usePageTint(() => info.thumbnail);

	/** Shuffle (circle) · Play (pill). */
	const pill =
		'ot-press inline-flex h-10 min-w-[150px] items-center justify-center gap-1.5 rounded-[24px] bg-pill-bg px-4 type-title-3-emphasized text-pill shadow-[0_8px_24px_-8px_rgb(0_0_0/0.45)] transition-[scale,filter] disabled:opacity-40 enabled:hover:brightness-110';
	const circle =
		'ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary backdrop-blur-xl transition-[scale,background-color] disabled:opacity-40 enabled:hover:bg-quaternary';
</script>

<DetailBar
	title={info.title}
	thumbnail={info.thumbnail}
	watch={heading}
	{onplay}
	{canPlay}
	{downloadSummary}
	{ondownload}
	{onremovedownload}
/>
<!-- Artwork beside the headings, description and actions; stacked and centred below 768px. -->
<div class="ot-detail relative isolate mb-8 px-(--body-gutter)">
	{#if info.thumbnail}
		<!-- The cover, blurred far past recognition and stretched across the top of the page. -->
		<div class="ot-wash" aria-hidden="true" data-loaded={washLoaded || undefined}>
			<img src={sizedArtwork(info.thumbnail, 60, 1)} alt="" referrerpolicy="no-referrer" decoding="async" draggable="false" onload={() => (washLoaded = true)} />
		</div>
	{/if}
	<div
		class="grid grid-cols-[auto_minmax(0,1fr)] grid-rows-[auto_1fr_auto] gap-x-[34px] pt-14 [grid-template-areas:'artwork_headings'_'artwork_description'_'artwork_actions'] max-md:grid-cols-[1fr] max-md:grid-rows-[auto] max-md:justify-items-center max-md:pt-12 max-md:text-center max-md:[grid-template-areas:'artwork'_'headings'_'actions'_'description']"
	>
		<div
			class="ot-detail-cover relative w-[270px] self-start rounded-artwork-lg shadow-[0_24px_60px_-12px_var(--radiosityShadowColor)] [grid-area:artwork] max-lg:w-[220px] max-md:w-[min(270px,70vw)]"
		>
			{#if info.thumbnail}
				<!-- A blurred copy behind the artwork: Apple's radiosity glow. -->
				<div class="absolute inset-0 -z-1 scale-88 opacity-30 blur-[20px] saturate-200" aria-hidden="true">
					<Artwork src={info.thumbnail} width={80} radius="var(--radius-artwork-large)" />
				</div>
			{/if}
			<Artwork src={info.thumbnail} width={270} radius="var(--radius-artwork-large)" eager />
		</div>
		<div class="ot-detail-text flex flex-col pt-[37px] [grid-area:headings] max-md:items-center max-md:pt-5">
			<h1 bind:this={heading} class="flex items-center type-large-title-emphasized leading-[30px] max-md:justify-center">
				{info.title}
				{#if info.explicit}<ExplicitBadge size={16} />{/if}
			</h1>
			{#if info.artists.length > 0}
				<div class="type-large-title leading-[30px] text-primary">
					{#each info.artists as artist, i (`${artist.name}-${i}`)}
						{#if i > 0}, {/if}
						{#if artist.id}
							<a href="/artist/{encodeURIComponent(artist.id)}" class="ot-link">{artist.name}</a>
						{:else}
							{artist.name}
						{/if}
					{/each}
				</div>
			{/if}
			<div class="mt-1 type-callout-emphasized text-secondary">{[info.subtitle, info.meta].filter(Boolean).join(' · ')}</div>
		</div>
		{#if info.description}
			<div class="mt-4 flex max-w-[440px] items-end self-start type-body-tall text-secondary [grid-area:description] max-md:mt-5">
				<p class={expanded ? 'min-w-0' : 'min-w-0 line-clamp-3'}>{info.description}</p>
				{#if !expanded && info.description.length > 180}
					<button class="shrink-0 ps-[5px] type-subhead-emphasized text-primary" onclick={() => (expanded = true)}>MORE</button>
				{/if}
			</div>
		{/if}
		<div class="ot-detail-actions mt-3.5 flex items-center gap-3.5 self-end [grid-area:actions] max-md:mt-5 max-md:self-center">
			<button class={circle} aria-label="Shuffle" onclick={onshuffle} disabled={!canPlay}>
				<Shuffle size={18} strokeWidth={2.2} />
			</button>
			<button class={pill} onclick={onplay} disabled={!canPlay}>
				<PlayIcon size={18} />
				<span>Play</span>
			</button>
			{#if saved !== null && ontogglesave}
				<button
					class={circle}
					aria-label={saved ? 'Remove from Library' : 'Add to Library'}
					aria-pressed={saved}
					onclick={ontogglesave}
				>
					{#if saved}<Check size={18} strokeWidth={2.4} />{:else}<Plus size={18} strokeWidth={2.4} />{/if}
				</button>
			{/if}
			{#if pinned !== null && ontogglepin}
				<button
					class={circle}
					aria-label={pinned ? 'Unpin from Library' : 'Pin to Library'}
					title={pinned ? 'Unpin' : 'Pin to Library'}
					aria-pressed={pinned}
					onclick={ontogglepin}
				>
					<Bookmark size={18} strokeWidth={2.2} class={pinned ? 'fill-current text-key' : ''} />
				</button>
			{/if}
			{#if downloadSummary && (ondownload || onremovedownload)}
				<button
					class={circle}
					aria-label={downloadSummary.allDone ? 'Remove download' : downloadSummary.anyActive ? 'Cancel download' : 'Download all'}
					title={downloadSummary.allDone
						? 'Downloaded · Click to remove'
						: downloadSummary.anyActive
							? `Downloading (${downloadSummary.done}/${downloadSummary.total}) · Click to cancel`
							: 'Download for offline playback'}
					disabled={!canPlay}
					onclick={() => (downloadSummary.allDone || downloadSummary.anyActive ? onremovedownload?.() : ondownload?.())}
				>
					{#if downloadSummary.anyActive}
						<LoaderCircle size={18} class="animate-spin" />
					{:else if downloadSummary.allDone}
						<Check size={18} strokeWidth={2.4} />
					{:else}
						<Download size={18} strokeWidth={2.2} />
					{/if}
				</button>
			{/if}
			{@render extra?.()}
		</div>
	</div>
</div>
