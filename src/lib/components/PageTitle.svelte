<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/PageHeader.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';

	let { title, back }: { title: string; back?: { href: string; label: string } } = $props();
</script>

<!-- A page's large title, with a key-coloured back link above it on pages a level down. -->
<div class="mx-(--body-gutter) pt-8">
	{#if back}
		<a
			href={back.href}
			class="-ms-1.5 mb-1 inline-flex items-center gap-0.5 rounded-md py-1 pe-2 type-title-3 text-key transition-opacity duration-100 hover:opacity-75"
		>
			<ChevronLeft size={20} strokeWidth={2.25} />
			{back.label}
		</a>
	{/if}
	<h1 class="type-header-emphasized text-balance">{title}</h1>
</div>
