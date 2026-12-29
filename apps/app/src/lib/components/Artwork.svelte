<script lang="ts">
	import { settings } from '$lib/state/settings.svelte';
	import {
		forgetArtworkLoaded,
		isArtworkLoaded,
		markArtworkLoaded,
		sizedArtwork
	} from '$lib/visual/artwork';

	let {
		src,
		width,
		aspect = 1,
		radius,
		eager = false,
		class: cls = ''
	}: {
		src: string | null | undefined;
		/** The CSS pixel width it renders at, so the CDN is asked for that size. */
		width: number;
		/** width / height. */
		aspect?: number;
		radius?: string;
		/** Eager for above-the-fold heroes; lazy everywhere else. */
		eager?: boolean;
		class?: string;
	} = $props();

	// googleusercontent answers bursts with 429 (lib/artwork.ts). A failed load
	// is retried once after a pause, then falls back to YouTube's own URL.
	let attempt = $state(0);
	let imgEl = $state<HTMLImageElement | null>(null);
	let retryTimer: ReturnType<typeof setTimeout> | undefined;
	const sized = $derived(!settings.hideCoverArt && src ? sizedArtwork(src, width, aspect) : null);
	const url = $derived(settings.hideCoverArt ? null : attempt >= 2 || sized === src ? src : sized);
	let loaded = $state(false);
	let lastSrc: string | null | undefined;
	let lastUrl: string | null | undefined;

	$effect.pre(() => {
		const nextSrc = src ?? null;
		// Snapshots replace queue entry objects every update; keep loaded state when the URL string is unchanged.
		if (nextSrc !== lastSrc) {
			lastSrc = nextSrc;
			clearTimeout(retryTimer);
			attempt = 0;
		}
	});

	$effect.pre(() => {
		const nextUrl = url ?? null;
		if (nextUrl !== lastUrl) {
			lastUrl = nextUrl;
			loaded = isArtworkLoaded(nextUrl);
		}
	});

	$effect(() => {
		const currentUrl = url;
		void attempt;
		if (currentUrl && imgEl?.complete && imgEl.naturalWidth > 0) {
			markArtworkLoaded(currentUrl);
			loaded = true;
		}
		return () => clearTimeout(retryTimer);
	});
</script>

<!-- A neutral placeholder until the image decodes, then a short fade; the 0.5px inner stroke is Apple's "has-borders". -->
<div
	class="relative isolate w-full overflow-hidden bg-joe artwork-stroke {cls}"
	style:aspect-ratio={String(aspect)}
	style:border-radius={radius}
>
	{#if url}
		{#key `${url}#${attempt}`}
			<img
				bind:this={imgEl}
				class="absolute inset-0 size-full object-cover opacity-0 transition-opacity duration-200 ease-out data-loaded:opacity-100"
				data-loaded={loaded || undefined}
				src={url}
				alt=""
				referrerpolicy="no-referrer"
				loading={eager ? 'eager' : 'lazy'}
				decoding="async"
				draggable="false"
				onload={() => {
					markArtworkLoaded(url);
					loaded = true;
				}}
				onerror={() => {
					forgetArtworkLoaded(url);
					loaded = false;
					if (attempt === 0) {
						clearTimeout(retryTimer);
						retryTimer = setTimeout(() => (attempt = 1), 1500);
					} else if (attempt === 1 && url !== src) {
						attempt = 2;
					}
				}}
			/>
		{/key}
	{/if}
</div>
