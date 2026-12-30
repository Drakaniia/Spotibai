<script lang="ts">
	import '../app.css';
	import { afterNavigate, beforeNavigate, goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onMount } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import CastSheet from '$lib/components/player/CastSheet.svelte';
	import PlayerSheet from '$lib/components/player/PlayerSheet.svelte';
	import MobileDock from '$lib/components/shell/MobileDock.svelte';
	import MobileTopBar from '$lib/components/shell/MobileTopBar.svelte';
	import PlayerBar from '$lib/components/shell/PlayerBar.svelte';
	import SidePanel, { type SidePanelTab } from '$lib/components/shell/SidePanel.svelte';
	import SelectionBar from '$lib/components/shell/SelectionBar.svelte';
	import Sidebar from '$lib/components/shell/Sidebar.svelte';
	import TitleBar from '$lib/components/shell/TitleBar.svelte';
	import WindowBackdrop from '$lib/components/shell/WindowBackdrop.svelte';
	import ItemContextMenu from '$lib/components/music/ItemContextMenu.svelte';
	import UpdateModal from '$lib/components/shell/UpdateModal.svelte';
	import { installKeyboardFocus } from '$lib/platform/keyboardFocus';
	import { api } from '$lib/ipc';
	import { auth } from '$lib/state/auth.svelte';
	import { cast } from '$lib/state/cast.svelte';
	import { downloads } from '$lib/state/downloads.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { selection } from '$lib/state/selection.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { spotify } from '$lib/state/spotify.svelte';
	import { together } from '$lib/state/together.svelte';
	import { startUpdater } from '$lib/platform/updater.svelte';

	let { children } = $props();
	let scroller: HTMLElement | undefined = $state();
	let sidebar: Sidebar | undefined = $state();
	let sidebarCollapsed = $state(false);
	let sidebarWidth = $state(244);
	let sidePanel = $state<SidePanelTab | null>(null);
	let sheetPanel = $state<'lyrics' | 'queue' | null>(null);
	let edgeShown = $state(false);
	let dockCollapsed = $state(false);
	let checkingOnboarding = $state(true);
	let lastScrollTop = 0;
	let scrollRun = 0;
	const scrollPositions = new Map<string, number>();
	let restoreFrame = 0;
	const DOCK_SCROLL_THRESHOLD = 48;
	const desktop = new MediaQuery('(min-width: 768px)');
	const scrollKey = (url: URL) => `${url.pathname}${url.search}`;

	const isLogin = $derived(page.url.pathname === '/login');
	const isOnboarding = $derived(page.url.pathname === '/onboarding');
	const isMini = $derived(page.url.pathname === '/mini');
	const showShell = $derived(!isLogin && !isOnboarding && !isMini && !checkingOnboarding);
	const showMobileTopBar = $derived(
		showShell &&
			(page.url.pathname === '/settings' ||
				page.url.pathname.startsWith('/settings/'))
	);

	onMount(() => {
		if (isMini) {
			checkingOnboarding = false;
			return;
		}
		void spotify.init();
		void api.getOnboarding().then(async ({ pending }) => {
			if (pending && page.url.pathname !== '/onboarding') {
				await goto('/onboarding', { replaceState: true });
			}
		}).catch(() => {
			// If storage is unavailable, keep the app usable.
		}).finally(() => {
			checkingOnboarding = false;
		});
	});

	$effect(() => {
		if (isMini) {
			void library.init();
			void player.init();
			return;
		}
		void auth.init();
		void cast.init();
		void downloads.init();
		void library.init();
		void player.init();
		void together.init();
	});

	$effect(() => installKeyboardFocus());
	$effect(() => {
		if (isMini) return;
		return startUpdater();
	});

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
		root.dataset.scrollbars = settings.alwaysShowScrollbars ? 'always' : 'hidden';
		root.dataset.windowMaterial = settings.windowMaterial;
		root.dataset.homeGlow = 'true';
		root.style.setProperty('--ot-seed', player.accent);
	});

	$effect(() => {
		if (!desktop.current || isMini) return;
		void api.windowSetAlwaysOnTop(settings.alwaysOnTop).catch(() => {});
	});

	$effect(() => {
		if (!desktop.current || isMini) return;
		void api.windowSetMaterial(settings.windowMaterial, true).catch(() => {});
	});

	beforeNavigate(({ from }) => {
		selection.clear();
		if (restoreFrame) {
			cancelAnimationFrame(restoreFrame);
			restoreFrame = 0;
		}
		if (scroller && from) {
			scrollPositions.set(scrollKey(from.url), scroller.scrollTop);
		}
	});

	// Fresh navigations open at the top; Back/Forward restores the saved scroll position.
	afterNavigate(({ type, to }) => {
		if (!scroller || !to) return;
		const target = type === 'popstate' ? (scrollPositions.get(scrollKey(to.url)) ?? 0) : 0;
		let attempts = 0;
		const apply = () => {
			restoreFrame = 0;
			if (!scroller) return;
			const max = Math.max(0, scroller.scrollHeight - scroller.clientHeight);
			const next = Math.min(target, max);
			scroller.scrollTop = next;
			lastScrollTop = next;
			edgeShown = next > 8;
			if (type === 'popstate' && next < target && attempts < 24) {
				attempts++;
				restoreFrame = requestAnimationFrame(apply);
			}
		};
		expandDock();
		apply();
		if (type === 'popstate' && target > 0 && scroller.scrollTop < target) {
			restoreFrame = requestAnimationFrame(apply);
		}
	});

	function expandDock() {
		dockCollapsed = false;
		scrollRun = 0;
	}

	function onscroll({ currentTarget }: Event & { currentTarget: HTMLElement }) {
		const bottom = Math.max(0, currentTarget.scrollHeight - currentTarget.clientHeight);
		const top = Math.min(bottom, Math.max(0, currentTarget.scrollTop));
		const delta = top - lastScrollTop;
		lastScrollTop = top;
		edgeShown = top > 8;

		if (top === 0) expandDock();
		if (delta === 0 || top === 0) return;
		if (Math.sign(delta) !== Math.sign(scrollRun)) scrollRun = 0;
		scrollRun += delta;
		if (scrollRun >= DOCK_SCROLL_THRESHOLD) dockCollapsed = true;
		if (scrollRun <= -DOCK_SCROLL_THRESHOLD) expandDock();
	}

	function toggleSidePanel(tab: SidePanelTab) {
		sidePanel = sidePanel === tab ? null : tab;
	}

	function onkeydown(e: KeyboardEvent) {
		if (isOnboarding || e.defaultPrevented) return;
		const target = e.target as HTMLElement | null;
		const typing =
			!!target &&
			(target.tagName === 'INPUT' ||
				target.tagName === 'TEXTAREA' ||
				target.tagName === 'SELECT' ||
				target.isContentEditable);

		if (e.key === 'Escape') {
			if (player.expanded) player.expanded = false;
			else if (selection.active) selection.clear();
			else if (sidePanel) sidePanel = null;
			return;
		}
		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
			e.preventDefault();
			if (desktop.current && sidebar) {
				sidebar.focusSearch();
			} else if (page.url.pathname === '/search') {
				document.getElementById('catalog-search')?.focus();
			} else {
				void goto('/search');
			}
			return;
		}
		if (typing) return;

		if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'b') {
			e.preventDefault();
			sidebar?.toggleCollapse();
		} else if (e.key === '/') {
			e.preventDefault();
			if (desktop.current && sidebar) sidebar.focusSearch();
			else if (page.url.pathname === '/search') document.getElementById('catalog-search')?.focus();
			else void goto('/search');
		} else if (e.altKey && e.key === 'ArrowLeft') {
			e.preventDefault();
			history.back();
		} else if (e.altKey && e.key === 'ArrowRight') {
			e.preventDefault();
			history.forward();
		} else if (e.code === 'Space' && !e.ctrlKey && !e.metaKey && !e.altKey && player.track) {
			if (target?.closest('button, a, [role="slider"]')) return;
			e.preventDefault();
			player.toggle();
		} else if (e.key.toLowerCase() === 'm' && !e.ctrlKey && !e.metaKey && !e.altKey) {
			e.preventDefault();
			player.toggleMute();
		}
	}

	function oncontextmenu(e: MouseEvent) {
		const target = e.target as HTMLElement | null;
		if (
			target &&
			(target.tagName === 'INPUT' ||
				target.tagName === 'TEXTAREA' ||
				target.tagName === 'SELECT' ||
				target.isContentEditable)
		) {
			return;
		}
		e.preventDefault();
	}
