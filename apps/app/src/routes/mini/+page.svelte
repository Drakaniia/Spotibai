<script lang="ts">
	import Heart from '@lucide/svelte/icons/heart';
	import Maximize2 from '@lucide/svelte/icons/maximize-2';
	import Pause from '@lucide/svelte/icons/pause';
	import Play from '@lucide/svelte/icons/play';
	import Rows3 from '@lucide/svelte/icons/rows-3';
	import SkipBack from '@lucide/svelte/icons/skip-back';
	import SkipForward from '@lucide/svelte/icons/skip-forward';
	import Square from '@lucide/svelte/icons/square';
	import X from '@lucide/svelte/icons/x';
	import { onMount } from 'svelte';
	import Artwork from '$lib/components/Artwork.svelte';
	import { api } from '$lib/ipc';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	type MiniMode = 'compact' | 'artwork';
	const MODE_KEY = 'spotibai.miniMode';

	let mode = $state<MiniMode>('compact');
	const track = $derived(player.track);
	const liked = $derived(track ? library.isLiked(track.videoId) : false);
	const progress = $derived(
		player.durationSec > 0 ? Math.min(100, Math.max(0, (player.positionSec / player.durationSec) * 100)) : 0
	);

	onMount(() => {
		try {
			const saved = localStorage.getItem(MODE_KEY);
			if (saved === 'compact' || saved === 'artwork') {
				mode = saved;
				void api.windowSetMiniMode(mode).catch(() => {});
			}
		} catch {
			// Ignore storage errors.
		}
	});

	function toggleMode() {
		mode = mode === 'compact' ? 'artwork' : 'compact';
		try {
			localStorage.setItem(MODE_KEY, mode);
		} catch {
			// Ignore storage errors.
		}
		void api.windowSetMiniMode(mode).catch(() => {});
	}

	async function closeMini() {
		try {
			const { getCurrentWindow } = await import('@tauri-apps/api/window');
			await getCurrentWindow().close();
		} catch {
			// Browser preview without Tauri runtime.
		}
	}

	function expandMain() {
		void api.windowFocusMain().catch(() => {});
	}

	const ctrl =
		'grid size-7 place-items-center rounded-full text-secondary transition-colors hover:bg-white/10 hover:text-primary active:scale-95 disabled:opacity-35';
</script>

<svelte:head>
	<title>Spotibai Mini</title>
</svelte:head>

