<!-- Ported from OpenTune (GPL-3.0): web/app/src/components/music/States.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	let {
		title = '',
		detail = '',
		loading = false,
		onretry
	}: { title?: string; detail?: string; loading?: boolean; onretry?: () => void } = $props();
</script>

<!-- A page-sized message, centred. -->
<div class="mx-auto my-20 flex max-w-[420px] flex-col items-center gap-2 px-(--body-gutter) text-center" role={loading ? 'status' : undefined}>
	{#if loading}
		<span class="size-7 animate-spin rounded-full border-[2.5px] border-quaternary border-t-key" aria-label="Loading"></span>
	{:else}
		<p class="type-title-2-emphasized">{title}</p>
		{#if detail}<p class="type-body-tall text-secondary">{detail}</p>{/if}
		{#if onretry}
			<button class="mt-3 inline-flex h-8 items-center rounded-pill bg-key-bg px-4 type-body-emphasized text-white" onclick={onretry}>Try Again</button>
		{/if}
	{/if}
</div>
