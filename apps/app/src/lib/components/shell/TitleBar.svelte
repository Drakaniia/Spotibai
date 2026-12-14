<script lang="ts">
	import ChevronDown from '@lucide/svelte/icons/chevron-down';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import ChevronRight from '@lucide/svelte/icons/chevron-right';
	import Copy from '@lucide/svelte/icons/copy';
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import Minus from '@lucide/svelte/icons/minus';
	import Square from '@lucide/svelte/icons/square';
	import X from '@lucide/svelte/icons/x';
	import { page } from '$app/state';
	import { player } from '$lib/state/player.svelte';
	import ProfileMenu from './ProfileMenu.svelte';

	let { minimal = false }: { minimal?: boolean } = $props();
	// Explore and Library hide the account avatar (issue #26).
	const showProfile = $derived(!/^\/(explore|library)(\/|$)/.test(page.url.pathname));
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
		'grid size-7 place-items-center rounded-md text-secondary transition-colors hover:bg-quinary hover:text-primary active:scale-95';
	const capBtn =
		'grid h-8 w-10 place-items-center rounded-md text-secondary transition-colors hover:bg-quinary hover:text-primary';
</script>

<header
	data-tauri-drag-region
	class="hidden h-10 flex-none select-none items-center justify-between px-3 md:flex {!minimal && player.expanded
		? 'fixed inset-x-0 top-0 z-[10002] bg-transparent'
		: 'border-b border-[var(--labelDivider)] bg-[var(--pageBG)]'}"
>
	<div data-tauri-drag-region class="flex min-w-0 items-center gap-2">
		{#if minimal}
			<span data-tauri-drag-region class="text-[13px] font-bold tracking-tight">Spotibai</span>
		{:else if player.expanded}
			<button
				class="flex h-8 items-center gap-1.5 rounded-lg px-2.5 text-[13px] font-medium text-secondary transition-colors hover:bg-quinary hover:text-primary"
				onclick={() => (player.expanded = false)}
				title="Collapse Now Playing (Esc)"
			>
				<ChevronDown size={16} />
				<span>Collapse</span>
			</button>
		{:else}
			{#if showProfile}
				<ProfileMenu size={28} />
			{/if}

			<a href="/" class="flex items-center gap-2 pr-2 text-primary no-underline">
				<Disc3 size={18} class="text-key transition-colors duration-300" />
				<span class="text-[13px] font-bold tracking-tight">Spotibai</span>
			</a>

			<div class="flex items-center gap-0.5">
				<button class={navBtn} aria-label="Back" title="Back (Alt+Left)" onclick={() => history.back()}>
					<ChevronLeft size={16} />
				</button>
				<button class={navBtn} aria-label="Forward" title="Forward (Alt+Right)" onclick={() => history.forward()}>
					<ChevronRight size={16} />
				</button>
			</div>
		{/if}
	</div>

	{#if isTauri}
		<div class="flex items-center gap-0.5">
			<button class={capBtn} aria-label="Minimize" onclick={() => winAction('minimize')}>
				<Minus size={14} />
			</button>
			<button class={capBtn} aria-label={maximized ? 'Restore' : 'Maximize'} onclick={() => winAction('toggleMaximize')}>
				{#if maximized}<Copy size={12} />{:else}<Square size={12} />{/if}
			</button>
			<button
				class="grid h-8 w-10 place-items-center rounded-md text-secondary transition-colors hover:bg-[#e81123] hover:text-white"
				aria-label="Close"
				onclick={() => winAction('close')}
			>
				<X size={15} />
			</button>
		</div>
	{/if}
</header>
