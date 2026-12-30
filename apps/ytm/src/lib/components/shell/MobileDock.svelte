<script lang="ts">
	import Compass from '@lucide/svelte/icons/compass';
	import House from '@lucide/svelte/icons/house';
	import Library from '@lucide/svelte/icons/library';
	import Search from '@lucide/svelte/icons/search';
	import { onMount, tick } from 'svelte';
	import { preloadCode } from '$app/navigation';
	import { page } from '$app/state';
	import { sizedArtwork } from '$lib/visual/artwork';
	import { liquidGlass } from '$lib/visual/liquidGlass';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import ForwardIcon from '../icons/ForwardIcon.svelte';
	import PauseIcon from '../icons/PauseIcon.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';

	const TABS = [
		[House, '/', 'Home'],
		[Compass, '/explore', 'Explore'],
		[Library, '/library', 'Library']
	] as const;

	let { collapsed, onExpand }: { collapsed: boolean; onExpand: () => void } = $props();
	let tabList: HTMLDivElement;
	let lastTab = $state(0);
	const path = $derived(page.url.pathname);
	const tab = $derived(TABS.findIndex(([, to]) => path === to || (to !== '/' && path.startsWith(`${to}/`))));
	const searchSelected = $derived(path === '/search');
	const activeTab = $derived(tab < 0 ? lastTab : tab);
	const track = $derived(player.track);
	const progress = $derived(track ? Math.min(1, player.positionSec / Math.max(1, player.durationSec)) : 0);
	const glass = $derived({ enabled: settings.liquidGlass, bezel: 20, depth: 20, resizeDelay: 350 });

	let startY = 0;

	// The dock mounts after the onboarding check, after the router's initial link scan.
	onMount(() => {
		for (const route of [...TABS.map(([, to]) => to), '/search'] as const) {
			if (route !== path) void preloadCode(route).catch(() => {});
		}
	});

	$effect(() => {
		if (tab >= 0) lastTab = tab;
	});

	async function expandNavigation(event: MouseEvent) {
		onExpand();
		if (event.detail === 0) {
			await tick();
			tabList.querySelectorAll('a')[activeTab]?.focus();
		}
	}

	function focusSearch(event: MouseEvent) {
		if (!searchSelected || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return;
		const input = document.getElementById('catalog-search');
		if (input) {
			event.preventDefault();
			input.focus({ preventScroll: true });
		}
	}
</script>

<div class="ot-mobile-dock md:hidden" data-collapsed={collapsed} style:--i={activeTab}>
	{#if track}
		<!-- The glass mini player: the full player grows out of it (playerMorph.ts). -->
		<section
			class="ot-mini glass-pill overflow-hidden"
			aria-label="Mini player"
			data-player-origin
			use:liquidGlass={glass}
			onpointerdown={(e) => (startY = e.clientY)}
			onpointerup={(e) => startY - e.clientY > 30 && (player.expanded = true)}
		>
			<button class="ot-mini-track" onclick={() => (player.expanded = true)} aria-label="Open player: {track.title}">
				{#if track.thumbnail}<img src={sizedArtwork(track.thumbnail, 96)} alt="" referrerpolicy="no-referrer" data-cover-origin />{/if}
				{#key track.videoId}
					<span class="ot-swap-in"><strong>{track.title}</strong><small class={player.error ? 'text-red' : ''}>{player.error ?? player.artistText}</small></span>
				{/key}
			</button>
			<button class="ot-press ot-mini-play" class:opacity-60={player.buffering} aria-label={player.playing ? 'Pause' : 'Play'} onclick={() => player.toggle()}>
				{#if player.playing}<PauseIcon size={26} />{:else}<PlayIcon size={26} />{/if}
			</button>
			<button class="ot-press" aria-label="Next" onclick={() => player.skip(1)}><ForwardIcon size={24} /></button>
			<!-- How far into the song, a hairline along the glass's foot. -->
			<span class="pointer-events-none absolute inset-x-6 bottom-[3px] h-[2px] overflow-hidden rounded-full bg-quaternary" aria-hidden="true">
				<span class="block h-full origin-left rounded-full bg-key transition-[scale] duration-500 ease-linear" style="scale: {progress} 1"></span>
			</span>
		</section>
	{/if}
	<nav class="ot-bottom-nav glass-pill" aria-label="Main navigation" use:liquidGlass={glass}>
		<div class="ot-dock-tabs" id="dock-tabs" bind:this={tabList} inert={collapsed}>
			<span class="ot-dock-pill" data-none={searchSelected || undefined} aria-hidden="true"></span>
			{#each TABS as [Glyph, to, name], index (to)}
				<a
					href={to}
					data-active={index === activeTab || undefined}
					aria-current={!searchSelected && index === activeTab ? (to === path ? 'page' : 'location') : undefined}
				><Glyph size={22} /><span>{name}</span></a>
			{/each}
		</div>
		{#if collapsed}
			<button class="ot-dock-expand" aria-label="Show navigation" aria-expanded="false" aria-controls="dock-tabs" onclick={expandNavigation}></button>
		{/if}
	</nav>
	<a class="ot-dock-search glass-pill ot-press" href="/search" aria-label="Search" aria-current={searchSelected ? 'page' : undefined} use:liquidGlass={glass} onclick={focusSearch}>
		<Search size={25} />
	</a>
</div>
