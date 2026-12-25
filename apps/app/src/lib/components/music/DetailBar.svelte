<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import Download from '@lucide/svelte/icons/download';
	import LoaderCircle from '@lucide/svelte/icons/loader-circle';
	import { goto } from '$app/navigation';
	import type { ListDownloadSummary } from '$lib/state/downloads.svelte';
	import Artwork from '../Artwork.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';

	let {
		title,
		thumbnail = null,
		watch,
		onplay,
		canPlay = true,
		round = false,
		overPhoto = false,
		downloadSummary = null,
		ondownload,
		onremovedownload
	}: {
		title: string;
		thumbnail?: string | null;
		/** The page's own heading: once it has scrolled up under the bar, the bar names the page. */
		watch: HTMLElement | undefined;
		onplay?: () => void;
		canPlay?: boolean;
		/** An artist's photo is drawn round. */
		round?: boolean;
		/** The bar starts over a photograph (an artist's), where Back needs a dark glass of its own. */
		overPhoto?: boolean;
		downloadSummary?: ListDownloadSummary | null;
		ondownload?: () => void;
		onremovedownload?: () => void;
	} = $props();

	let bar: HTMLDivElement | undefined = $state();
	let stuck = $state(false);

	$effect(() => {
		const page = document.getElementById('scrollable-page');
		if (!page) return;
		const heading = watch;
		// This bar has its own glass; the page's top-edge blur would only smear it.
		page.dataset.ownBar = '';
		let frame = 0;
		const mark = () => {
			frame = 0;
			const h = heading?.getBoundingClientRect();
			const strip = bar?.getBoundingClientRect();
			if (h && strip) stuck = h.bottom <= strip.bottom;
		};
		const onScroll = () => {
			if (!frame) frame = requestAnimationFrame(mark);
		};
		mark();
		page.addEventListener('scroll', onScroll, { passive: true });
		return () => {
			page.removeEventListener('scroll', onScroll);
			cancelAnimationFrame(frame);
			delete page.dataset.ownBar;
		};
	});

	// Back where the visitor came from; a page opened straight from a link goes Home instead.
	const back = () => (history.length > 1 ? history.back() : void goto('/'));
</script>

<div bind:this={bar} class="ot-detail-bar" data-stuck={stuck || undefined} data-over-photo={overPhoto || undefined}>
	<button class="ot-detail-back" aria-label="Back" title="Back" onclick={back}>
		<ChevronLeft size={22} strokeWidth={2.4} />
	</button>
	<div class="ot-detail-bar-title" aria-hidden={!stuck}>
		{#if thumbnail}
			<span class="size-8 shrink-0"><Artwork src={thumbnail} width={32} radius={round ? '999px' : '6px'} /></span>
		{/if}
		<span class="min-w-0 truncate type-title-3-emphasized">{title}</span>
	</div>
	{#if downloadSummary && (ondownload || onremovedownload)}
		<button
			class="ot-detail-back me-1.5 {downloadSummary.allDone ? '!text-key' : ''}"
			aria-label={downloadSummary.allDone ? `Remove downloaded ${title}` : downloadSummary.anyActive ? `Cancel downloading ${title} (${downloadSummary.done} of ${downloadSummary.total})` : `Download ${title}`}
			title={downloadSummary.allDone
				? 'Downloaded · Click to remove'
				: downloadSummary.anyActive
					? `Downloading ${downloadSummary.done}/${downloadSummary.total} · Click to cancel`
					: 'Download all'}
			tabindex={stuck ? 0 : -1}
			aria-hidden={!stuck}
			onclick={() => (downloadSummary.allDone || downloadSummary.anyActive ? onremovedownload?.() : ondownload?.())}
		>
			{#if downloadSummary.anyActive}
				<LoaderCircle size={16} class="animate-spin text-key" />
			{:else if downloadSummary.allDone}
				<Check size={16} strokeWidth={2.6} />
			{:else}
				<Download size={16} />
			{/if}
		</button>
	{/if}
	{#if onplay}
		<button
			class="ot-detail-bar-play"
			aria-label="Play {title}"
			tabindex={stuck ? 0 : -1}
			aria-hidden={!stuck}
			onclick={onplay}
			disabled={!canPlay}
		>
			<PlayIcon size={15} />
		</button>
	{/if}
</div>
