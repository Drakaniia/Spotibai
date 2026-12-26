<script lang="ts">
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
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import Star from '@lucide/svelte/icons/star';
	import Users from '@lucide/svelte/icons/users';
	import { page } from '$app/state';
	import { library } from '$lib/state/library.svelte';
	import Artwork from '../Artwork.svelte';

	const NAV = [
		{ icon: House, to: '/', label: 'Home' },
		{ icon: Search, to: '/search', label: 'Search' },
		{ icon: Compass, to: '/explore', label: 'Explore' },
		{ icon: Star, to: '/for-you', label: 'For You' },
		{ icon: Library, to: '/library', label: 'Library' },
		{ icon: Podcast, to: '/podcasts', label: 'Podcasts' },
		{ icon: Radio, to: '/radio', label: 'Radio' },
		{ icon: Disc3, to: '/dj', label: 'DJ Mix' },
		{ icon: Sparkles, to: '/blend', label: 'Taste Blend' },
		{ icon: Users, to: '/together', label: 'Listen Together' },
		{ icon: BarChart3, to: '/stats', label: 'Stats' },
		{ icon: AudioWaveform, to: '/recognize', label: 'Recognize' }
	] as const;

	const DEFAULT_W = 240;
	const MIN_W = 200;
	const MAX_W = 420;
	const COLLAPSE_THRESHOLD = 150;
	const RAIL_W = 72;

	let {
		collapsed = $bindable(false),
		width = $bindable(DEFAULT_W)
	}: { collapsed?: boolean; width?: number } = $props();

	let dragging = $state(false);
	let dragStartX = 0;
	let dragStartW = DEFAULT_W;

	const path = $derived(page.url.pathname);
	const playlists = $derived(
		library.snapshot.isRemote ? library.snapshot.savedPlaylists : library.snapshot.localPlaylists
	);

	function isActive(to: string): boolean {
		return path === to || (to !== '/' && path.startsWith(`${to}/`));
	}

	function persist() {
		try {
			localStorage.setItem('spotibai.sidebar', JSON.stringify({ collapsed, width }));
		} catch {
			// Ignore storage failures.
		}
	}

	$effect(() => {
		try {
			const raw = localStorage.getItem('spotibai.sidebar');
			if (!raw) return;
			const parsed = JSON.parse(raw) as { collapsed?: boolean; width?: number };
			if (typeof parsed.width === 'number' && parsed.width >= MIN_W && parsed.width <= MAX_W) {
				width = parsed.width;
			}
			if (typeof parsed.collapsed === 'boolean') collapsed = parsed.collapsed;
		} catch {
			// Ignore malformed storage.
		}
	});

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
		} else {
			collapsed = false;
			width = Math.min(MAX_W, Math.max(MIN_W, next));
		}
	}

	function endDrag() {
		if (!dragging) return;
		dragging = false;
		persist();
	}

	function resetSidebar() {
		collapsed = false;
		width = DEFAULT_W;
		persist();
	}

	export function toggleCollapse() {
		collapsed = !collapsed;
		persist();
	}
</script>

<aside
	class="relative hidden flex-none flex-col border-r border-[var(--labelDivider)] bg-[var(--pageBG)] select-none md:flex {dragging
		? ''
		: 'transition-[width] duration-200 ease-out'}"
	style:width="{collapsed ? RAIL_W : width}px"
	aria-label="Sidebar"
