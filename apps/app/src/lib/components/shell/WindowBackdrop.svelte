<script lang="ts">
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

	const cover = $derived(
		settings.artworkAccent && !settings.hideCoverArt ? (player.track?.thumbnail ?? null) : null
	);
	const clear = $derived(settings.windowMaterial !== 'off');
</script>

{#if settings.artworkAccent}
	<div
		class="pointer-events-none absolute inset-x-0 top-0 z-0 h-[520px] overflow-hidden"
		aria-hidden="true"
	>
		{#if cover && !settings.reducedMotion}
			{#key cover}
				<img
					src={cover}
					alt=""
					decoding="async"
					class="ot-window-backdrop-img absolute -inset-12 h-[calc(100%+96px)] w-[calc(100%+96px)] max-w-none object-cover opacity-[0.38] blur-[96px] saturate-[1.35]"
				/>
			{/key}
		{/if}
		<div
			class="absolute inset-0 transition-colors duration-700"
			style:background={clear
				? 'linear-gradient(to bottom, color-mix(in srgb, var(--ot-seed) 20%, transparent) 0%, color-mix(in srgb, var(--ot-seed) 6%, transparent) 55%, transparent 100%)'
				: 'linear-gradient(to bottom, color-mix(in srgb, var(--ot-seed) 16%, transparent) 0%, color-mix(in srgb, var(--pageBG) 72%, color-mix(in srgb, var(--ot-seed) 14%, transparent)) 50%, var(--pageBG) 100%)'}
		></div>
	</div>
{/if}

<style>
	.ot-window-backdrop-img {
		-webkit-mask-image: linear-gradient(to bottom, #000 0%, #000 45%, transparent 100%);
		mask-image: linear-gradient(to bottom, #000 0%, #000 45%, transparent 100%);
		animation: ot-backdrop-fade 0.8s var(--ot-ease-mac) both;
	}
	@keyframes ot-backdrop-fade {
		from {
			opacity: 0;
		}
	}
</style>
