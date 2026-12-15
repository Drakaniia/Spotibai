<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Copy from '@lucide/svelte/icons/copy';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Sparkles from '@lucide/svelte/icons/sparkles';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { api, type BlendResult } from '$lib/ipc';
	import { auth } from '$lib/state/auth.svelte';
	import { library } from '$lib/state/library.svelte';
	import { player } from '$lib/state/player.svelte';

	let myName = $state(auth.account?.name || 'You');
	let myCode = $state<string | null>(null);
	let friendCode = $state('');
	let result = $state<BlendResult | null>(null);
	let copied = $state(false);
	let busy = $state(false);
	let saving = $state(false);
	let savedNotice = $state<string | null>(null);
	let error = $state<string | null>(null);

	async function generateMyCode() {
		busy = true;
		error = null;
		try {
			myCode = await api.blendExportCode(myName);
		} catch (e) {
			error = String(e);
		} finally {
			busy = false;
		}
	}

	async function copyMyCode() {
		if (!myCode) {
			await generateMyCode();
		}
		if (!myCode) return;
		try {
			await navigator.clipboard.writeText(myCode);
			copied = true;
			setTimeout(() => (copied = false), 1800);
		} catch {
			// Clipboard unavailable.
		}
	}

	async function runBlend(e: SubmitEvent) {
		e.preventDefault();
		if (!friendCode.trim()) return;
		busy = true;
		error = null;
		savedNotice = null;
		try {
			result = await api.blendCompute(myName, friendCode);
		} catch (err) {
			error = String(err);
		} finally {
			busy = false;
		}
	}

	async function saveBlendPlaylist() {
		if (!result || result.tracks.length === 0) return;
		saving = true;
		savedNotice = null;
		try {
			const title = `${result.myName} + ${result.theirName} Blend (${result.matchPercent}%)`;
			const pl = await api.createPlaylist(title, result.summary);
			for (const track of result.tracks) {
				await api.addToPlaylist(pl.id, track);
			}
			await library.refresh();
			savedNotice = `Saved "${title}" to Library.`;
		} catch (e) {
			error = String(e);
		} finally {
			saving = false;
		}
	}
</script>

<PageTitle title="Taste Blend" />

<div class="{settingsUi.body} pb-10">
	<p class="mb-5 type-body-tall text-secondary">
		Compare listening taste with a friend and build a shared playlist — serverless, no Spotibai account needed.
	</p>

	<h2 class={settingsUi.sectionHeader}>1. Share your Taste Code</h2>
	<section class="{settingsUi.group} flex flex-col gap-3 p-4">
		<div class="flex flex-wrap items-center gap-2.5">
			<input
				type="text"
				maxlength="30"
				bind:value={myName}
				placeholder="Your name"
				aria-label="Your name"
				class="min-w-[160px] flex-1 rounded-[12px] bg-quaternary px-3 py-2 type-body text-primary placeholder:text-tertiary focus:outline-none"
			/>
			<button
				type="button"
				disabled={busy}
				onclick={() => void copyMyCode()}
				class="ot-press inline-flex items-center gap-1.5 rounded-full bg-key px-4 py-2 type-callout-emphasized text-white disabled:opacity-45"
			>
				{#if copied}<Check size={15} /> Copied{:else}<Copy size={15} /> {myCode ? 'Copy code' : 'Generate & copy'}{/if}
			</button>
		</div>
		{#if myCode}
			<p class="truncate rounded-lg bg-quaternary/60 px-3 py-2 font-mono text-[11px] text-secondary select-all">
				{myCode}
			</p>
		{/if}
	</section>

	<h2 class={settingsUi.sectionHeader}>2. Blend with a friend</h2>
	<form class="{settingsUi.group} flex flex-col gap-3 p-4" onsubmit={runBlend}>
		<textarea
			rows="2"
			bind:value={friendCode}
			placeholder="Paste a friend's SPOTIBAI-BLEND-1:... code"
			aria-label="Friend Blend code"
			class="w-full resize-none rounded-[12px] bg-quaternary px-3 py-2.5 font-mono text-[12px] text-primary placeholder:font-sans placeholder:text-tertiary focus:outline-none"
		></textarea>
		<div class="flex items-center justify-end">
			<button
				type="submit"
				disabled={busy || !friendCode.trim()}
				class="ot-press inline-flex items-center gap-1.5 rounded-full bg-pill-bg px-5 py-2 type-callout-emphasized text-pill disabled:opacity-45"
			>
				<Sparkles size={15} />
				<span>{busy ? 'Blending…' : 'Check taste match'}</span>
			</button>
		</div>
	</form>

	{#if error}
		<p role="alert" class="mt-3 type-callout text-red">{error}</p>
	{/if}

	{#if result}
		<section class="{settingsUi.group} mt-6 flex flex-col gap-4 p-5" aria-label="Blend result">
			<div class="flex flex-wrap items-center justify-between gap-4">
				<div>
					<p class="type-caption-emphasized tracking-wide text-key uppercase">
						{result.myName} × {result.theirName}
					</p>
					<p class="mt-1 text-4xl font-bold tracking-tight text-primary">{result.matchPercent}% match</p>
					<p class="mt-0.5 type-callout text-secondary">{result.summary}</p>
				</div>
				{#if result.tracks.length > 0}
					<div class="flex flex-wrap items-center gap-2">
						<button
							type="button"
							class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill bg-pill-bg px-4 type-callout-emphasized text-pill"
							onclick={() => player.play(result!.tracks[0]!, result!.tracks, `${result!.myName} + ${result!.theirName} Blend`)}
						>
							<PlayIcon size={15} />
							<span>Play</span>
						</button>
						<button
							type="button"
							class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
							aria-label="Shuffle Blend"
							onclick={() => player.shufflePlay(result!.tracks, `${result!.myName} + ${result!.theirName} Blend`)}
						>
							<Shuffle size={17} />
						</button>
						<button
							type="button"
							disabled={saving}
							class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill border-[0.75px] border-quaternary bg-quinary px-3.5 type-callout-emphasized text-primary hover:bg-quaternary disabled:opacity-45"
							onclick={() => void saveBlendPlaylist()}
						>
							<ListPlus size={16} />
							<span>{saving ? 'Saving…' : 'Save playlist'}</span>
						</button>
					</div>
				{/if}
			</div>

			{#if savedNotice}
				<p role="status" class="type-callout text-key">{savedNotice}</p>
			{/if}

			{#if result.sharedArtists.length > 0}
				<div>
					<p class="mb-2 type-caption-emphasized text-secondary">Shared artists ({result.sharedArtists.length})</p>
					<div class="flex flex-wrap gap-1.5">
						{#each result.sharedArtists as artist (artist)}
							<span class="rounded-pill bg-key/15 px-3 py-1 type-caption-emphasized text-key">{artist}</span>
						{/each}
					</div>
				</div>
			{/if}
		</section>

		{#if result.tracks.length > 0}
			<section class="mt-5" aria-label="Blended tracks">
				<h2 class="mb-2 type-title-3-emphasized">Blended playlist ({result.tracks.length})</h2>
				<div class="-mx-(--body-gutter)">
					{#each result.tracks as track (track.videoId)}
						<TrackRow
							{track}
							onplay={() => player.play(track, result!.tracks, `${result!.myName} + ${result!.theirName} Blend`)}
						/>
					{/each}
				</div>
			</section>
		{/if}
	{/if}
</div>
