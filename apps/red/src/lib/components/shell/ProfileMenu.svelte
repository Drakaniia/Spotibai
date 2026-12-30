<script lang="ts">
	import Download from '@lucide/svelte/icons/download';
	import Info from '@lucide/svelte/icons/info';
	import LogIn from '@lucide/svelte/icons/log-in';
	import LogOut from '@lucide/svelte/icons/log-out';
	import Palette from '@lucide/svelte/icons/palette';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Settings from '@lucide/svelte/icons/settings';
	import SlidersHorizontal from '@lucide/svelte/icons/sliders-horizontal';
	import User from '@lucide/svelte/icons/user';
	import { page } from '$app/state';
	import { updater } from '$lib/platform/updater.svelte';
	import { auth } from '$lib/state/auth.svelte';

	let { size = 32, align = 'left' }: { size?: number; align?: 'left' | 'right' } = $props();

	let open = $state(false);
	let rootEl: HTMLDivElement | undefined = $state();

	const path = $derived(page.url.pathname);
	const displayName = $derived(auth.signedIn ? auth.account?.name || 'Signed in' : 'Local mode');
	const displaySub = $derived(
		auth.signedIn ? auth.account?.email || 'YouTube Music connected' : 'Sign in for your library'
	);
	const initial = $derived(displayName.trim().charAt(0).toUpperCase() || 'S');
	const updateBusy = $derived(
		updater.status === 'checking' || updater.status === 'downloading' || updater.status === 'installing'
	);
	const updateReady = $derived(updater.status === 'available' || updater.status === 'ready');
	const updateLabel = $derived.by(() => {
		switch (updater.status) {
			case 'checking':
				return 'Checking…';
			case 'up-to-date':
				return 'Up to date';
			case 'available':
			case 'ready':
				return `Update to v${updater.availableVersion}`;
			case 'downloading':
				return `Downloading…${updater.progress !== null ? ` ${updater.progress}%` : ''}`;
			case 'installing':
				return 'Installing…';
			case 'error':
				return 'Update failed · Retry';
			default:
				return 'Check for updates';
		}
	});

	// Close menu on route navigation.
	$effect(() => {
		void path;
		open = false;
	});

	function onWindowPointerDown(e: PointerEvent) {
		if (!open || !rootEl) return;
		if (!rootEl.contains(e.target as Node)) open = false;
	}

	function onWindowKeyDown(e: KeyboardEvent) {
		if (open && e.key === 'Escape') {
			e.stopPropagation();
			open = false;
		}
	}

	async function handleSignOut() {
		open = false;
		await auth.signOut();
	}

	async function handleUpdateClick() {
		if (updateBusy) return;
		if (updateReady) {
			await updater.install();
		} else {
			await updater.check();
		}
	}
</script>

<svelte:window onpointerdown={onWindowPointerDown} onkeydown={onWindowKeyDown} />

