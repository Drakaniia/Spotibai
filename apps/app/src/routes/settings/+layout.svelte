<script lang="ts">
	import { page } from '$app/state';
	import Download from '@lucide/svelte/icons/download';
	import Info from '@lucide/svelte/icons/info';
	import Mic2 from '@lucide/svelte/icons/mic-2';
	import Palette from '@lucide/svelte/icons/palette';
	import Play from '@lucide/svelte/icons/play';
	import Search from '@lucide/svelte/icons/search';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import X from '@lucide/svelte/icons/x';

	let { children } = $props();
	let query = $state('');

	const GROUPS = [
		{
			href: '/settings',
			label: 'General',
			color: '#3478F6',
			icon: SlidersHorizontal,
			keywords: 'account youtube spotify sign in region charts updates listen together stats recognize onboarding'
		},
		{
			href: '/settings/appearance',
			label: 'Appearance',
			color: '#8E5BD8',
			icon: Palette,
			keywords: 'theme pure black mica acrylic window material liquid glass accent color artwork page tone animations spectrum ring scrollbars track numbers compact cover art on top'
		},
		{
			href: '/settings/playback',
			label: 'Playback',
			color: '#2FA84F',
			icon: Play,
			keywords: 'autoplay crossfade shuffle queue speed podcast bass boost cache storage hidden tracks artists double click'
		},
		{
			href: '/settings/downloads',
			label: 'Downloads',
			color: '#F08A24',
			icon: Download,
			keywords: 'offline downloads storage quality bytes folder'
		},
		{
			href: '/settings/lyrics',
			label: 'Lyrics',
			color: '#D6337A',
			icon: Mic2,
			keywords: 'lyrics word highlight large text hide bar sources lrclib unison betterlyrics bini lrc'
		},
		{
			href: '/settings/about',
			label: 'About',
			color: '#636366',
			icon: Info,
			keywords: 'version license gpl github spotibai notices'
		}
	] as const;

	const path = $derived(page.url.pathname);
	const filtered = $derived.by(() => {
		const q = query.trim().toLowerCase();
		if (!q) return GROUPS;
		return GROUPS.filter((g) => g.label.toLowerCase().includes(q) || g.keywords.includes(q));
	});
</script>

<!-- Desktop macOS-style two-pane Settings layout; mobile keeps single-column subpage navigation. -->
<div class="md:mx-auto md:flex md:max-w-[1040px] md:items-start md:gap-8 md:px-(--body-gutter) md:pt-4 md:pb-8">
	<aside
		class="hidden w-[240px] flex-none flex-col gap-3 md:sticky md:top-4 md:flex"
		aria-label="Settings categories"
	>
		<div class="relative">
			<Search size={14} class="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-tertiary" aria-hidden="true" />
			<input
				type="search"
				bind:value={query}
				placeholder="Search settings"
				aria-label="Search settings"
				class="h-8 w-full rounded-[8px] border border-transparent bg-[var(--systemQuaternary)] pr-7 pl-8 text-[13px] text-primary placeholder:text-tertiary focus:border-key/70 focus:outline-none [&::-webkit-search-cancel-button]:hidden"
			/>
			{#if query}
				<button
					type="button"
					aria-label="Clear search"
					class="absolute top-1/2 right-1.5 grid size-5 -translate-y-1/2 place-items-center rounded-[5px] text-tertiary hover:bg-quinary hover:text-primary"
					onclick={() => (query = '')}
				>
					<X size={12} />
				</button>
			{/if}
		</div>

		<nav class="flex flex-col gap-0.5" aria-label="Settings navigation">
			{#each filtered as group (group.href)}
				{@const active = path === group.href}
				{@const GroupIcon = group.icon}
				<a
					href={group.href}
					aria-current={active ? 'page' : undefined}
					class="flex h-9 items-center gap-2.5 rounded-[8px] px-2 transition-colors duration-[120ms] {active
						? 'bg-[var(--navSidebarSelectedState)] font-medium text-primary'
						: 'text-secondary hover:bg-quinary hover:text-primary'}"
				>
					<span
						class="grid size-6 flex-none place-items-center rounded-[6px] text-white"
						style:background={group.color}
					>
						<GroupIcon size={14} />
					</span>
					<span class="truncate text-[13.5px]">{group.label}</span>
				</a>
			{:else}
				<p class="px-2 py-3 text-[12.5px] text-tertiary">No matching settings.</p>
			{/each}
		</nav>
	</aside>

	<div class="min-w-0 flex-1">
		{@render children()}
	</div>
</div>
