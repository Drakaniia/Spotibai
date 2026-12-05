<!-- Ported from OpenTune (GPL-3.0): web/app/src/shell/MobileDock.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import Compass from '@lucide/svelte/icons/compass';
	import House from '@lucide/svelte/icons/house';
	import Library from '@lucide/svelte/icons/library';
	import Search from '@lucide/svelte/icons/search';
	import Settings from '@lucide/svelte/icons/settings';
	import { page } from '$app/state';
	import { sizedArtwork } from '$lib/artwork';
	import { liquidGlass } from '$lib/liquidGlass';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import ForwardIcon from '../icons/ForwardIcon.svelte';
	import PauseIcon from '../icons/PauseIcon.svelte';
	import PlayIcon from '../icons/PlayIcon.svelte';

	const TABS = [
		[House, '/', 'Home'],
		[Compass, '/explore', 'Explore'],
		[Library, '/library', 'Library'],
		[Search, '/search', 'Search'],
		[Settings, '/settings', 'Settings']
	] as const;

	const path = $derived(page.url.pathname);
	const tab = $derived(TABS.findIndex(([, to]) => (to === '/' ? path === '/' : path.startsWith(to))));
	const track = $derived(player.track);
	const progress = $derived(track ? Math.min(1, player.positionSec / Math.max(1, player.durationSec)) : 0);

	let startY = 0;
</script>

<div class="ot-mobile-dock">
	{#if track}
		<!-- The glass mini player: the full player grows out of it (playerMorph.ts). -->
		<section
			class="ot-mini glass-pill relative overflow-hidden"
			aria-label="Mini player"
			data-player-origin
			use:liquidGlass={{ enabled: settings.liquidGlass, bezel: 20, depth: 20 }}
			onpointerdown={(e) => (startY = e.clientY)}
			onpointerup={(e) => startY - e.clientY > 30 && (player.expanded = true)}
		>
			<button class="ot-mini-track" onclick={() => (player.expanded = true)} aria-label="Open player: {track.title}">
				{#if track.thumbnail}<img src={sizedArtwork(track.thumbnail, 96)} alt="" referrerpolicy="no-referrer" data-cover-origin />{/if}
				{#key track.videoId}
					<span class="ot-swap-in"><strong>{track.title}</strong><small class={player.error ? 'text-red' : ''}>{player.error ?? player.artistText}</small></span>
				{/key}
			</button>
			<button class="ot-press" class:opacity-60={player.buffering} aria-label={player.playing ? 'Pause' : 'Play'} onclick={() => player.toggle()}>
				{#if player.playing}<PauseIcon size={26} />{:else}<PlayIcon size={26} />{/if}
			</button>
			<button class="ot-press" aria-label="Next" onclick={() => player.skip(1)}><ForwardIcon size={24} /></button>
			<!-- How far into the song, a hairline along the glass's foot. -->
			<span class="pointer-events-none absolute inset-x-6 bottom-[3px] h-[2px] overflow-hidden rounded-full bg-quaternary" aria-hidden="true">
				<span class="block h-full origin-left rounded-full bg-key transition-[scale] duration-500 ease-linear" style="scale: {progress} 1"></span>
			</span>
		</section>
	{/if}
	<nav class="ot-bottom-nav glass-pill" aria-label="Main navigation" use:liquidGlass={{ enabled: settings.liquidGlass, bezel: 22, depth: 22 }}>
		<!-- The pill under the open tab slides to each new one. -->
		<span class="ot-dock-pill" style="--i: {Math.max(0, tab)}" data-none={tab < 0 || undefined} aria-hidden="true"></span>
		{#each TABS as [Glyph, to, name] (to)}
			<a href={to} aria-current={TABS[tab]?.[1] === to ? 'page' : undefined}><Glyph size={21} /><span>{name}</span></a>
		{/each}
	</nav>
</div>
