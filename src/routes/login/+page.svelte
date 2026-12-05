<script lang="ts">
	import { goto } from '$app/navigation';
	import Icon from '$lib/components/Icon.svelte';
	import { auth } from '$lib/state/auth.svelte';

	$effect(() => {
		if (auth.signedIn) {
			void goto('/library', { replaceState: true });
		}
	});
</script>

<header class="sticky top-0 z-10 flex items-center gap-3 bg-background px-4 pt-[calc(var(--safe-top,env(safe-area-inset-top,0px))+8px)] pb-2">
	<button
		aria-label="Back"
		class="grid size-12 shrink-0 place-items-center rounded-full bg-surface-container-high active:opacity-80"
		onclick={() => {
			if (auth.loginInProgress) void auth.cancelLogin();
			history.back();
		}}
	>
		<Icon name="back" />
	</button>
	<span class="text-title-md">YouTube Music</span>
</header>

<div class="mx-auto flex max-w-md flex-col items-center px-6 pt-10 pb-12 text-center">
	<div class="grid size-16 place-items-center rounded-full bg-[#ff0033]/15 text-[#ff0033]">
		<Icon name="play" size={32} />
	</div>

	<h1 class="mt-6 text-headline-md">Sign in to YouTube Music</h1>
	<p class="mt-2 text-body-lg text-on-surface-variant">
		Access your playlists, liked songs, albums, artists, and personalised Home recommendations.
	</p>

	{#if auth.error}
		<div
			role="alert"
			class="mt-6 w-full rounded-md bg-surface-container-high p-4 text-left text-body-md text-on-surface"
		>
			{auth.error}
		</div>
	{/if}

	<div class="mt-8 flex w-full flex-col gap-3">
		{#if !auth.loginInProgress}
			<button
				class="flex h-12 w-full items-center justify-center gap-2 rounded-full bg-on-surface px-6 text-title-md text-background active:opacity-85 disabled:opacity-50"
				disabled={auth.busy}
				onclick={() => void auth.openLogin()}
			>
				{auth.busy ? 'Opening Google sign-in…' : 'Sign in with Google'}
			</button>
		{:else}
			<div class="rounded-md bg-surface-container p-4 text-body-md text-on-surface-variant">
				Complete sign-in in the Google window. Spotibai will close it automatically once YouTube Music loads.
			</div>
			<button
				class="flex h-12 w-full items-center justify-center rounded-full bg-on-surface px-6 text-title-md text-background active:opacity-85 disabled:opacity-50"
				disabled={auth.busy}
				onclick={() => void auth.checkLogin()}
			>
				{auth.busy ? 'Checking session…' : "I've signed in"}
			</button>
			<button
				class="flex h-12 w-full items-center justify-center rounded-full bg-surface-container-high px-6 text-title-sm active:opacity-80"
				onclick={() => void auth.cancelLogin()}
			>
				Cancel
			</button>
		{/if}

		<a
			href="/"
			class="flex h-12 w-full items-center justify-center rounded-full text-title-sm text-on-surface-variant active:bg-on-surface/10"
		>
			Continue signed out
		</a>
	</div>

	<p class="mt-8 text-body-sm text-on-surface-variant">
		Your password only ever goes to Google's sign-in page. Your session cookie is stored in OS secure storage and wiped when you sign out.
	</p>
</div>