>
	<div class="flex items-center {collapsed ? 'justify-center px-2' : 'justify-between px-3'} pt-3 pb-2">
		{#if !collapsed}
			<span class="px-2 text-[11px] font-semibold tracking-wider text-tertiary uppercase">Browse</span>
		{/if}
		<button
			class="grid size-8 place-items-center rounded-lg text-secondary transition-colors hover:bg-quinary hover:text-primary"
			aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
			title="{collapsed ? 'Expand' : 'Collapse'} sidebar (Ctrl+B)"
			onclick={toggleCollapse}
		>
			{#if collapsed}<PanelLeftOpen size={17} />{:else}<PanelLeftClose size={17} />{/if}
		</button>
	</div>

	<nav class="flex flex-col gap-0.5 px-2.5" aria-label="Main navigation">
		{#each NAV as item (item.to)}
			{@const active = isActive(item.to)}
			{@const NavIcon = item.icon}
			<a
				href={item.to}
				title={collapsed ? item.label : undefined}
				aria-current={active ? 'page' : undefined}
				class="flex h-9 items-center rounded-lg transition-colors {collapsed
					? 'justify-center px-0'
					: 'gap-3 px-2.5'} {active
					? 'bg-quinary font-semibold text-primary'
					: 'text-secondary hover:bg-quinary/60 hover:text-primary'}"
			>
				<NavIcon size={18} class="flex-none {active ? 'text-key' : ''}" />
				{#if !collapsed}
					<span class="truncate text-[13px]">{item.label}</span>
				{/if}
			</a>
		{/each}
	</nav>

	<div class="mx-3 my-3 h-px bg-[var(--labelDivider)]"></div>

	<div class="flex min-h-0 flex-1 flex-col">
		{#if !collapsed}
			<div class="flex items-center justify-between px-5 pb-1.5">
				<span class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">Playlists</span>
				<span class="text-[11px] tabular-nums text-tertiary">{playlists.length}</span>
			</div>
		{/if}

		<div class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto overscroll-none px-2.5 pb-3 [scrollbar-width:none]">
			<a
				href="/library"
				title={collapsed ? `Liked Songs (${library.snapshot.likedSongs.length})` : undefined}
				class="flex h-10 flex-none items-center rounded-lg transition-colors {collapsed
					? 'justify-center px-0'
					: 'gap-2.5 px-2'} {path === '/library'
					? 'bg-quinary/70 text-primary'
					: 'text-secondary hover:bg-quinary/60 hover:text-primary'}"
			>
				<span class="grid size-7 flex-none place-items-center rounded-md bg-key-bg text-white">
					<Heart size={14} fill="currentColor" />
				</span>
				{#if !collapsed}
					<span class="min-w-0 flex-1 truncate text-[13px]">Liked Songs</span>
					<span class="text-[11px] tabular-nums text-tertiary">{library.snapshot.likedSongs.length}</span>
				{/if}
			</a>

			{#each playlists as pl (pl.id)}
				{@const to = `/playlist/${encodeURIComponent(pl.id)}`}
				{@const active = path === to}
				<a
					href={to}
					title={collapsed ? pl.title : undefined}
					aria-current={active ? 'page' : undefined}
					class="flex h-10 flex-none items-center rounded-lg transition-colors {collapsed
						? 'justify-center px-0'
						: 'gap-2.5 px-2'} {active
						? 'bg-quinary font-medium text-primary'
						: 'text-secondary hover:bg-quinary/60 hover:text-primary'}"
				>
					{#if 'thumbnail' in pl && pl.thumbnail}
						<!-- Sized wrapper: Artwork is w-full, so the box, not a class override, sets its size. -->
						<span class="size-7 flex-none overflow-hidden rounded-md">
							<Artwork src={pl.thumbnail} width={28} radius="6px" />
						</span>
					{:else}
						<span class="grid size-7 flex-none place-items-center rounded-md bg-quinary text-tertiary">
							<ListMusic size={14} />
						</span>
					{/if}
					{#if !collapsed}
						<span class="min-w-0 flex-1 truncate text-[13px]">{pl.title}</span>
					{/if}
				</a>
			{/each}
		</div>
	</div>

	<!-- Drag handle for resizing / collapsing into icon rail -->
	<div
		role="separator"
		aria-orientation="vertical"
		aria-label="Resize sidebar"
		class="absolute inset-y-0 -right-0.5 z-10 w-1.5 cursor-col-resize transition-colors hover:bg-key/40 {dragging
			? 'bg-key/60'
			: ''}"
		onpointerdown={beginDrag}
		onpointermove={moveDrag}
		onpointerup={endDrag}
		onpointercancel={endDrag}
		ondblclick={resetSidebar}
	></div>
</aside>
