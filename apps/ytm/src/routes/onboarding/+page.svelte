<script lang="ts">
	import { goto } from '$app/navigation';
	import { tick } from 'svelte';
	import ArrowLeft from '@lucide/svelte/icons/arrow-left';
	import ArrowRight from '@lucide/svelte/icons/arrow-right';
	import Check from '@lucide/svelte/icons/check';
	import LogoMark from '$lib/components/icons/LogoMark.svelte';
	import AppearanceStep from '$lib/components/onboarding/AppearanceStep.svelte';
	import ArtistStep from '$lib/components/onboarding/ArtistStep.svelte';
	import SetupArtwork from '$lib/components/onboarding/SetupArtwork.svelte';
	import { api, type SavedItem } from '$lib/ipc';
	import { MAX_ARTIST_PICKS } from '$lib/features/onboarding/artists';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { settings, type OnboardingAppearance } from '$lib/state/settings.svelte';

	const steps = ['Artists', 'Appearance', 'Sign-in'] as const;
	let step = $state(0);
	let picks = $state<SavedItem[]>([]);
	let appearance = $state(currentAppearance());
	let keepAppearance = $state(false);
	let saving = $state(false);
	let saveError = $state(false);
	let signInUsed = $state(false);
	let heading = $state<HTMLHeadingElement>();

	function currentAppearance(): OnboardingAppearance {
		return {
			pureBlack: settings.pureBlack, liquidGlass: settings.liquidGlass,
			artworkAccent: settings.artworkAccent, seedColor: settings.seedColor
		};
	}

	function pick(artist: SavedItem) {
		if (picks.some(({ id }) => id === artist.id)) {
			picks = picks.filter(({ id }) => id !== artist.id);
		} else if (picks.length < MAX_ARTIST_PICKS) {
			picks = [...picks, artist];
		}
	}

	async function goToStep(next: number) {
		step = next;
		await tick();
		heading?.focus({ preventScroll: true });
		document.getElementById('scrollable-page')?.scrollTo(0, 0);
	}

	function advance(skip = false) {
		if (step === 0 && skip) picks = [];
		if (step === 1) {
			keepAppearance = !skip;
			if (skip) appearance = currentAppearance();
		}
		void goToStep(step + 1);
	}

	async function back() {
		if (auth.loginInProgress) await auth.cancelLogin();
		void goToStep(step - 1);
	}

	async function finish(skip = false) {
		if (saving) return;
		saving = true;
		saveError = false;
		try {
			if (auth.loginInProgress) await auth.cancelLogin();
			await api.finishOnboarding(skip ? [] : picks);
			if (!skip && keepAppearance) settings.applyOnboardingAppearance(appearance);
			void library.refresh();
			await goto('/', { replaceState: true });
		} catch {
			saveError = true;
		} finally {
			saving = false;
		}
	}
</script>

<svelte:head><title>Set up Spotibai</title></svelte:head>

