<script lang="ts">
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import House from '@lucide/svelte/icons/house';
	import LibraryBig from '@lucide/svelte/icons/library-big';
	import Play from '@lucide/svelte/icons/play';
	import Search from '@lucide/svelte/icons/search';
	import Artwork from '$lib/components/Artwork.svelte';
	import { liquidGlass } from '$lib/visual/liquidGlass';
	import type { SavedItem } from '$lib/ipc';
	import type { OnboardingAppearance } from '$lib/state/settings.svelte';

	let { appearance, picks, preview }: { appearance: OnboardingAppearance; picks: SavedItem[]; preview: boolean } = $props();
	const accent = $derived(appearance.artworkAccent ? '#e99c89' : appearance.seedColor);
</script>

<div class="cover" class:preview>
	<img src="/onboarding/record.webp" alt="" class="record" fetchpriority="high" />
	{#if preview}
		<div class="mock" style:--preview-accent={accent} data-black={appearance.pureBlack} role="img" aria-label="Live preview of Home and the glass dock">
			<header><Disc3 size={19} /><span>Home</span></header>
			<div class="mock-covers" aria-hidden="true">
				{#each [picks[0], picks[1], picks[2]] as artist, index (index)}
					<div class="mock-cover">
						{#if artist?.thumbnail}
							<Artwork src={artist.thumbnail} width={150} radius="10px" eager />
						{:else}
							<img src="/onboarding/record.webp" alt="" loading="lazy" />
						{/if}
					</div>
				{/each}
			</div>
			<div class="mini" aria-hidden="true">
				<img src="/onboarding/record.webp" alt="" width="36" height="36" />
				<div><strong>Now playing</strong><span></span></div>
				<Play size={15} fill="currentColor" />
			</div>
			<div class="dock" use:liquidGlass={{ enabled: appearance.liquidGlass, bezel: 14, depth: 10 }} aria-hidden="true">
				<House size={16} class="active" /><Search size={16} /><LibraryBig size={16} />
			</div>
		</div>
	{/if}
</div>

<style>
	.cover { position: relative; overflow: hidden; display: grid; place-items: center; min-height: 120px; aspect-ratio: 3 / 1; border: 1px solid #ffffff18; border-radius: 19px; background: #291621; isolation: isolate; }
	.record { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; object-position: 58% 54%; }
	.preview { min-height: 250px; aspect-ratio: auto; padding: 16px; }
	.preview .record { filter: brightness(.61); }
	.mock { position: relative; display: grid; gap: 10px; width: min(100%, 285px); justify-self: center; padding: 14px; overflow: hidden; border: 1px solid #ffffff33; border-radius: 20px; background: color-mix(in srgb, var(--preview-accent) 15%, #201a20); box-shadow: 0 18px 42px #17091390; color: var(--ob-text); }
	.mock[data-black='true'] { background: #080608; }
	.mock header { display: flex; gap: 8px; align-items: center; color: var(--preview-accent); font-size: .88rem; font-weight: 700; }
	.mock header span { color: var(--ob-text); }
	.mock-covers { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
	.mock-cover { overflow: hidden; aspect-ratio: 1; border-radius: 10px; background: #4b2336; }
	.mock-cover img { width: 100%; height: 100%; object-fit: cover; }
	.mock-cover:nth-child(2) img { object-position: 80%; filter: hue-rotate(22deg); }
	.mock-cover:nth-child(3) img { object-position: 12%; filter: hue-rotate(-32deg); }
	.mini { display: grid; grid-template-columns: auto 1fr auto; gap: 9px; align-items: center; border: 1px solid #ffffff1f; border-radius: 11px; padding: 5px 8px 5px 5px; background: color-mix(in srgb, var(--preview-accent) 12%, #ffffff0a); }
	.mini img { aspect-ratio: 1; border-radius: 5px; object-fit: cover; }
	.mini strong { display: block; font-size: .68rem; }
	.mini span { display: block; width: 68%; height: 2px; margin-top: 5px; border-radius: 10px; background: linear-gradient(to right, var(--preview-accent) 42%, #ffffff36 42%); }
	.dock { display: flex; justify-content: space-around; align-items: center; width: 72%; height: 36px; justify-self: center; margin-top: -1px; border-radius: 99px; border: 1px solid #ffffff30; background: #ffffff15; backdrop-filter: blur(12px); }
	.dock:global([data-liquid]) { background: #ffffff0a; backdrop-filter: var(--liquid-filter) saturate(145%); }
	.dock :global(.active) { color: var(--preview-accent); }
	@media (min-width: 820px) {
		.cover { align-self: stretch; min-height: 472px; aspect-ratio: auto; border-radius: 24px; }
		.record { object-position: 59% center; }
	}
</style>
