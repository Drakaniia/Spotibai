<script lang="ts">
	import { onMount } from 'svelte';
	import Disc3 from '@lucide/svelte/icons/disc-3';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Shuffle from '@lucide/svelte/icons/shuffle';
	import Volume2 from '@lucide/svelte/icons/volume-2';
	import VolumeX from '@lucide/svelte/icons/volume-x';
	import PlayIcon from '$lib/components/icons/PlayIcon.svelte';
	import ListSkeleton from '$lib/components/music/ListSkeleton.svelte';
	import PageState from '$lib/components/music/PageState.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import TrackRow from '$lib/components/TrackRow.svelte';
	import { settingsUi } from '$lib/components/settings/styles';
	import { api, type DjSessionSet, type DjVibe } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const VIBES: { id: DjVibe; label: string }[] = [
		{ id: 'forYou', label: 'For You' },
		{ id: 'favorites', label: 'Heavy Rotation' },
		{ id: 'discovery', label: 'Fresh Finds' },
		{ id: 'throwback', label: 'Throwbacks' },
		{ id: 'chill', label: 'Late Night Chill' }
	];

	const ttsAvailable = typeof window !== 'undefined' && 'speechSynthesis' in window;

	let vibe = $state<DjVibe>('forYou');
	let session = $state<DjSessionSet | null>(null);
	let loading = $state(true);
	let error = $state<string | null>(null);
	let voiceIntros = $state(true);
	let recentIds: string[] = [];

	function speakIntro(text: string) {
		if (!ttsAvailable || !voiceIntros || !text.trim()) return;
		try {
			window.speechSynthesis.cancel();
			const utter = new SpeechSynthesisUtterance(text);
			utter.rate = 1.02;
			window.speechSynthesis.speak(utter);
		} catch {
			// Speech synthesis unavailable in this WebView.
		}
	}

	function stopSpeech() {
		if (!ttsAvailable) return;
		try {
			window.speechSynthesis.cancel();
		} catch {
			// Ignore.
		}
	}

	async function loadSet(nextVibe: DjVibe, autoPlay = false) {
		vibe = nextVibe;
		loading = true;
		error = null;
		stopSpeech();
		try {
			const built = await api.djBuildSet(nextVibe, recentIds);
			session = built;
			if (built.tracks.length > 0) {
				recentIds = [...recentIds.slice(-30), ...built.tracks.map((t) => t.videoId)];
				if (autoPlay) {
					speakIntro(built.commentary);
					player.play(built.tracks[0]!, built.tracks, `DJ · ${built.title}`);
				}
			}
		} catch (e) {
			error = String(e);
		} finally {
			loading = false;
		}
	}

	function switchVibe() {
		const idx = VIBES.findIndex((v) => v.id === vibe);
		const next = VIBES[(idx + 1) % VIBES.length]!.id;
		void loadSet(next, true);
	}

	function playCurrentSet() {
		if (!session || session.tracks.length === 0) return;
		speakIntro(session.commentary);
		player.play(session.tracks[0]!, session.tracks, `DJ · ${session.title}`);
	}

	onMount(() => {
		void loadSet('forYou', false);
		return () => stopSpeech();
	});
</script>

<header class="flex items-end justify-between pe-(--body-gutter)">
	<PageTitle title="DJ Mix" />
	<div class="flex items-center gap-2 pb-1">
		{#if ttsAvailable}
			<button
				type="button"
				class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill border-[0.75px] border-quaternary bg-quinary px-3.5 type-callout-emphasized {voiceIntros
					? 'text-key'
					: 'text-secondary'}"
				aria-pressed={voiceIntros}
				onclick={() => {
					voiceIntros = !voiceIntros;
					if (!voiceIntros) stopSpeech();
				}}
			>
				{#if voiceIntros}<Volume2 size={16} />{:else}<VolumeX size={16} />{/if}
				<span>Voice intros</span>
			</button>
		{/if}
		<button
			type="button"
			disabled={loading}
			class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill bg-key px-4 type-callout-emphasized text-white disabled:opacity-45"
			onclick={switchVibe}
		>
			<Disc3 size={16} class={loading ? 'animate-spin' : ''} />
			<span>Switch vibe</span>
		</button>
	</div>
</header>

<div class="mx-(--body-gutter) mt-3 flex flex-wrap gap-2" role="radiogroup" aria-label="DJ vibe">
	{#each VIBES as item (item.id)}
		<button
			type="button"
			role="radio"
			aria-checked={vibe === item.id}
			disabled={loading}
			onclick={() => void loadSet(item.id, false)}
			class="ot-press rounded-pill px-3.5 py-1.5 type-callout-emphasized transition-colors {vibe === item.id
				? 'bg-pill-bg text-pill'
				: 'bg-quinary text-secondary hover:bg-quaternary hover:text-primary'}"
		>
			{item.label}
		</button>
	{/each}
</div>

{#if loading && !session}
	<ListSkeleton variant="tracks" label="Building DJ set" />
{:else if error && !session}
	<PageState title="Couldn’t build DJ set" detail={error} onretry={() => void loadSet(vibe, false)} />
{:else if session}
	<section class="{settingsUi.group} mx-(--body-gutter) mt-4 flex flex-col gap-3 p-5" aria-label="DJ intro">
		<div class="flex flex-wrap items-start justify-between gap-3">
			<div class="min-w-0 flex-1">
				<p class="type-caption-emphasized tracking-wide text-key uppercase">{session.title}</p>
				<p class="mt-1 type-body-tall text-primary">{session.commentary}</p>
				{#if session.seedArtists.length > 0}
					<p class="mt-1.5 type-caption text-secondary">
						Seeded from {session.seedArtists.join(' · ')}
					</p>
				{/if}
			</div>
			{#if session.tracks.length > 0}
				<div class="flex items-center gap-2">
					<button
						type="button"
						class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
						aria-label="Refresh set"
						onclick={() => void loadSet(vibe, false)}
					>
						<RefreshCw size={16} class={loading ? 'animate-spin' : ''} />
					</button>
					<button
						type="button"
						class="ot-press grid size-10 place-items-center rounded-full border-[0.75px] border-quaternary bg-quinary text-primary hover:bg-quaternary"
						aria-label="Shuffle DJ set"
						onclick={() => player.shufflePlay(session!.tracks, `DJ · ${session!.title}`)}
					>
						<Shuffle size={17} />
					</button>
					<button
						type="button"
						class="ot-press inline-flex h-10 items-center gap-1.5 rounded-pill bg-pill-bg px-4 type-callout-emphasized text-pill hover:brightness-110"
						onclick={playCurrentSet}
					>
						<PlayIcon size={15} />
						<span>Play set</span>
					</button>
				</div>
			{/if}
		</div>
	</section>

	{#if session.tracks.length === 0}
		<PageState
			title="Need a few listens first"
			detail="Play or like a couple of songs so DJ Mix can personalize sets around your taste."
		/>
	{:else}
		<section class="pt-4 pb-8" aria-label="DJ set tracks">
			{#each session.tracks as track (track.videoId)}
				<TrackRow
					{track}
					onplay={() => player.play(track, session!.tracks, `DJ · ${session!.title}`)}
				/>
			{/each}
		</section>
	{/if}
{/if}
