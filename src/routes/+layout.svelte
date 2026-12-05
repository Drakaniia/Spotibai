<!-- Shell after OpenTune (GPL-3.0): web/app/src/shell/AppShell.tsx and Appearance.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import '../app.css';
	import { page } from '$app/state';
	import PlayerSheet from '$lib/components/player/PlayerSheet.svelte';
	import MobileDock from '$lib/components/shell/MobileDock.svelte';
	import { installKeyboardFocus } from '$lib/keyboardFocus';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { startUpdater } from '$lib/updater';

	let { children } = $props();
	let scroller: HTMLElement | undefined = $state();
	let edgeShown = $state(false);

	const isLogin = $derived(page.url.pathname === '/login');

	$effect(() => {
		void auth.init();
		void library.init();
		void player.init();
	});

	$effect(() => installKeyboardFocus());
	$effect(() => startUpdater());

	// The Android shell reports the system bars' insets; a browser falls back to env().
	$effect(() => {
		const insets = (window as unknown as { SpotibaiInsets?: { top(): number; bottom(): number } }).SpotibaiInsets;
		if (!insets) return;
		const root = document.documentElement.style;
		root.setProperty('--safe-top', `${insets.top()}px`);
		root.setProperty('--safe-bottom', `${insets.bottom()}px`);
	});

	// Appearance: always dark (the app's one look), the seed colour from the artwork or the chosen accent.
	$effect(() => {
		const root = document.documentElement;
		root.dataset.appearance = 'dark';
		root.dataset.black = String(settings.pureBlack);
		root.dataset.motion = String(!settings.reducedMotion);
		root.dataset.homeGlow = 'true';
		root.style.setProperty('--ot-seed', player.accent);
	});

	// A new page opens at its top.
	$effect(() => {
		void page.url.pathname;
		if (scroller) scroller.scrollTop = 0;
		edgeShown = false;
	});

	function onkeydown(e: KeyboardEvent) {
		if (e.key === 'Escape' && player.expanded) player.expanded = false;
	}
</script>

<svelte:window {onkeydown} />

<div class="relative h-dvh overflow-hidden bg-page text-primary">
	<!-- The page scrolls under the floating dock and mini player. -->
	<main
		id="scrollable-page"
		bind:this={scroller}
		class="absolute inset-0 overflow-x-hidden overflow-y-auto overscroll-y-contain data-tint:bg-(--page-tint) data-tint:transition-[background-color] data-tint:duration-300 data-tint:ease-in"
		data-mini={(!isLogin && player.track) || undefined}
		onscroll={(e) => (edgeShown = e.currentTarget.scrollTop > 8)}
	>
		<div class="min-h-full">
			<!-- Each page rises in as it arrives. -->
			{#key page.url.pathname}
				<div class="ot-page">{@render children()}</div>
			{/key}
		</div>
	</main>
	<!-- Frosted glass that gathers along the top edge once the page scrolls under it. -->
	<div class="ot-scroll-edge" data-shown={edgeShown} aria-hidden="true"></div>

	{#if !isLogin}
		<MobileDock />
	{/if}

	<PlayerSheet />
</div>
