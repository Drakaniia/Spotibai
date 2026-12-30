<script lang="ts">
	import Heart from '@lucide/svelte/icons/heart';
	import Maximize2 from '@lucide/svelte/icons/maximize-2';
	import X from '@lucide/svelte/icons/x';
	import { MediaQuery } from 'svelte/reactivity';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';
	import { motionAllowed } from '$lib/visual/playerMorph';
	import Artwork from '../Artwork.svelte';
	import LyricsPane from '../player/LyricsPane.svelte';
	import UpNext from '../player/UpNext.svelte';

	export type SidePanelTab = 'now' | 'lyrics' | 'queue';

	let {
		panel = $bindable<SidePanelTab | null>(null)
	}: {
		panel?: SidePanelTab | null;
	} = $props();

	const docked = new MediaQuery('(min-width: 1100px)');
	let panelEl = $state<HTMLElement | undefined>();
	let shown = $state(false);
	let lastTab = $state<SidePanelTab>('queue');

	$effect(() => {
		if (panel) {
			lastTab = panel;
			shown = true;
		} else if (shown && (player.expanded || docked.current || !motionAllowed())) {
			shown = false;
		}
	});

	const leaving = $derived(!panel && shown);
	const activeTab = $derived(panel ?? lastTab);
	const track = $derived(player.track);
	const liked = $derived(track ? library.isLiked(track.videoId) : false);

	const TABS: { id: SidePanelTab; label: string }[] = [
		{ id: 'now', label: 'Now' },
		{ id: 'lyrics', label: 'Lyrics' },
		{ id: 'queue', label: 'Up Next' }
	];

	function onWindowClick(e: MouseEvent) {
		if (!panel || docked.current || player.expanded) return;
		const target = e.target;
		if (!(target instanceof Element)) return;
		if (panelEl?.contains(target)) return;
		if (target.closest('footer[aria-label="Player bar"], [role="menu"], [role="dialog"], button[aria-label="Queue"], button[aria-label="Lyrics"]')) {
			return;
		}
		panel = null;
	}
</script>

<svelte:window onclick={onWindowClick} />

{#if shown && !player.expanded}
	<aside
		bind:this={panelEl}
		class="ot-side-panel hidden w-[320px] flex-none flex-col border-l border-[var(--labelDivider)] px-4 pt-3 pb-2 md:flex {docked.current
			? 'relative z-10'
			: `glass-popover shadow-glass absolute inset-y-0 right-0 z-(--z-web-chrome) ${leaving ? 'pointer-events-none animate-slide-out' : 'animate-slide-in'}`}"
		aria-label="Side panel"
		aria-hidden={leaving || undefined}
		onanimationend={(e) => {
			if (leaving && e.target === e.currentTarget) shown = false;
		}}
	>
		<div class="mb-3 flex items-center justify-between gap-2">
			<div class="flex flex-1 items-center gap-0.5 rounded-[8px] bg-[var(--segmentedControlBG)] p-0.5" role="tablist" aria-label="Panel view">
				{#each TABS as tab (tab.id)}
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === tab.id}
						class="h-7 flex-1 rounded-[6px] px-2 text-[12px] font-semibold transition-colors duration-[160ms] {activeTab === tab.id
							? 'bg-primary text-[var(--pageBG)]'
							: 'text-secondary hover:text-primary'}"
						onclick={() => (panel = tab.id)}
					>
						{tab.label}
					</button>
				{/each}
			</div>
			<button
				type="button"
				class="grid size-7 flex-none place-items-center rounded-[6px] text-secondary transition-colors hover:bg-quinary hover:text-primary"
				aria-label="Close panel"
				onclick={() => (panel = null)}
			>
				<X size={16} />
			</button>
		</div>

		<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
			{#if activeTab === 'now'}
				{#if track}
					<div class="flex flex-col gap-4 overflow-y-auto overscroll-none pr-1 [scrollbar-width:none]">
						<button
							type="button"
							class="group relative aspect-square w-full overflow-hidden rounded-[12px] bg-quinary"
							aria-label="Open full player"
							onclick={() => (player.expanded = true)}
						>
							<Artwork src={track.thumbnail} width={320} radius="12px" />
						</button>
						<div class="flex items-start gap-2">
							<div class="min-w-0 flex-1">
								<p class="truncate text-[17px] font-semibold text-primary">{track.title}</p>
								<p class="mt-0.5 truncate text-[13px] text-secondary">{player.artistText}</p>
								{#if track.album?.id}
									<a
										href="/album/{encodeURIComponent(track.album.id)}"
										class="ot-link mt-1 inline-block max-w-full truncate text-[12px] text-tertiary hover:text-primary"
									>
										{track.album.name}
									</a>
								{/if}
							</div>
							<button
								type="button"
								class="grid size-8 flex-none place-items-center rounded-full transition-colors hover:bg-quinary {liked
									? 'text-key'
									: 'text-secondary hover:text-primary'}"
								aria-label={liked ? 'Remove from Liked Songs' : 'Add to Liked Songs'}
								aria-pressed={liked}
								onclick={() => void library.toggleLike(track)}
							>
								<Heart size={16} fill={liked ? 'currentColor' : 'none'} />
							</button>
						</div>
						{#if player.audioBadge}
							<span class="self-start rounded-[4px] bg-quinary px-2 py-0.5 text-[11px] font-medium text-secondary">
								{player.audioBadge.lossless ? 'Lossless · ' : ''}{player.audioBadge.label}
							</span>
						{/if}
						<button
							type="button"
							class="inline-flex h-9 items-center justify-center gap-2 rounded-[8px] bg-quinary text-[13px] font-medium text-primary transition-colors hover:bg-[var(--systemQuaternary)]"
							onclick={() => (player.expanded = true)}
						>
							<Maximize2 size={14} />
							Open full player
						</button>
					</div>
				{:else}
					<div class="flex flex-1 flex-col items-center justify-center text-center text-[13px] text-secondary">
						<p class="font-semibold text-primary">Nothing playing</p>
						<p class="mt-1">Play a song to see details here.</p>
					</div>
				{/if}
			{:else if activeTab === 'lyrics'}
				{#if track}
					<div class="min-h-0 flex-1 overflow-y-auto overscroll-none [scrollbar-width:none]">
						<LyricsPane {track} visible={activeTab === 'lyrics' && !player.expanded} />
					</div>
				{:else}
					<div class="flex flex-1 flex-col items-center justify-center text-center text-[13px] text-secondary">
						<p class="font-semibold text-primary">No lyrics yet</p>
						<p class="mt-1">Play a song to load synced lyrics.</p>
					</div>
				{/if}
			{:else}
				<UpNext showSource={true} />
			{/if}
		</div>
	</aside>
{/if}

<style>
	.ot-side-panel {
		background: color-mix(in srgb, var(--pageBG) 62%, transparent);
		-webkit-backdrop-filter: blur(28px) saturate(1.4);
		backdrop-filter: blur(28px) saturate(1.4);
	}
	:global(:root[data-window-material="mica"]) .ot-side-panel,
	:global(:root[data-window-material="acrylic"]) .ot-side-panel {
		background: color-mix(in srgb, var(--pageBG) 38%, transparent);
	}
</style>
