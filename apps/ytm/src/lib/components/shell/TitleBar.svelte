<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Copy from '@lucide/svelte/icons/copy';
	import Mic from '@lucide/svelte/icons/mic';
	import Minus from '@lucide/svelte/icons/minus';
	import Square from '@lucide/svelte/icons/square';
	import X from '@lucide/svelte/icons/x';
	import { player } from '$lib/state/player.svelte';
	import ProfileMenu from './ProfileMenu.svelte';

	let { minimal = false, scrolled = false }: { minimal?: boolean; scrolled?: boolean } = $props();
	let isTauri = $state(false);
	let maximized = $state(false);

	$effect(() => {
		if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
		isTauri = true;
		let active = true;
		let unlisten: (() => void) | undefined;
		void (async () => {
			try {
				const { getCurrentWindow } = await import('@tauri-apps/api/window');
				const win = getCurrentWindow();
				maximized = await win.isMaximized();
				unlisten = await win.onResized(async () => {
					if (active) maximized = await win.isMaximized();
				});
			} catch {
				// Browser preview without Tauri runtime.
			}
		})();
		return () => {
			active = false;
			unlisten?.();
		};
	});

	async function winAction(action: 'minimize' | 'toggleMaximize' | 'close') {
		try {
			const { getCurrentWindow } = await import('@tauri-apps/api/window');
			const win = getCurrentWindow();
			if (action === 'minimize') await win.minimize();
			else if (action === 'toggleMaximize') {
				await win.toggleMaximize();
				maximized = await win.isMaximized();
			} else await win.close();
		} catch {
			// Browser preview without Tauri runtime.
		}
	}

	const navBtn =
		'grid size-8 place-items-center rounded-full text-secondary transition-colors duration-[120ms] hover:bg-quinary hover:text-primary active:scale-95';
	const capBtn =
		'grid h-8 w-10 place-items-center rounded-[6px] text-secondary transition-colors duration-[120ms] hover:bg-quinary hover:text-primary';
</script>

<header
	data-tauri-drag-region
	class="ot-topbar hidden h-11 flex-none select-none items-center justify-between px-3 transition-[border-color,background-color] duration-200 md:flex {!minimal && player.expanded
		? 'fixed inset-x-0 top-0 z-[10002] border-b border-transparent bg-transparent'
		: scrolled
			? 'border-b border-[var(--labelDivider)]'
			: 'border-b border-transparent'}"
	data-scrolled={scrolled && !player.expanded ? 'true' : undefined}
>
	<div data-tauri-drag-region class="flex min-w-0 items-center gap-1">
		{#if minimal}
			<span data-tauri-drag-region class="px-1 text-[13px] font-bold tracking-tight">Spotibai</span>
		{:else if player.expanded}
			<button
				type="button"
				class="flex h-8 items-center gap-1.5 rounded-[8px] px-2.5 text-[13px] font-medium text-secondary transition-colors hover:bg-quinary hover:text-primary"
				onclick={() => (player.expanded = false)}
				title="Collapse Now Playing (Esc)"
			>
				<ChevronDown size={16} />
				<span>Collapse</span>
			</button>
		{:else}
			<button type="button" class={navBtn} aria-label="Back" title="Back (Alt+Left)" onclick={() => history.back()}>
				<ChevronLeft size={17} />
			</button>
			<button type="button" class={navBtn} aria-label="Forward" title="Forward (Alt+Right)" onclick={() => history.forward()}>
				<ChevronRight size={17} />
			</button>
		{/if}
	</div>

	<div data-tauri-drag-region class="flex items-center gap-1.5">
		{#if !minimal && !player.expanded}
			<a
				href="/recognize?listen=1"
				aria-label="Recognize song"
				title="Recognize song"
				class={navBtn}
			>
				<Mic size={16} />
			</a>
			<ProfileMenu size={28} align="right" />
		{/if}

		{#if isTauri}
			<div class="ml-1 flex items-center gap-0.5">
				<button type="button" class={capBtn} aria-label="Minimize" onclick={() => winAction('minimize')}>
					<Minus size={14} />
				</button>
				<button type="button" class={capBtn} aria-label={maximized ? 'Restore' : 'Maximize'} onclick={() => winAction('toggleMaximize')}>
					{#if maximized}<Copy size={12} />{:else}<Square size={12} />{/if}
				</button>
				<button
					type="button"
					class="grid h-8 w-10 place-items-center rounded-[6px] text-secondary transition-colors duration-[120ms] hover:bg-[#e81123] hover:text-white"
					aria-label="Close"
					onclick={() => winAction('close')}
				>
					<X size={15} />
				</button>
			</div>
		{/if}
	</div>
</header>

<style>
	.ot-topbar {
		background: transparent;
	}
	.ot-topbar[data-scrolled="true"] {
		background: color-mix(in srgb, var(--pageBG) 72%, transparent);
		-webkit-backdrop-filter: blur(24px) saturate(1.4);
		backdrop-filter: blur(24px) saturate(1.4);
	}
</style>
