<script lang="ts">
	import { spotify } from '$lib/state/spotify.svelte';
	import { settingsUi } from './styles';

	const account = $derived(spotify.account);
</script>

<h3 class={settingsUi.sectionHeader}>Connected services</h3>
<section class="ot-set-hero" aria-label="Spotify account">
	<div class="ot-set-hero-text">
		<p class="type-title-3-emphasized">Spotify <span class="type-callout font-normal text-secondary">· Optional</span></p>
		<p class="type-body-tall text-secondary" aria-live="polite">
			{#if !spotify.loaded}
				Checking Spotify connection…
			{:else if !account}
				Couldn’t check Spotify connection.
			{:else if !account.configured}
				Ongoing feature — coming in a future release.
			{:else if account.profile}
				{account.profile.display_name || 'Spotify account connected'}
				<a href="/library/spotify" class="ot-link ms-2 text-key">Open library</a>
			{:else if account.connecting}
				Finish signing in with Spotify in your browser.
			{:else}
				Optional · Browse your Spotify library and open music in Spotify.
			{/if}
		</p>
	</div>
	{#if account?.profile}
		<button class="ot-set-hero-button ot-quiet" disabled={spotify.busy} onclick={() => void spotify.disconnect()}>
			{spotify.busy ? 'Disconnecting…' : 'Disconnect'}
		</button>
	{:else if account?.connecting}
		<button class="ot-set-hero-button ot-quiet" disabled={spotify.busy} onclick={() => void spotify.cancel()}>Cancel</button>
	{:else if account?.configured}
		<button class="ot-set-hero-button" disabled={spotify.busy} onclick={() => void spotify.connect()}>
			{spotify.busy ? 'Connecting…' : 'Connect Spotify'}
		</button>
	{:else if spotify.loaded && !account}
		<button class="ot-set-hero-button ot-quiet" disabled={spotify.busy} onclick={() => void spotify.refresh()}>Try again</button>
	{/if}
</section>
{#if spotify.error}<p role="alert" class={settingsUi.footer}>{spotify.error}</p>{/if}
