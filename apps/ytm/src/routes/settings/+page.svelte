<script lang="ts">
	import LogOut from '@lucide/svelte/icons/log-out';
	import Artwork from '$lib/components/Artwork.svelte';
	import LogoMark from '$lib/components/icons/LogoMark.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import LinkRow from '$lib/components/settings/LinkRow.svelte';
	import SpotifyAccount from '$lib/components/settings/SpotifyAccount.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { auth } from '$lib/state/auth.svelte';
	import { downloads, formatBytes } from '$lib/state/downloads.svelte';
	import { REGIONS, region, regionName } from '$lib/state/region.svelte';
	import { settings } from '$lib/state/settings.svelte';
	import { formatRoomCode, together } from '$lib/state/together.svelte';
	import { updater } from '$lib/platform/updater.svelte';

	const updateStatusText = $derived.by(() => {
		switch (updater.status) {
			case 'checking':
				return 'Checking for updates…';
			case 'up-to-date':
				return 'Up to date';
			case 'available':
				return `Update available: v${updater.availableVersion}`;
			case 'downloading':
				return `Downloading v${updater.availableVersion}…${updater.progress !== null ? ` ${updater.progress}%` : ''}`;
			case 'ready':
				return `v${updater.availableVersion} ready to install`;
			case 'installing':
				return 'Installing update…';
			case 'error':
				return 'Update check failed';
			default:
				return null;
		}
	});
</script>

<PageTitle title="Settings" />

<div class={settingsUi.body}>
	<!-- The account, as the web app's extension hero. -->
	<section class="ot-set-hero" aria-label="Account">
		{#if auth.signedIn && auth.account?.thumbnail}
			<div class="size-11 flex-none"><Artwork src={auth.account.thumbnail} width={44} radius="50%" /></div>
		{:else}
			<LogoMark size={26} class="ot-set-mark" />
		{/if}
		<div class="ot-set-hero-text">
			<p class="type-title-3-emphasized">{auth.signedIn ? auth.account?.name || 'YouTube Music' : 'Signed out'}</p>
			<p class="type-body-tall text-secondary">
				{auth.signedIn ? auth.account?.email || 'Your YouTube Music library' : 'Sign in to use your YouTube Music library. Until then, your library stays on this device.'}
			</p>
		</div>
		{#if auth.signedIn}
			<button class="ot-set-hero-button ot-quiet inline-flex items-center gap-1.5" disabled={auth.busy} onclick={() => void auth.signOut()}>
				<LogOut size={15} />
				{auth.busy ? 'Signing out…' : 'Sign out'}
			</button>
		{:else}
			<a href="/login" class="ot-set-hero-button">Sign in</a>
		{/if}
	</section>
	{#if auth.error}<p role="alert" class={settingsUi.footer}>{auth.error}</p>{/if}

	<SpotifyAccount />

	<h3 class={settingsUi.sectionHeader}>General</h3>
	<nav class={settingsUi.group} aria-label="Settings sections">
		<LinkRow
			href="/settings/appearance"
			label="Appearance"
			detail="{settings.pureBlack ? 'Pure black' : 'Dark'} · {settings.liquidGlass ? 'Liquid Glass' : 'Frosted glass'} · {settings.artworkAccent ? 'Colors from artwork' : 'Custom accent'}"
		/>
		<LinkRow
			href="/settings/lyrics"
			label="Lyrics"
			detail="{settings.enabledLyricsCount} sources · {settings.wordHighlight ? 'Word by word' : 'Line by line'}"
		/>
		<LinkRow href="/settings/playback" label="Playback & Storage" detail="Audio cache, history and lyrics cache" />
		<LinkRow
			href="/settings/downloads"
			label="Downloads & Storage"
			detail="{downloads.snapshot.settings.quality[0].toUpperCase() + downloads.snapshot.settings.quality.slice(1)} quality · {downloads.doneEntries.length} offline · {formatBytes(downloads.snapshot.stats.downloadsBytes + downloads.snapshot.stats.cacheBytes)} used"
		/>
		<LinkRow
			href="/together"
			label="Listen Together"
			detail={together.active && together.view
				? `In room ${formatRoomCode(together.view.code)} · ${together.view.members.length} listening`
				: 'Play in sync with friends over encrypted rooms'}
		/>
		<LinkRow href="/stats" label="Listening Stats" detail="Replay, streaks, and on-device Wrapped" />
		<LinkRow href="/recognize" label="Recognize Song" detail="Identify music playing nearby via fingerprint" />
		<LinkRow href="/onboarding" label="Run setup again" detail="Pick artists and preview a new look" />
		<LinkRow href="/settings/about" label="About" detail="Spotibai v{__APP_VERSION__} · GPL-3.0-or-later" />
	</nav>

	<h3 class={settingsUi.sectionHeader}>Charts</h3>
	<section class={settingsUi.group} aria-label="Chart region">
		<label class={settingsUi.controlRow}>
			<span class={settingsUi.rowText}>
				Region
				<span class={settingsUi.rowDetail}>Which country's top songs Home shows</span>
			</span>
			<select
				class="rounded-[12px] bg-quaternary px-2.5 py-[3px] type-callout text-primary"
				value={region.code}
				onchange={(e) => region.set(e.currentTarget.value)}
			>
				<option value="ZZ">Worldwide</option>
				{#each REGIONS as code (code)}<option value={code}>{regionName(code)}</option>{/each}
			</select>
		</label>
	</section>

	<h3 class={settingsUi.sectionHeader}>Updates</h3>
	<section class={settingsUi.group} aria-label="App version and updates">
		<div class="{settingsUi.row} gap-4">
			<span class={settingsUi.rowText}>
				<span>Version</span>
				<span class={settingsUi.rowDetail} aria-live="polite">
					v{__APP_VERSION__}{#if updateStatusText} · {updateStatusText}{/if}
				</span>
			</span>
			{#if updater.supported}
				{#if updater.status === 'available' || updater.status === 'ready'}
					<button
						class="flex-none rounded-[12px] bg-key-bg px-3 py-1 type-callout-emphasized text-white transition-opacity active:opacity-80"
						onclick={() => void updater.install()}
					>
						Update
					</button>
				{:else if updater.status === 'downloading' || updater.status === 'installing'}
					<button class="{settingsUi.inlineButton} flex-none" disabled>
						{updater.status === 'downloading' ? 'Downloading…' : 'Installing…'}
					</button>
				{:else}
					<button
						class="{settingsUi.inlineButton} flex-none"
						disabled={updater.status === 'checking'}
						onclick={() => void updater.check()}
					>
						{updater.status === 'checking' ? 'Checking…' : 'Check for updates'}
					</button>
				{/if}
			{/if}
		</div>
	</section>
	{#if updater.error}<p role="alert" class={settingsUi.footer}>{updater.error}</p>{/if}
</div>
