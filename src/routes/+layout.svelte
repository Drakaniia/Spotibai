<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import MiniPlayer from '$lib/components/player/MiniPlayer.svelte';
	import PlayerSheet from '$lib/components/player/PlayerSheet.svelte';
	import BottomNav from '$lib/components/shell/BottomNav.svelte';
	import TopBar from '$lib/components/shell/TopBar.svelte';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

	let { children } = $props();
	let scrolled = $state(false);
	let scroller: HTMLElement | undefined;

	const isRootTab = $derived(['/', '/explore', '/library'].includes(page.url.pathname));
	const isLogin = $derived(page.url.pathname === '/login');
	const accent = $derived(player.accent);

	$effect(() => {
		void auth.init();
		void library.init();
		void player.init();
	});

	$effect(() => {
		const insets = (window as unknown as { SpotibaiInsets?: { top(): number; bottom(): number } }).SpotibaiInsets;
		if (!insets) return;
		const root = document.documentElement.style;
		root.setProperty('--safe-top', `${insets.top()}px`);
		root.setProperty('--safe-bottom', `${insets.bottom()}px`);
	});

	$effect(() => {
		const root = document.documentElement;
		root.dataset.surface = settings.pureBlack ? 'black' : 'dark';
		root.dataset.reducedMotion = settings.reducedMotion ? 'true' : 'false';
	});

	$effect(() => {
		page.url.pathname;
		if (scroller) scroller.scrollTop = 0;
		scrolled = false;
	});

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Escape' && player.expanded) player.expanded = false;
	}
</script>

<svelte:window {onkeydown} />

<div class="flex h-dvh flex-col bg-background text-on-surface" style="--accent: {accent}">
	<main
		bind:this={scroller}
		class="flex-1 overflow-y-auto overscroll-y-contain {player.track
			? 'pb-[calc(10rem+var(--safe-bottom,env(safe-area-inset-bottom,0px)))]'
			: 'pb-[calc(5.5rem+var(--safe-bottom,env(safe-area-inset-bottom,0px)))]'}"
		onscroll={(e) => (scrolled = e.currentTarget.scrollTop > 8)}
	>
		{#if isRootTab}
			<TopBar {scrolled} />
		{/if}
		{@render children()}
	</main>

	{#if !isLogin}
		<div class="fixed inset-x-0 bottom-0 z-20">
			<MiniPlayer />
			<BottomNav />
		</div>
	{/if}

	<PlayerSheet />
</div>
