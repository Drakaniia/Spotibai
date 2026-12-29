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
	<div aria-hidden="true" style:height="{height}px" use:observe={() => (shown = true)}></div>
{:else}
	<!-- Fluid grid cards reserve the cover and two lines of caption. -->
	<div aria-hidden="true" class="mb-[39px] {height === 'wide' ? 'aspect-video' : 'aspect-square'}" use:observe={() => (shown = true)}></div>
{/if}
