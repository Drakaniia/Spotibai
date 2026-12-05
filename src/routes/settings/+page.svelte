<script lang="ts">
	import Artwork from '$lib/components/Artwork.svelte';
	import Icon, { type IconName } from '$lib/components/Icon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { auth } from '$lib/state/auth.svelte';
	import { settings } from '$lib/state/settings.svelte';

	const rows = $derived<{ href: string; icon: IconName; title: string; sub: string }[]>([
		{
			href: '/settings/appearance',
			icon: 'palette',
			title: 'Appearance',
			sub: `${settings.pureBlack ? 'Pure black' : 'Dark surface'} · ${
				settings.artworkAccent ? 'Artwork accent' : 'Custom accent'
			}`
		},
		{
			href: '/settings/lyrics',
			icon: 'lyrics',
			title: 'Lyrics sources',
			sub: `${settings.enabledLyricsCount} enabled · ${
				settings.wordHighlight ? 'Word-by-word' : 'Line sync'
			}`
		},
		{
			href: '/settings/playback',
			icon: 'tune',
			title: 'Playback & storage',
			sub: 'Media3 audio cache, history and lyrics cache'
		},
		{
			href: '/settings/about',
			icon: 'info',
			title: 'About & licenses',
			sub: 'Spotibai v0.1.0 · GPL-3.0-or-later'
		}
	]);
</script>

<header class="sticky top-0 z-10 flex items-center bg-background px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+10px)] pb-2">
	<a
		href="/"
		aria-label="Back"
		class="grid size-12 place-items-center rounded-full bg-surface-container-high active:opacity-80"
	>
		<Icon name="back" />
	</a>
</header>

<PageTitle title="Settings" />

<section class="mx-4 mb-5 rounded-lg bg-surface-container p-4" aria-labelledby="account-heading">
	<h2 id="account-heading" class="text-label-md tracking-wider text-on-surface-variant uppercase">
		Account
	</h2>
	{#if auth.signedIn}
		<div class="mt-3 flex items-center gap-3.5">
			{#if auth.account?.thumbnail}
				<Artwork src={auth.account.thumbnail} seed={auth.account.name} class="size-12 rounded-full" />
			{:else}
				<div class="grid size-12 shrink-0 place-items-center rounded-full bg-surface-container-high">
					<Icon name="person" />
				</div>
			{/if}
			<div class="min-w-0 flex-1">
				<div class="truncate text-title-md">{auth.account?.name || 'YouTube Music'}</div>
				<div class="truncate text-body-sm text-on-surface-variant">
					{auth.account?.email || 'Signed in · Remote YT Music library'}
				</div>
			</div>
		</div>
		{#if auth.error}
			<p role="alert" class="mt-3 text-body-sm text-on-surface">{auth.error}</p>
		{/if}
		<div class="mt-4 flex gap-2">
			<button
				class="flex h-12 items-center gap-2 rounded-full bg-surface-container-high px-5 text-title-sm active:opacity-80 disabled:opacity-50"
				disabled={auth.busy}
				onclick={() => void auth.signOut()}
			>
				<Icon name="logout" size={18} />
				{auth.busy ? 'Signing out…' : 'Sign out'}
			</button>
		</div>
	{:else}
		<div class="mt-2 flex items-center justify-between gap-3">
			<div class="min-w-0">
				<div class="text-title-md">Signed out</div>
				<div class="text-body-sm text-on-surface-variant">Using local library on this device</div>
			</div>
			<a
				href="/login"
				class="flex h-12 shrink-0 items-center rounded-full bg-on-surface px-5 text-title-sm text-background active:opacity-85"
			>
				Sign in
			</a>
		</div>
	{/if}
</section>

<nav aria-label="Settings sections" class="mx-4 overflow-hidden rounded-lg bg-surface-container divide-y divide-outline-variant/60">
	{#each rows as row (row.href)}
		<a
			href={row.href}
			class="flex min-h-16 items-center gap-3.5 px-4 py-3 active:bg-on-surface/10"
		>
			<span class="grid size-10 shrink-0 place-items-center rounded-full bg-surface-container-high text-on-surface">
				<Icon name={row.icon} size={20} />
			</span>
			<div class="min-w-0 flex-1">
				<div class="text-title-md">{row.title}</div>
				<div class="truncate text-body-sm text-on-surface-variant">{row.sub}</div>
			</div>
			<span class="text-on-surface-variant">
				<Icon name="chevronRight" size={20} />
			</span>
		</a>
	{/each}
</nav>
