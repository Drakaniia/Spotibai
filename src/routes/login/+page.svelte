<!-- Styled after OpenTune (GPL-3.0): web/app/src/shell/AllowGate.tsx. Modified for Spotibai, 2026-12-05. -->
<script lang="ts">
	import { goto } from '$app/navigation';
	import ChevronLeft from '@lucide/svelte/icons/chevron-left';
	import LogoMark from '$lib/components/icons/LogoMark.svelte';
	import { auth } from '$lib/state/auth.svelte';

	$effect(() => {
		if (auth.signedIn) {
			void goto('/library', { replaceState: true });
		}
	});
	const primary =
		'ot-press inline-flex h-11 w-full items-center justify-center rounded-pill bg-key-bg px-6 type-title-3-emphasized text-white shadow-[0_8px_24px_-8px_rgb(0_0_0/0.45)] disabled:opacity-50';
	const quiet = 'inline-flex h-11 w-full items-center justify-center rounded-pill bg-quinary px-6 type-body-emphasized text-primary active:bg-quaternary';
</script>

<div class="relative min-h-full overflow-hidden">
	<!-- The accent glow, as on Home. -->
	<div class="ot-home-glow" aria-hidden="true"><i></i><i></i><i></i></div>
	<button
		aria-label="Back"
		class="ot-detail-back absolute top-3 left-(--body-gutter) z-1"
		onclick={() => {
			if (auth.loginInProgress) void auth.cancelLogin();
			history.back();
		}}
	>
		<ChevronLeft size={22} strokeWidth={2.4} />
	</button>

	<div class="ot-hero-in relative mx-auto flex max-w-md flex-col items-center px-(--body-gutter) pt-20 pb-12 text-center">
		<LogoMark size={64} class="rounded-[18px] shadow-[0_16px_40px_-12px_#000c]" />
		<h1 class="mt-6 type-large-title-emphasized text-balance">Your music, from YouTube Music</h1>
		<p class="mt-2 type-body-tall text-secondary">Your playlists, liked songs, albums and artists, and a Home made for you.</p>

		{#if auth.error}
			<p role="alert" class="mt-6 w-full rounded-[14px] bg-quinary p-4 text-left type-callout text-red">{auth.error}</p>
		{/if}

		<div class="mt-8 flex w-full flex-col gap-2.5">
			{#if !auth.loginInProgress}
				<button class={primary} disabled={auth.busy} onclick={() => void auth.openLogin()}>
					{auth.busy ? 'Opening Google…' : 'Sign in with Google'}
				</button>
			{:else}
				<p class="rounded-[14px] bg-quinary p-4 type-callout text-secondary">
					Finish signing in in the Google window. Spotibai closes it once YouTube Music loads.
				</p>
				<button class={primary} disabled={auth.busy} onclick={() => void auth.checkLogin()}>
					{auth.busy ? 'Checking…' : 'I’ve Signed In'}
				</button>
				<button class={quiet} onclick={() => void auth.cancelLogin()}>Cancel</button>
			{/if}
			<a href="/" class="inline-flex h-11 w-full items-center justify-center type-body-emphasized text-key">Not Now</a>
		</div>

		<p class="mt-8 type-footnote text-tertiary">
			Your password only goes to Google. Spotibai keeps the session in the system’s secure storage and erases it when you sign out.
		</p>
	</div>
</div>