<div class="setup">
	<div class="setup-inner">
		<header class="topbar">
			<div class="brand"><LogoMark size={31} />Spotibai</div>
			<button class="text-button" disabled={saving || auth.busy} onclick={() => void finish(true)}>Skip setup</button>
		</header>

		<div class="stage">
			<SetupArtwork {appearance} {picks} preview={step === 1} />
			<div class="step-content">
				<ol class="progress" aria-label="Setup progress">
					{#each steps as label, index (label)}
						<li aria-current={index === step ? 'step' : undefined} class:current={index === step} class:done={index < step}>
							<span aria-hidden="true">{#if index < step}<Check size={11} strokeWidth={3} />{:else}{index + 1}{/if}</span>
							{label}
						</li>
					{/each}
				</ol>

				{#key step}
					<h1 bind:this={heading} tabindex="-1">
						{#if step === 0}Pick your artists{:else if step === 1}Choose your look{:else}Ready to listen{/if}
					</h1>
				{/key}

				{#if step === 0}
					<p class="intro">Pick up to {MAX_ARTIST_PICKS} artists to save in your Library and hear on Home.</p>
					<ArtistStep {picks} onpick={pick} />
				{:else if step === 1}
					<p class="intro">Preview your colors and glass as you make changes.</p>
					<AppearanceStep bind:appearance />
				{:else}
					<p class="intro">{auth.signedIn
						? 'Find your YouTube Music playlists and liked songs in Library.'
						: 'Start listening as a guest, or connect YouTube Music to bring in your playlists and liked songs.'}</p>
					{#if auth.signedIn}
						<p class="account-status"><Check size={15} />YouTube Music connected</p>
					{:else if auth.loginInProgress}
						<div class="login-panel">
							<p>Finish signing in in the Google window.</p>
							<div class="login-options">
								<button class="secondary" disabled={auth.busy} onclick={() => void auth.checkLogin()}>I’ve signed in</button>
								<button class="text-button" disabled={auth.busy} onclick={() => void auth.cancelLogin()}>Cancel</button>
							</div>
						</div>
					{:else}
						<button
							class="secondary"
							disabled={auth.busy || saving}
							onclick={() => {
								signInUsed = true;
								void auth.openLogin();
							}}
						>{auth.busy ? 'Opening Google…' : 'Sign in with Google'}</button>
					{/if}
					{#if signInUsed && auth.error}<p class="error" role="alert">Couldn’t sign in. Try again or start listening as a guest.</p>{/if}
				{/if}

				{#if saveError}<p class="error" role="alert">Couldn’t save setup. Try again.</p>{/if}
				<footer class="actions">
					{#if step > 0}
						<button class="back" aria-label="Previous step" disabled={saving || auth.busy} onclick={() => void back()}><ArrowLeft size={19} /></button>
					{/if}
					{#if step < 2}
						{#if step === 0 && picks.length}
							<p class="pick-count" aria-live="polite">{picks.length} of {MAX_ARTIST_PICKS} picked</p>
						{/if}
						<button class="text-button skip-step" disabled={saving} onclick={() => advance(true)}>{step === 0 ? 'Skip artists' : 'Skip appearance'}</button>
						<button class="primary" disabled={saving || (step === 0 && !picks.length)} onclick={() => advance()}>
							Continue <ArrowRight size={17} />
						</button>
					{:else}
						<button class="primary finish" disabled={saving || auth.busy} onclick={() => void finish()}>
							{saving ? 'Saving…' : 'Start listening'} <ArrowRight size={17} />
						</button>
					{/if}
				</footer>
			</div>
		</div>
	</div>
</div>

<style>
	.setup { --ob-accent: #f9d4ba; --ob-text: #fff5ef; --ob-muted: #d2c0c8; --ob-on-accent: #321a28; display: flex; flex: 1; justify-content: center; color: var(--ob-text); background: radial-gradient(ellipse at 16% 12%, var(--ob-on-accent) 0%, #1a1119 48%, #130f14 88%); }
	.setup-inner { display: flex; flex-direction: column; width: min(100%, 460px); padding: 10px 18px 0; }
	.topbar { display: flex; justify-content: space-between; align-items: center; gap: 12px; margin-bottom: 10px; }
	.brand { display: flex; align-items: center; gap: 9px; font-size: 1.04rem; font-weight: 750; }
	.stage { display: grid; flex: 1; grid-template-rows: auto 1fr; gap: 17px; }
	.step-content { display: flex; min-width: 0; flex-direction: column; align-items: flex-start; }
	.progress { display: flex; flex-wrap: wrap; gap: 7px 13px; margin-bottom: 8px; }
	.progress li { display: inline-flex; align-items: center; gap: 5px; color: var(--ob-muted); white-space: nowrap; font-size: .73rem; font-weight: 650; }
	.progress li span { display: grid; width: 18px; aspect-ratio: 1; place-items: center; border-radius: 50%; background: #ffffff17; font-size: .62rem; }
	.progress li.current { color: var(--ob-accent); }
	.progress li.current span { background: var(--ob-accent); color: var(--ob-on-accent); }
	.progress li.done span { color: var(--ob-accent); }
	h1 { font-size: clamp(2.25rem, 7.8vw, 3.7rem); line-height: 1.04; letter-spacing: -.055em; font-weight: 770; text-wrap: balance; }
	h1:focus { outline: none; }
	.intro { max-width: 39ch; margin-block: 7px 15px; color: var(--ob-muted); line-height: 1.45; font-size: .94rem; }
	.actions { position: sticky; bottom: 0; z-index: 10; display: flex; align-items: center; gap: 7px; width: calc(100% + 36px); margin-top: auto; margin-inline: -18px; padding: 18px 18px max(18px, var(--safe-bottom, env(safe-area-inset-bottom, 0px))); background: linear-gradient(to bottom, #130f1400 0%, #130f14e8 28%, #130f14fa 100%); backdrop-filter: blur(10px); -webkit-backdrop-filter: blur(10px); }
	.pick-count { margin-right: auto; color: var(--ob-muted); font-size: .72rem; }
	.text-button { min-height: 42px; padding-inline: 8px; border-radius: 9px; color: var(--ob-muted); font-size: .79rem; font-weight: 650; white-space: nowrap; }
	.text-button:hover { color: var(--ob-text); }
	.skip-step { margin-left: auto; }
	.primary, .secondary, .back { display: inline-flex; min-height: 46px; align-items: center; justify-content: center; gap: 8px; border-radius: 12px; padding-inline: 13px; font-size: .88rem; font-weight: 750; }
	.primary { background: var(--ob-accent); color: var(--ob-on-accent); white-space: nowrap; }
	.primary:hover:not(:disabled) { background: #ffe3ce; }
	.primary:disabled, .secondary:disabled, .text-button:disabled, .back:disabled { opacity: .55; }
	.back, .secondary { border: 1px solid #ffffff2b; background: #ffffff09; color: var(--ob-text); }
	.back { width: 46px; flex: none; padding: 0; }
	.finish { flex: 1; }
	.account-status, .error, .login-panel { color: var(--ob-accent); font-size: .9rem; }
	.account-status { display: inline-flex; align-items: center; gap: 6px; }
	.error { margin-top: 8px; }
	.login-panel { display: grid; gap: 10px; }
	.login-options { display: flex; flex-wrap: wrap; gap: 7px; }
	.setup :global(button:focus-visible) { outline: 2px solid var(--ob-accent); outline-offset: 3px; }
	@media (max-width: 360px) {
		.setup-inner { padding-inline: 13px; }
		.actions { gap: 4px; width: calc(100% + 26px); margin-inline: -13px; padding-inline: 13px; }
		.primary { padding-inline: 9px; }
	}
	@media (min-width: 820px) {
		.setup-inner { justify-content: center; width: min(100%, 1140px); padding: 26px clamp(30px, 5.2vw, 70px) 0; }
		.topbar { margin-bottom: 20px; }
		.stage { flex: none; grid-template-columns: minmax(0, 1.05fr) minmax(0, 1fr); grid-template-rows: auto; gap: clamp(24px, 4vw, 59px); }
		.step-content { padding-block: 12px 0; }
		.progress { margin-bottom: 18px; gap: 17px; }
		.progress li { gap: 7px; font-size: .8rem; }
		.intro { margin-block: 10px 24px; font-size: 1rem; }
		.actions { width: 100%; margin-inline: 0; padding: 20px 0 28px; }
		.primary, .secondary, .back { min-height: 48px; padding-inline: 15px; }
		.back { padding: 0; }
	}
</style>