<div class="relative inline-flex" bind:this={rootEl}>
	<button
		type="button"
		class="profile-trigger relative grid place-items-center overflow-hidden rounded-full border border-[var(--labelDivider)] bg-quinary text-primary transition-[transform,background-color,border-color] duration-150 ease-out hover:bg-quaternary active:scale-[0.95]"
		style:width="{size}px"
		style:height="{size}px"
		aria-label="Account and settings menu"
		aria-haspopup="menu"
		aria-expanded={open}
		onclick={() => (open = !open)}
	>
		{#if auth.signedIn && auth.account?.thumbnail}
			<img
				src={auth.account.thumbnail}
				alt={displayName}
				class="size-full object-cover"
				referrerpolicy="no-referrer"
			/>
		{:else if auth.signedIn}
			<span class="text-[13px] font-bold text-key">{initial}</span>
		{:else}
			<User size={Math.round(size * 0.52)} class="text-secondary" />
		{/if}
		{#if auth.signedIn}
			<span
				class="pointer-events-none absolute right-0 bottom-0 size-2 rounded-full bg-key ring-2 ring-[var(--pageBG)]"
				aria-hidden="true"
			></span>
		{/if}
	</button>

	{#if open}
		<div
			role="menu"
			aria-label="Account and settings"
			class="profile-popover glass-popover absolute top-full z-[10010] mt-2 w-60 rounded-2xl border border-[var(--labelDivider)] p-1.5 shadow-[0_14px_36px_var(--dialogShadowColor)] {align === 'right'
				? 'right-0 origin-top-right'
				: 'left-0 origin-top-left'}"
		>
			<div class="flex items-center gap-2.5 rounded-xl px-2.5 py-2">
				<div class="grid size-9 flex-none place-items-center overflow-hidden rounded-full bg-quinary text-primary">
					{#if auth.signedIn && auth.account?.thumbnail}
						<img
							src={auth.account.thumbnail}
							alt=""
							class="size-full object-cover"
							referrerpolicy="no-referrer"
						/>
					{:else if auth.signedIn}
						<span class="text-[14px] font-bold text-key">{initial}</span>
					{:else}
						<User size={18} class="text-secondary" />
					{/if}
				</div>
				<div class="min-w-0 flex-1">
					<p class="truncate text-[13px] font-semibold text-primary">{displayName}</p>
					<p class="truncate text-[11px] text-secondary">{displaySub}</p>
				</div>
			</div>

			<div class="my-1 h-px bg-[var(--labelDivider)]" role="separator"></div>

			<a
				role="menuitem"
				href="/settings"
				class="menu-item {path === '/settings' ? 'bg-quinary font-semibold text-primary' : 'text-secondary'}"
			>
				<Settings size={16} />
				<span>Settings</span>
			</a>
			<a
				role="menuitem"
				href="/settings/appearance"
				class="menu-item {path === '/settings/appearance' ? 'bg-quinary font-semibold text-primary' : 'text-secondary'}"
			>
				<Palette size={16} />
				<span>Appearance</span>
			</a>
			<a
				role="menuitem"
				href="/settings/playback"
				class="menu-item {path === '/settings/playback' ? 'bg-quinary font-semibold text-primary' : 'text-secondary'}"
			>
				<SlidersHorizontal size={16} />
				<span>Playback</span>
			</a>
			<a
				role="menuitem"
				href="/settings/about"
				class="menu-item {path === '/settings/about' ? 'bg-quinary font-semibold text-primary' : 'text-secondary'}"
			>
				<Info size={16} />
				<span>About</span>
			</a>

			{#if updater.supported}
				<button
					type="button"
					role="menuitem"
					class="menu-item w-full text-left {updateReady ? 'font-semibold text-key' : 'text-secondary'}"
					disabled={updateBusy}
					onclick={handleUpdateClick}
				>
					{#if updateReady || updater.status === 'downloading' || updater.status === 'installing'}
						<Download size={16} class="flex-none" />
					{:else}
						<RefreshCw size={16} class="flex-none {updater.status === 'checking' ? 'animate-spin' : ''}" />
					{/if}
					<span class="min-w-0 flex-1 truncate">{updateLabel}</span>
					<span class="flex-none text-[11px] opacity-60">v{__APP_VERSION__}</span>
				</button>
			{/if}

			<div class="my-1 h-px bg-[var(--labelDivider)]" role="separator"></div>

			{#if auth.signedIn}
				<button
					type="button"
					role="menuitem"
					class="menu-item w-full text-left text-secondary"
					disabled={auth.busy}
					onclick={handleSignOut}
				>
					<LogOut size={16} />
					<span>{auth.busy ? 'Signing out…' : 'Sign out'}</span>
				</button>
			{:else}
				<a role="menuitem" href="/login" class="menu-item text-key">
					<LogIn size={16} />
					<span>Sign in to YouTube Music</span>
				</a>
			{/if}
		</div>
	{/if}
</div>

<style>
	.profile-popover {
		animation: profile-pop 160ms cubic-bezier(0.23, 1, 0.32, 1) both;
	}

	@keyframes profile-pop {
		from {
			opacity: 0;
			transform: scale(0.95) translateY(-4px);
		}
		to {
			opacity: 1;
			transform: scale(1) translateY(0);
		}
	}

	.menu-item {
		display: flex;
		align-items: center;
		gap: 10px;
		height: 36px;
		padding-inline: 10px;
		border-radius: 10px;
		font-size: 13px;
		transition: background-color 140ms ease-out, color 140ms ease-out, transform 120ms ease-out;
	}

	.menu-item:hover {
		background: var(--systemQuinary);
		color: var(--systemPrimary);
	}

	.menu-item:active {
		transform: scale(0.98);
	}

	@media (prefers-reduced-motion: reduce) {
		.profile-popover {
			animation-duration: 1ms;
		}
	}
</style>
