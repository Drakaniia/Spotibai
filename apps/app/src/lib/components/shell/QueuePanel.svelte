<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import { motionAllowed } from '$lib/visual/playerMorph';
	import { player } from '$lib/state/player.svelte';
	import UpNext from '../player/UpNext.svelte';

	let { open, onClose }: { open: boolean; onClose: () => void } = $props();

	let shown = $state(false);
	$effect(() => {
		if (open) {
			shown = true;
		} else if (shown && (player.expanded || !motionAllowed())) {
			shown = false;
		}
	});
	const leaving = $derived(!open && shown);
</script>

{#if shown && !player.expanded}
	<aside
		class="glass-material shadow-glass absolute inset-y-0 right-0 z-(--z-web-chrome) hidden w-[340px] flex-col border-l border-[var(--labelDivider)] px-4 pt-3 md:flex {leaving
			? 'pointer-events-none animate-slide-out'
			: 'animate-slide-in'}"
		aria-label="Queue panel"
		aria-hidden={leaving || undefined}
		onanimationend={(e) => {
			if (leaving && e.target === e.currentTarget) shown = false;
		}}
	>
		<div class="mb-1 flex items-center justify-between">
			<span class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">Queue</span>
			<button
				class="grid size-7 place-items-center rounded-md text-secondary transition-colors hover:bg-quinary hover:text-primary"
				aria-label="Close queue"
				onclick={onClose}
			>
				<X size={16} />
			</button>
		</div>
		<div class="flex min-h-0 flex-1 flex-col">
			<UpNext />
		</div>
	</aside>
{/if}
