<script module lang="ts">
	import { MediaQuery } from 'svelte/reactivity';

	const desktop = new MediaQuery('(min-width: 768px)');
	const pending = new WeakMap<Element, () => void>();
	let observer: IntersectionObserver | undefined;

	function observe(node: HTMLElement, show: () => void) {
		observer ??= new IntersectionObserver(
			(entries) => {
				for (const entry of entries) {
					if (entry.isIntersecting) pending.get(entry.target)?.();
				}
			},
			{
				root: document.getElementById('scrollable-page'),
				rootMargin: '360px 0px',
				scrollMargin: '0px 240px'
			}
		);
		pending.set(node, show);
		observer.observe(node);
		return {
			destroy() {
				observer?.unobserve(node);
				pending.delete(node);
			}
		};
	}
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';

	let { height, eager = false, children }: {
		height: number | 'square' | 'wide';
		eager?: boolean;
		children: Snippet;
	} = $props();
	// Keep the space in the scroll range. Once mounted, keep content and focus intact.
	let shown = $state(false);
</script>

{#if eager || shown || desktop.current || typeof IntersectionObserver === 'undefined'}
	{@render children()}
{:else if typeof height === 'number'}
	<div aria-hidden="true" class="animate-shimmer rounded-artwork-sm bg-skeleton" style:height="{height}px" use:observe={() => (shown = true)}></div>
{:else}
	<!-- Fluid grid cards reserve the cover and two lines of caption with a matching shimmer. -->
	<div aria-hidden="true" class="mb-[39px]" use:observe={() => (shown = true)}>
		<div class="w-full animate-shimmer rounded-artwork-md bg-skeleton {height === 'wide' ? 'aspect-video' : 'aspect-square'}"></div>
		<div class="mt-2 h-3.5 w-[62%] animate-shimmer rounded-sm bg-skeleton"></div>
		<div class="mt-1.5 h-3 w-[40%] animate-shimmer rounded-sm bg-skeleton"></div>
	</div>
{/if}
