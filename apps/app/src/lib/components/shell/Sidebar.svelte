<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { MediaQuery } from 'svelte/reactivity';
	import AudioWaveform from '@lucide/svelte/icons/audio-waveform';
	import BarChart3 from '@lucide/svelte/icons/bar-chart-3';
	import Compass from '@lucide/svelte/icons/compass';
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import Heart from '@lucide/svelte/icons/heart';
	import House from '@lucide/svelte/icons/house';
	import Library from '@lucide/svelte/icons/library';
	import ListMusic from '@lucide/svelte/icons/list-music';
	import PanelLeftClose from '@lucide/svelte/icons/panel-left-close';
	import PanelLeftOpen from '@lucide/svelte/icons/panel-left-open';
	import Podcast from '@lucide/svelte/icons/podcast';
	import Radio from '@lucide/svelte/icons/radio';
	import Search from '@lucide/svelte/icons/search';
	import Settings from '@lucide/svelte/icons/settings';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import Users from '@lucide/svelte/icons/users';
	import X from '@lucide/svelte/icons/x';
	import { library } from '$lib/state/library.svelte';
	import Artwork from '../Artwork.svelte';

	const CORE_NAV = [
		{ icon: House, to: '/', label: 'Home' },
		{ icon: Compass, to: '/explore', label: 'Explore' },
		{ icon: Library, to: '/library', label: 'Library' },
		{ icon: Search, to: '/search', label: 'Search' }
	] as const;

	const DISCOVER_NAV = [
		{ icon: Podcast, to: '/podcasts', label: 'Podcasts' },
		{ icon: Radio, to: '/radio', label: 'Radio' },
		{ icon: Disc3, to: '/dj', label: 'DJ Mix' },
		{ icon: Sparkles, to: '/blend', label: 'Taste Blend' },
		{ icon: AudioWaveform, to: '/recognize', label: 'Recognize' }
	] as const;

	const YOUR_MUSIC_NAV = [
		{ icon: Heart, to: '/library?tab=liked', label: 'Liked Songs' },
		{ icon: Users, to: '/together', label: 'Listen Together' },
		{ icon: BarChart3, to: '/stats', label: 'Stats' }
	] as const;

	const DEFAULT_W = 244;
	const MIN_W = 200;
	const MAX_W = 420;
	const COLLAPSE_THRESHOLD = 150;
	const RAIL_W = 64;

	let {
		collapsed = $bindable(false),
		width = $bindable(DEFAULT_W)
	}: { collapsed?: boolean; width?: number } = $props();

	let asideEl = $state<HTMLElement | undefined>();
	let playlistListEl = $state<HTMLElement | undefined>();
	let searchInputEl = $state<HTMLInputElement | undefined>();
	let dragging = $state(false);
	let manualFold = $state<boolean | null>(null);
	let searchQuery = $state('');
	let searchTimer: ReturnType<typeof setTimeout> | undefined;
	let dragStartX = 0;
	let dragStartW = DEFAULT_W;

	let pill = $state<{ top: number; left: number; width: number; height: number; clipTop: number; clipBottom: number; visible: boolean }>({
		top: 0,
		left: 10,
		width: 0,
		height: 34,
		clipTop: 0,
		clipBottom: 0,
		visible: false
	});

	const narrowDesktop = new MediaQuery('(max-width: 899px)');
	const path = $derived(page.url.pathname);
	const tabParam = $derived(page.url.searchParams.get('tab'));
	const playlists = $derived(
		library.snapshot.isRemote ? library.snapshot.savedPlaylists : library.snapshot.localPlaylists
	);

	// Mirror search URL so back/forward keeps sidebar search input in sync.
	$effect(() => {
		if (path === '/search') {
			searchQuery = page.url.searchParams.get('q') ?? '';
		}
	});

	// Hydrate persisted width / manual fold choice once.
	$effect(() => {
		try {
			const raw = localStorage.getItem('spotibai.sidebar');
			if (!raw) return;
			const parsed = JSON.parse(raw) as { collapsed?: boolean; width?: number };
			if (typeof parsed.width === 'number' && parsed.width >= MIN_W && parsed.width <= MAX_W) {
				width = parsed.width;
			}
			if (typeof parsed.collapsed === 'boolean') {
				manualFold = parsed.collapsed;
				collapsed = parsed.collapsed;
			}
		} catch {
			// Ignore malformed storage.
		}
	});

	// Auto-fold below 900px unless the user explicitly toggled it.
	$effect(() => {
		if (manualFold === null) {
			collapsed = narrowDesktop.current;
		}
	});

	function activeKey(): string | null {
		if (path === '/library' && tabParam === 'liked') return '/library?tab=liked';
		if (path === '/settings' || path.startsWith('/settings/')) return '/settings';
		for (const item of [...CORE_NAV, ...DISCOVER_NAV, ...YOUR_MUSIC_NAV]) {
			if (item.to === '/library?tab=liked') continue;
			if (path === item.to || (item.to !== '/' && path.startsWith(`${item.to}/`))) {
				return item.to;
			}
		}
		for (const pl of playlists) {
			const to = `/playlist/${encodeURIComponent(pl.id)}`;
			if (path === to) return to;
		}
		return null;
	}

	const currentKey = $derived(activeKey());

	function updatePill() {
		if (!asideEl) return;
		const key = currentKey;
		if (!key) {
			pill.visible = false;
			return;
		}
		const row = asideEl.querySelector<HTMLElement>(`[data-nav-key="${CSS.escape(key)}"]`);
		if (!row) {
			pill.visible = false;
			return;
		}
		const aRect = asideEl.getBoundingClientRect();
		const rRect = row.getBoundingClientRect();
		let clipTop = 0;
		let clipBottom = 0;
		if (key.startsWith('/playlist/') && playlistListEl) {
			const lRect = playlistListEl.getBoundingClientRect();
			clipTop = Math.max(0, lRect.top - rRect.top);
			clipBottom = Math.max(0, rRect.bottom - lRect.bottom);
			if (clipTop + clipBottom >= rRect.height) {
				pill.visible = false;
				return;
			}
		}
		pill = {
			top: rRect.top - aRect.top,
			left: rRect.left - aRect.left,
			width: rRect.width,
			height: rRect.height,
			clipTop,
			clipBottom,
			visible: true
		};
	}

	$effect(() => {
		void currentKey;
		void collapsed;
		void width;
		void playlists.length;
		const id = requestAnimationFrame(updatePill);
		return () => cancelAnimationFrame(id);
	});

	function persist() {
		try {
			localStorage.setItem('spotibai.sidebar', JSON.stringify({ collapsed, width }));
		} catch {
			// Ignore storage failures.
		}
	}

	function onSearchInput() {
		clearTimeout(searchTimer);
		const q = searchQuery.trim();
		searchTimer = setTimeout(() => {
			if (q) {
				const hadFocus = document.activeElement === searchInputEl;
				void goto(`/search?q=${encodeURIComponent(q)}`, { replaceState: path === '/search' }).then(() => {
					if (hadFocus) searchInputEl?.focus();
				});
			} else if (path === '/search') {
				const hadFocus = document.activeElement === searchInputEl;
				void goto('/search', { replaceState: true }).then(() => {
					if (hadFocus) searchInputEl?.focus();
				});
			}
		}, 180);
	}

	function onSearchSubmit(e: SubmitEvent) {
		e.preventDefault();
		clearTimeout(searchTimer);
		const q = searchQuery.trim();
		void goto(q ? `/search?q=${encodeURIComponent(q)}` : '/search');
	}

	function beginDrag(e: PointerEvent) {
		e.preventDefault();
		(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
		dragging = true;
		dragStartX = e.clientX;
		dragStartW = collapsed ? RAIL_W : width;
	}

	function moveDrag(e: PointerEvent) {
		if (!dragging) return;
		const next = dragStartW + (e.clientX - dragStartX);
		if (next < COLLAPSE_THRESHOLD) {
			collapsed = true;
			manualFold = true;
		} else {
			collapsed = false;
			manualFold = false;
			width = Math.min(MAX_W, Math.max(MIN_W, next));
		}
	}

	function endDrag() {
		if (!dragging) return;
		dragging = false;
		persist();
		requestAnimationFrame(updatePill);
	}

	function resetSidebar() {
		collapsed = false;
		manualFold = false;
		width = DEFAULT_W;
		persist();
	}

	export function toggleCollapse() {
		collapsed = !collapsed;
		manualFold = collapsed;
		persist();
	}

	export function focusSearch() {
		if (collapsed) {
			void goto('/search');
			return;
		}
		searchInputEl?.focus();
		searchInputEl?.select();
	}
</script>

<aside
	bind:this={asideEl}
	class="ot-sidebar relative z-10 hidden flex-none flex-col border-r border-[var(--labelDivider)] select-none md:flex {dragging
		? ''
		: 'transition-[width] duration-[240ms] ease-[var(--ot-ease-mac)]'}"
	style:width="{collapsed ? RAIL_W : width}px"
	aria-label="Sidebar"
