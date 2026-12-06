<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/Artwork.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { sizedArtwork } from '$lib/visual/artwork';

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

	let loaded = $state(false);
	// googleusercontent answers bursts with 429 (lib/artwork.ts). A failed load
	// is retried once after a pause, then falls back to YouTube's own URL.
	let attempt = $state(0);
	let imgEl = $state<HTMLImageElement | null>(null);
	let retryTimer: ReturnType<typeof setTimeout> | undefined;
	const sized = $derived(src ? sizedArtwork(src, width, aspect) : null);
	const url = $derived(attempt >= 2 || sized === src ? src : sized);

	$effect.pre(() => {
		void src;
		clearTimeout(retryTimer);
		loaded = false;
		attempt = 0;
	});

	$effect(() => {
		void url;
		if (imgEl?.complete && imgEl.naturalWidth > 0) loaded = true;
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
				onload={() => (loaded = true)}
				onerror={() => {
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
