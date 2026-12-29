<script lang="ts">
	import X from '@lucide/svelte/icons/x';
	import { motionAllowed } from '$lib/visual/playerMorph';
	import { player } from '$lib/state/player.svelte';
	import UpNext from '../player/UpNext.svelte';

	let { open, onClose }: { open: boolean; onClose: () => void } = $props();

	let panelEl: HTMLElement | undefined = $state();
	let shown = $state(false);
	$effect(() => {
		if (open) {
			shown = true;
		} else if (shown && (player.expanded || !motionAllowed())) {
			shown = false;
		}
	});
	const leaving = $derived(!open && shown);

	// Close only on clicks on the page body, not inside the drawer, player bar, menus or dialogs (#1266).
	function onWindowClick(e: MouseEvent) {
		if (!open || player.expanded) return;
		const target = e.target;
		if (!(target instanceof Element)) return;
		if (panelEl?.contains(target)) return;
		if (target.closest('footer[aria-label="Player bar"], [role="menu"], [role="dialog"], button[aria-label="Queue"]')) {
			return;
		}
		onClose();
	}
</script>

<svelte:window onclick={onWindowClick} />

{#if shown && !player.expanded}
	<aside
		bind:this={panelEl}
		class="glass-popover shadow-glass absolute inset-y-0 right-0 z-(--z-web-chrome) hidden w-[340px] flex-col border-l border-[var(--labelDivider)] px-4 pt-3 md:flex {leaving
			? 'pointer-events-none animate-slide-out'
			: 'animate-slide-in'}"
		aria-label="Queue panel"
		aria-hidden={leaving || undefined}
		onanimationend={(e) => {
			if (leaving && e.target === e.currentTarget) shown = false;
		}}
	>
		<div class="mb-1 flex items-center justify-between gap-2">
			<div class="flex min-w-0 flex-col">
				<span class="text-[11px] font-semibold tracking-wider text-tertiary uppercase">Queue</span>
				{#if player.sourceTitle || player.track}
					{@const label = player.sourceTitle || (player.live ? 'Live radio' : 'Queue')}
					{#if player.sourceHref}
						<a href={player.sourceHref} class="ot-link truncate text-[12px] font-medium text-secondary hover:text-primary" onclick={onClose}>
							Playing from {label}
						</a>
					{:else}
						<span class="truncate text-[12px] text-secondary">Playing from {label}</span>
					{/if}
				{/if}
			</div>
			<button
				class="grid size-7 place-items-center rounded-md text-secondary transition-colors hover:bg-quinary hover:text-primary"
				aria-label="Close queue"
				onclick={onClose}
			>
				<X size={16} />
			</button>
		</div>
		<div class="flex min-h-0 flex-1 flex-col">
			<UpNext showSource={false} />
		</div>
	</aside>
{/if}
