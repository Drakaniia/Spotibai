<script lang="ts">
	import { page } from '$app/state';
	import Icon, { type IconName } from '../Icon.svelte';

	// v1 tabs per SPEC §4; Podcasts hidden until phase 2.
	const tabs: { href: string; label: string; icon: IconName; iconOff: IconName }[] = [
		{ href: '/', label: 'Home', icon: 'home', iconOff: 'homeOutline' },
		{ href: '/explore', label: 'Explore', icon: 'explore', iconOff: 'exploreOutline' },
		{ href: '/library', label: 'Library', icon: 'library', iconOff: 'libraryOutline' }
	];
</script>

<nav class="bg-surface-container-low pb-[var(--safe-bottom,env(safe-area-inset-bottom,0px))]" aria-label="Main">
	<div class="flex h-20">
		{#each tabs as tab (tab.href)}
			{@const on = page.url.pathname === tab.href}
			<a href={tab.href} class="flex flex-1 flex-col items-center justify-center gap-1" aria-current={on ? 'page' : undefined}>
				<span
					class="grid h-8 w-16 place-items-center rounded-full transition-colors duration-200 {on
						? 'bg-primary/25 text-on-surface'
						: 'text-on-surface-variant'}"
				>
					<Icon name={on ? tab.icon : tab.iconOff} />
				</span>
				<span class="text-label-md {on ? 'text-on-surface' : 'text-on-surface-variant'}">{tab.label}</span>
			</a>
		{/each}
	</div>
</nav>