</script>

<svelte:window {onkeydown} {oncontextmenu} />

{#if isMini}
	{@render children()}
{:else}
<div class="ot-shell-root relative flex h-dvh flex-col overflow-hidden bg-page text-primary">
	{#if showShell && desktop.current}
		<WindowBackdrop />
	{/if}

	<div class="relative z-10 flex min-h-0 flex-1 overflow-hidden">
		{#if showShell && desktop.current}
			<Sidebar bind:this={sidebar} bind:collapsed={sidebarCollapsed} bind:width={sidebarWidth} />
		{/if}

		<!-- The page scrolls under the floating dock on mobile, and inside the desktop shell frame. -->
		<div class="relative flex min-w-0 flex-1 flex-col">
			{#if !isLogin && desktop.current}
				<TitleBar minimal={isOnboarding || checkingOnboarding} scrolled={edgeShown} />
			{/if}
			<main
				id="scrollable-page"
				bind:this={scroller}
				class="relative min-w-0 flex-1 overflow-x-hidden overflow-y-auto overscroll-none data-tint:bg-(--page-tint) data-tint:transition-[background-color] data-tint:duration-300 data-tint:ease-in"
				data-mini={(showShell && player.track) || undefined}
				{onscroll}
			>
				<div class="min-h-full" class:onboarding-body={isOnboarding} aria-busy={checkingOnboarding || undefined}>
					{#if showMobileTopBar}
						<MobileTopBar />
					{/if}
					{#if !checkingOnboarding || isOnboarding}
						{#key page.url.pathname}
							<div class:ot-page={!isOnboarding} class:onboarding-content={isOnboarding}>{@render children()}</div>
						{/key}
					{/if}
				</div>
			</main>
			{#if showShell && desktop.current}
				<SelectionBar />
			{/if}
		</div>
		<!-- Frosted glass that gathers along the top edge once the page scrolls under it (mobile). -->
		{#if !isOnboarding}<div class="ot-scroll-edge md:hidden" data-shown={edgeShown} aria-hidden="true"></div>{/if}

		{#if showShell && desktop.current}
			<SidePanel bind:panel={sidePanel} />
		{/if}
	</div>

	{#if showShell}
		{#if desktop.current}
			<PlayerBar
				lyricsOpen={sidePanel === 'lyrics'}
				queueOpen={sidePanel === 'queue'}
				onToggleLyrics={() => toggleSidePanel('lyrics')}
				onToggleQueue={() => toggleSidePanel('queue')}
				onToggleMini={() => void api.windowToggleMini().catch(() => {})}
			/>
		{:else}
			<MobileDock collapsed={dockCollapsed} onExpand={expandDock} />
		{/if}
	{/if}

	<div
		role={player.expanded ? 'dialog' : undefined}
		aria-modal={player.expanded || undefined}
		aria-label={player.expanded ? 'Now Playing' : undefined}
	>
		{#if !isOnboarding}<PlayerSheet bind:panel={sheetPanel} />{/if}
		<CastSheet />
		<UpdateModal />
		<ItemContextMenu />
	</div>
</div>
{/if}

<style>
	#scrollable-page > .onboarding-body { display: flex; flex-direction: column; padding-bottom: 0; }
	.onboarding-content { display: flex; flex: 1; flex-direction: column; }
</style>
