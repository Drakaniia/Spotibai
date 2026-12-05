<script lang="ts">
	import Icon from '../Icon.svelte';

	let { scrolled }: { scrolled: boolean } = $props();
</script>

<header
	class="sticky top-0 z-10 pt-[var(--safe-top,env(safe-area-inset-top,0px))] transition-colors duration-200 {scrolled
		? 'bg-surface-container-low/95'
		: 'bg-transparent'}"
>
	<div class="flex h-14 items-center justify-end gap-1 px-2">
		<a href="/search" aria-label="Search" class="grid size-12 place-items-center rounded-full active:bg-on-surface/10">
			<Icon name="search" />
		</a>
		<a href="/settings" aria-label="Settings" class="grid size-12 place-items-center rounded-full active:bg-on-surface/10">
			<Icon name="settings" />
		</a>
	</div>
</header>