>
	<!-- Sliding active selection pill (OpenTune ChromePill) -->
	<div
		aria-hidden="true"
		class="ot-chrome-pill pointer-events-none absolute top-0 left-0 rounded-[8px] bg-[var(--navSidebarSelectedState)]"
		style:transform="translate3d({pill.left}px, {pill.top}px, 0)"
		style:width="{pill.width}px"
		style:height="{pill.height}px"
		style:clip-path="inset({pill.clipTop}px 0 {pill.clipBottom}px 0 round 8px)"
		style:opacity={pill.visible ? 1 : 0}
	></div>

	<!-- Wordmark + drag strip -->
	<div data-tauri-drag-region class="flex h-11 flex-none items-center {collapsed ? 'justify-center px-2' : 'px-3.5'}">
		<a
			href="/"
			title="Spotibai"
			class="flex h-9 items-center gap-2.5 rounded-[8px] px-1.5 text-primary no-underline transition-colors hover:bg-quinary"
		>
			<span class="grid size-6 flex-none place-items-center rounded-[6px] bg-key-bg text-white">
				<Disc3 size={15} />
			</span>
			{#if !collapsed}
				<span class="truncate text-[16px] font-semibold tracking-tight">Spotibai</span>
			{/if}
		</a>
	</div>

	<!-- Embedded search field -->
	<div class="px-2.5 pb-2.5">
		{#if collapsed}
			<a
				href="/search"
				title="Search (Ctrl+K)"
				aria-label="Search"
				class="grid h-8 w-full place-items-center rounded-[8px] bg-[var(--systemQuaternary)] text-secondary transition-colors hover:bg-quinary hover:text-primary"
			>
				<Search size={15} />
			</a>
		{:else}
			<form class="relative" role="search" onsubmit={onSearchSubmit}>
				<Search size={14} class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-tertiary" aria-hidden="true" />
				<input
					id="sidebar-search"
					bind:this={searchInputEl}
					type="search"
					autocomplete="off"
					bind:value={searchQuery}
					oninput={onSearchInput}
					onkeydown={(e) => {
						if (e.key === 'Escape' && searchQuery) {
							e.stopPropagation();
							searchQuery = '';
							onSearchInput();
						}
					}}
					placeholder="Search"
					aria-label="Search"
					class="h-8 w-full rounded-[8px] border border-transparent bg-[var(--systemQuaternary)] pr-7 pl-8 text-[13px] text-primary transition-colors placeholder:text-tertiary focus:border-key/70 focus:outline-none [&::-webkit-search-cancel-button]:hidden"
				/>
				{#if searchQuery}
					<button
						type="button"
						aria-label="Clear search"
						class="absolute top-1/2 right-1.5 grid size-5 -translate-y-1/2 place-items-center rounded-[5px] text-tertiary hover:bg-quinary hover:text-primary"
						onclick={() => {
							searchQuery = '';
							onSearchInput();
							searchInputEl?.focus();
						}}
					>
						<X size={12} />
					</button>
				{/if}
			</form>
		{/if}
	</div>

	<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
		<!-- Core nav -->
		<nav class="flex flex-col gap-0.5 px-2.5" aria-label="Main navigation">
			{#each CORE_NAV as item (item.to)}
				{@const active = currentKey === item.to}
				{@const NavIcon = item.icon}
				<a
					href={item.to}
					data-nav-key={item.to}
					title={collapsed ? item.label : undefined}
					aria-current={active ? 'page' : undefined}
					class="relative z-10 flex h-[34px] items-center rounded-[8px] transition-colors duration-[120ms] {collapsed
						? 'justify-center px-0'
						: 'gap-2.5 px-2.5'} {active
						? 'font-medium text-primary'
						: 'text-secondary hover:bg-quinary hover:text-primary'}"
				>
					<NavIcon size={17} class="flex-none text-key" />
					{#if !collapsed}
						<span class="truncate text-[13.5px]">{item.label}</span>
					{/if}
				</a>
			{/each}
		</nav>

		<!-- Discover group -->
		<div class="mt-3 px-2.5">
			{#if !collapsed}
				<p class="px-2.5 pb-1 text-[11.5px] font-semibold text-tertiary">Discover</p>
			{/if}
			<nav class="flex flex-col gap-0.5" aria-label="Discover">
				{#each DISCOVER_NAV as item (item.to)}
					{@const active = currentKey === item.to}
					{@const NavIcon = item.icon}
					<a
						href={item.to}
						data-nav-key={item.to}
						title={collapsed ? item.label : undefined}
						aria-current={active ? 'page' : undefined}
						class="relative z-10 flex h-[34px] items-center rounded-[8px] transition-colors duration-[120ms] {collapsed
							? 'justify-center px-0'
							: 'gap-2.5 px-2.5'} {active
							? 'font-medium text-primary'
							: 'text-secondary hover:bg-quinary hover:text-primary'}"
					>
						<NavIcon size={17} class="flex-none text-key" />
						{#if !collapsed}
							<span class="truncate text-[13.5px]">{item.label}</span>
						{/if}
					</a>
				{/each}
			</nav>
		</div>

		<!-- Your music group -->
		<div class="mt-3 px-2.5">
			{#if !collapsed}
				<p class="px-2.5 pb-1 text-[11.5px] font-semibold text-tertiary">Your music</p>
			{/if}
			<nav class="flex flex-col gap-0.5" aria-label="Your music">
				{#each YOUR_MUSIC_NAV as item (item.to)}
					{@const active = currentKey === item.to}
					{@const NavIcon = item.icon}
					<a
						href={item.to}
						data-nav-key={item.to}
						title={collapsed ? item.label : undefined}
						aria-current={active ? 'page' : undefined}
						class="relative z-10 flex h-[34px] items-center rounded-[8px] transition-colors duration-[120ms] {collapsed
							? 'justify-center px-0'
							: 'gap-2.5 px-2.5'} {active
							? 'font-medium text-primary'
							: 'text-secondary hover:bg-quinary hover:text-primary'}"
					>
						<NavIcon size={17} class="flex-none text-key" />
						{#if !collapsed}
							<span class="min-w-0 flex-1 truncate text-[13.5px]">{item.label}</span>
							{#if item.to === '/library?tab=liked'}
								<span class="text-[11px] tabular-nums text-tertiary">{library.snapshot.likedSongs.length}</span>
							{/if}
						{/if}
					</a>
				{/each}
			</nav>
		</div>

		<!-- Playlists (scrollable independently, hidden when folded) -->
		{#if !collapsed}
			<div class="mt-3 flex min-h-0 flex-1 flex-col">
				<div class="flex items-center justify-between px-5 pb-1">
					<span class="text-[11.5px] font-semibold text-tertiary">Playlists</span>
					<span class="text-[11px] tabular-nums text-tertiary">{playlists.length}</span>
				</div>
				<div
					bind:this={playlistListEl}
					onscroll={updatePill}
					class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto overscroll-none px-2.5 pb-2 [scrollbar-width:none]"
				>
					{#each playlists as pl (pl.id)}
						{@const to = `/playlist/${encodeURIComponent(pl.id)}`}
						{@const active = currentKey === to}
						<a
							href={to}
							data-nav-key={to}
							aria-current={active ? 'page' : undefined}
							class="relative z-10 flex h-[34px] flex-none items-center gap-2.5 rounded-[8px] px-2 transition-colors duration-[120ms] {active
								? 'font-medium text-primary'
								: 'text-secondary hover:bg-quinary hover:text-primary'}"
						>
							{#if 'thumbnail' in pl && pl.thumbnail}
								<span class="size-5 flex-none overflow-hidden rounded-[4px]">
									<Artwork src={pl.thumbnail} width={20} radius="4px" />
								</span>
							{:else}
								<ListMusic size={15} class="flex-none text-key" />
							{/if}
							<span class="min-w-0 flex-1 truncate text-[13px]">{pl.title}</span>
						</a>
					{/each}
				</div>
			</div>
		{:else}
			<div class="flex-1"></div>
		{/if}
	</div>

	<!-- Pinned Settings + Collapse footer -->
	<div class="flex-none border-t border-[var(--labelDivider)] px-2.5 py-2">
		{#if collapsed}
			<div class="flex flex-col items-center gap-0.5">
				<button
					type="button"
					class="grid h-[34px] w-full place-items-center rounded-[8px] text-secondary transition-colors duration-[120ms] hover:bg-quinary hover:text-primary"
					aria-label="Expand sidebar"
					title="Expand sidebar (Ctrl+B)"
					onclick={toggleCollapse}
				>
					<PanelLeftOpen size={17} />
				</button>
				<a
					href="/settings"
					data-nav-key="/settings"
					title="Settings"
					aria-current={currentKey === '/settings' ? 'page' : undefined}
					class="relative z-10 grid h-[34px] w-full place-items-center rounded-[8px] transition-colors duration-[120ms] {currentKey === '/settings'
						? 'text-primary'
						: 'text-secondary hover:bg-quinary hover:text-primary'}"
				>
					<Settings size={17} class="text-key" />
				</a>
			</div>
		{:else}
			<div class="flex items-center gap-1">
				<a
					href="/settings"
					data-nav-key="/settings"
					aria-current={currentKey === '/settings' ? 'page' : undefined}
					class="relative z-10 flex h-[34px] flex-1 items-center gap-2.5 rounded-[8px] px-2.5 transition-colors duration-[120ms] {currentKey === '/settings'
						? 'font-medium text-primary'
						: 'text-secondary hover:bg-quinary hover:text-primary'}"
				>
					<Settings size={17} class="flex-none text-key" />
					<span class="truncate text-[13.5px]">Settings</span>
				</a>
				<button
					type="button"
					class="grid size-[34px] flex-none place-items-center rounded-[8px] text-secondary transition-colors duration-[120ms] hover:bg-quinary hover:text-primary"
					aria-label="Collapse sidebar"
					title="Collapse sidebar (Ctrl+B)"
					onclick={toggleCollapse}
				>
					<PanelLeftClose size={17} />
				</button>
			</div>
		{/if}
	</div>

	<!-- Drag handle for resizing / collapsing into icon rail -->
	<div
		role="separator"
		aria-orientation="vertical"
		aria-label="Resize sidebar"
		class="absolute inset-y-0 -right-0.5 z-20 w-1.5 cursor-col-resize transition-colors hover:bg-key/40 {dragging
			? 'bg-key/60'
			: ''}"
		onpointerdown={beginDrag}
		onpointermove={moveDrag}
		onpointerup={endDrag}
		onpointercancel={endDrag}
		ondblclick={resetSidebar}
	></div>
</aside>

<style>
	.ot-sidebar {
		background: color-mix(in srgb, var(--pageBG) 62%, transparent);
		-webkit-backdrop-filter: blur(28px) saturate(1.4);
		backdrop-filter: blur(28px) saturate(1.4);
	}
	:global(:root[data-window-material="mica"]) .ot-sidebar,
	:global(:root[data-window-material="acrylic"]) .ot-sidebar {
		background: color-mix(in srgb, var(--pageBG) 34%, transparent);
	}
	.ot-chrome-pill {
		transition:
			transform var(--ot-t-panel) var(--ot-ease-mac),
			width var(--ot-t-panel) var(--ot-ease-mac),
			height var(--ot-t-panel) var(--ot-ease-mac),
			opacity 160ms var(--ot-ease-mac);
	}
	@media (prefers-reduced-motion: reduce) {
		.ot-chrome-pill {
			transition: none;
		}
	}
</style>