{#if mode === 'artwork'}
	<div
		data-tauri-drag-region
		class="group relative h-dvh w-dvw overflow-hidden bg-page text-primary select-none"
	>
		{#if track?.thumbnail}
			<img
				src={track.thumbnail}
				alt=""
				class="pointer-events-none size-full object-cover"
				draggable="false"
			/>
		{:else}
			<div class="grid size-full place-items-center bg-quinary text-tertiary text-[13px]">Nothing playing</div>
		{/if}

		<!-- Hover / focus scrim & controls -->
		<div
			data-tauri-drag-region
			class="absolute inset-0 flex flex-col justify-between bg-gradient-to-t from-black/85 via-black/30 to-black/60 p-3 opacity-0 transition-opacity duration-150 group-hover:opacity-100 focus-within:opacity-100"
		>
			<div data-tauri-drag-region class="flex items-center justify-end gap-1">
				<button type="button" class={ctrl} aria-label="Compact mode" title="Compact mode" onclick={toggleMode}>
					<Rows3 size={14} />
				</button>
				<button type="button" class={ctrl} aria-label="Open main window" title="Open main window" onclick={expandMain}>
					<Maximize2 size={13} />
				</button>
				<button type="button" class={ctrl} aria-label="Close mini player" title="Close" onclick={() => void closeMini()}>
					<X size={14} />
				</button>
			</div>

			<div class="flex flex-col gap-2">
				<div class="min-w-0 text-center">
					<p class="truncate text-[14px] font-semibold text-white">{track?.title ?? 'Nothing playing'}</p>
					{#if track}
						<p class="truncate text-[12px] text-white/70">{player.artistText}</p>
					{/if}
				</div>
				<div class="flex items-center justify-center gap-2">
					<button type="button" class={ctrl} aria-label="Previous" disabled={!track} onclick={() => player.skip(-1)}>
						<SkipBack size={16} fill="currentColor" />
					</button>
					<button
						type="button"
						class="grid size-9 place-items-center rounded-full bg-white text-black transition-transform active:scale-95 disabled:opacity-40"
						aria-label={player.playing ? 'Pause' : 'Play'}
						disabled={!track}
						onclick={() => player.toggle()}
					>
						{#if player.playing}<Pause size={17} fill="currentColor" />{:else}<Play size={17} fill="currentColor" class="translate-x-px" />{/if}
					</button>
					<button type="button" class={ctrl} aria-label="Next" disabled={!track} onclick={() => player.skip(1)}>
						<SkipForward size={16} fill="currentColor" />
					</button>
				</div>
				<div class="h-1 w-full overflow-hidden rounded-full bg-white/25">
					<div class="h-full rounded-full bg-white transition-[width] duration-200" style:width="{progress}%"></div>
				</div>
			</div>
		</div>
	</div>
{:else}
	<div
		data-tauri-drag-region
		class="mini-compact relative flex h-dvh w-dvw items-center gap-2.5 overflow-hidden border border-[var(--labelDivider)] px-2.5 select-none"
	>
		<div class="size-14 flex-none overflow-hidden rounded-[8px] bg-quinary">
			{#if track}
				<Artwork src={track.thumbnail} width={56} radius="8px" />
			{/if}
		</div>

		<div data-tauri-drag-region class="flex min-w-0 flex-1 flex-col gap-1">
			<div data-tauri-drag-region class="flex items-start justify-between gap-1">
				<div class="min-w-0 flex-1">
					<p class="truncate text-[13px] font-semibold text-primary">{track?.title ?? 'Nothing playing'}</p>
					<p class="truncate text-[11.5px] text-secondary">{track ? player.artistText : 'Spotibai Mini'}</p>
				</div>
				<div class="flex flex-none items-center gap-0.5">
					<button type="button" class={ctrl} aria-label="Artwork mode" title="Artwork mode" onclick={toggleMode}>
						<Square size={12} />
					</button>
					<button type="button" class={ctrl} aria-label="Open main window" title="Open main window" onclick={expandMain}>
						<Maximize2 size={12} />
					</button>
					<button type="button" class={ctrl} aria-label="Close mini player" title="Close" onclick={() => void closeMini()}>
						<X size={13} />
					</button>
				</div>
			</div>

			<div class="flex items-center justify-between gap-1">
				<div class="flex items-center gap-0.5">
					<button type="button" class={ctrl} aria-label="Previous" disabled={!track} onclick={() => player.skip(-1)}>
						<SkipBack size={14} fill="currentColor" />
					</button>
					<button
						type="button"
						class="grid size-7 place-items-center rounded-full bg-primary text-[var(--pageBG)] transition-transform active:scale-95 disabled:opacity-40"
						aria-label={player.playing ? 'Pause' : 'Play'}
						disabled={!track}
						onclick={() => player.toggle()}
					>
						{#if player.playing}<Pause size={14} fill="currentColor" />{:else}<Play size={14} fill="currentColor" class="translate-x-px" />{/if}
					</button>
					<button type="button" class={ctrl} aria-label="Next" disabled={!track} onclick={() => player.skip(1)}>
						<SkipForward size={14} fill="currentColor" />
					</button>
				</div>
				{#if track}
					<button
						type="button"
						class="grid size-7 place-items-center rounded-full transition-colors hover:bg-white/10 {liked ? 'text-key' : 'text-secondary'}"
						aria-label={liked ? 'Unlike' : 'Like'}
						onclick={() => void library.toggleLike(track)}
					>
						<Heart size={13} fill={liked ? 'currentColor' : 'none'} />
					</button>
				{/if}
			</div>
		</div>

		<!-- Thin bottom seek progress bar -->
		<div class="pointer-events-none absolute inset-x-0 bottom-0 h-[3px] bg-white/12">
			<div class="h-full bg-key transition-[width] duration-200" style:width="{progress}%"></div>
		</div>
	</div>
{/if}

<style>
	.mini-compact {
		background: color-mix(in srgb, var(--pageBG) 72%, transparent);
		-webkit-backdrop-filter: blur(24px) saturate(1.5);
		backdrop-filter: blur(24px) saturate(1.5);
	}
</style>
