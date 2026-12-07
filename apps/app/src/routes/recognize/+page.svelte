<script lang="ts">
	import AudioWaveform from '@lucide/svelte/icons/audio-waveform';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import Mic from '@lucide/svelte/icons/mic';
	import Play from '@lucide/svelte/icons/play';
	import Search from '@lucide/svelte/icons/search';
	import Square from '@lucide/svelte/icons/square';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import { goto } from '$app/navigation';
	import { onDestroy, onMount } from 'svelte';
	import Artwork from '$lib/components/Artwork.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { api, type RecognizedTrack } from '$lib/ipc';
	import { player } from '$lib/state/player.svelte';

	const LISTEN_SECONDS = 5.5;

	let phase = $state<'idle' | 'listening' | 'matching'>('idle');
	let level = $state(0);
	let progress = $state(0);
	let match = $state<RecognizedTrack | null>(null);
	let status = $state<string | null>(null);
	let history = $state<RecognizedTrack[]>([]);

	let stream: MediaStream | null = null;
	let ctx: AudioContext | null = null;
	let processor: ScriptProcessorNode | null = null;
	let stopTimer: ReturnType<typeof setTimeout> | null = null;
	let chunks: Int16Array[] = [];
	let capturedSamples = 0;
	let sampleRate = 48_000;

	onMount(async () => {
		try {
			history = await api.recognizeHistory();
		} catch {
			// Ignore initial history errors.
		}
	});

	onDestroy(() => cleanupAudio());

	function cleanupAudio() {
		if (stopTimer) {
			clearTimeout(stopTimer);
			stopTimer = null;
		}
		processor?.disconnect();
		processor = null;
		if (ctx) {
			void ctx.close();
			ctx = null;
		}
		if (stream) {
			for (const track of stream.getTracks()) track.stop();
			stream = null;
		}
		level = 0;
	}

	async function startListening() {
		if (phase !== 'idle') {
			cancelListening();
			return;
		}
		match = null;
		status = null;
		chunks = [];
		capturedSamples = 0;
		progress = 0;

		try {
			stream = await navigator.mediaDevices.getUserMedia({
				audio: {
					echoCancellation: false,
					noiseSuppression: false,
					autoGainControl: false
				}
			});
			ctx = new AudioContext();
			sampleRate = Math.round(ctx.sampleRate);
			const source = ctx.createMediaStreamSource(stream);
			// shortcut: ScriptProcessorNode avoids bundling a separate AudioWorklet worker file, upgrade to AudioWorklet if WebViews deprecate it.
			processor = ctx.createScriptProcessor(4096, 1, 1);
			const targetSamples = Math.round(sampleRate * LISTEN_SECONDS);

			processor.onaudioprocess = (ev) => {
				if (phase !== 'listening') return;
				const input = ev.inputBuffer.getChannelData(0);
				const pcm = new Int16Array(input.length);
				let sumSq = 0;
				for (let i = 0; i < input.length; i++) {
					const s = Math.max(-1, Math.min(1, input[i]));
					sumSq += s * s;
					pcm[i] = s < 0 ? Math.round(s * 32768) : Math.round(s * 32767);
				}
				chunks.push(pcm);
				capturedSamples += pcm.length;
				level = Math.min(1, Math.sqrt(sumSq / input.length) * 4);
				progress = Math.min(1, capturedSamples / targetSamples);
				if (capturedSamples >= targetSamples) {
					void finishAndMatch();
				}
			};

			source.connect(processor);
			processor.connect(ctx.destination);
			phase = 'listening';
			stopTimer = setTimeout(() => {
				if (phase === 'listening') void finishAndMatch();
			}, (LISTEN_SECONDS + 1.5) * 1000);
		} catch (e) {
			cleanupAudio();
			phase = 'idle';
			status = `Microphone access failed: ${String(e)}`;
		}
	}

	function cancelListening() {
		cleanupAudio();
		phase = 'idle';
		progress = 0;
		status = null;
	}

	async function finishAndMatch() {
		if (phase !== 'listening') return;
		phase = 'matching';
		const rate = sampleRate;
		const total = capturedSamples;
		const captured = chunks;
		chunks = [];
		cleanupAudio();

		const merged: number[] = new Array(total);
		let offset = 0;
		for (const c of captured) {
			for (let i = 0; i < c.length; i++) merged[offset++] = c[i];
		}

		try {
			const found = await api.recognizeAudio(merged, rate);
			if (found) {
				match = found;
				status = null;
				history = await api.recognizeHistory();
			} else {
				status = 'Could not match that clip. Move closer to the speaker and try again.';
			}
		} catch (e) {
			status = `Recognition failed: ${String(e)}`;
		} finally {
			phase = 'idle';
			progress = 0;
		}
	}

	async function playRecognized(item: RecognizedTrack) {
		if (item.videoId) {
			player.play(
				{
					videoId: item.videoId,
					title: item.title,
					artists: item.artist ? [{ name: item.artist, id: null }] : [],
					album: item.album ? { name: item.album, id: null } : null,
					durationSec: null,
					explicit: false,
					thumbnail: item.coverUrl,
					index: null,
					plays: null
				},
				undefined,
				'Recognized'
			);
			return;
		}
		await goto(`/search?q=${encodeURIComponent(`${item.title} ${item.artist}`.trim())}`);
	}

	async function clearHistory() {
		await api.recognizeClearHistory();
		history = [];
	}
</script>

<PageTitle title="Recognize Song" />

<div class="mx-auto flex w-full max-w-2xl flex-col items-center gap-6 px-4 pb-10">
	<div class="flex flex-col items-center gap-4 pt-4">
		<button
			class="relative grid size-36 place-items-center rounded-full transition-transform active:scale-95 {phase === 'listening'
				? 'bg-key text-white shadow-[0_0_48px_var(--ot-seed)]'
				: 'bg-quinary text-primary hover:bg-quaternary'}"
			style:transform={phase === 'listening' ? `scale(${1 + level * 0.12})` : undefined}
			disabled={phase === 'matching'}
			aria-label={phase === 'listening' ? 'Stop listening' : 'Listen for song'}
			onclick={() => void startListening()}
		>
			{#if phase === 'listening'}
				<Square size={36} />
			{:else if phase === 'matching'}
				<AudioWaveform size={42} class="animate-pulse" />
			{:else}
				<Mic size={42} />
			{/if}
		</button>

		<div class="text-center">
			<p class="type-title-3-emphasized">
				{#if phase === 'listening'}
					Listening… {Math.round(progress * 100)}%
				{:else if phase === 'matching'}
					Matching fingerprint…
				{:else}
					Tap to identify a song
				{/if}
			</p>
			<p class="mt-1 text-[12px] text-secondary">
				Only a compact frequency fingerprint leaves your device — never raw audio.
			</p>
		</div>
	</div>

	{#if status}
		<p role="status" class="w-full rounded-xl bg-quinary px-4 py-3 text-center text-[13px] text-secondary">{status}</p>
	{/if}

	{#if match}
		<section class="flex w-full items-center gap-4 rounded-2xl border border-[var(--labelDivider)] bg-quinary/60 p-4" aria-label="Matched song">
			<Artwork src={match.coverUrl} width={72} radius="12px" />
			<div class="min-w-0 flex-1">
				<p class="truncate text-[16px] font-bold text-primary">{match.title}</p>
				<p class="truncate text-[13px] text-secondary">{match.artist}</p>
				{#if match.album}
					<p class="truncate text-[12px] text-tertiary">{match.album}</p>
				{/if}
				<div class="mt-2.5 flex flex-wrap gap-2">
					<button
						class="inline-flex items-center gap-1.5 rounded-full bg-key px-3.5 py-1.5 text-[12px] font-semibold text-white"
						onclick={() => match && void playRecognized(match)}
					>
						{#if match.videoId}
							<Play size={13} /> Play now
						{:else}
							<Search size={13} /> Find in catalog
						{/if}
					</button>
					{#if match.shazamUrl}
						<a
							href={match.shazamUrl}
							target="_blank"
							rel="noreferrer"
							class="inline-flex items-center gap-1 rounded-full bg-quaternary px-3 py-1.5 text-[12px] text-primary"
						>
							Shazam <ExternalLink size={12} />
						</a>
					{/if}
				</div>
			</div>
		</section>
	{/if}

	{#if history.length > 0}
		<section class="w-full" aria-label="Recent recognitions">
			<div class="mb-2 flex items-center justify-between">
				<h2 class="type-title-3-emphasized">Recent matches</h2>
				<button
					class="inline-flex items-center gap-1 text-[12px] text-secondary hover:text-red"
					onclick={() => void clearHistory()}
				>
					<Trash2 size={13} /> Clear
				</button>
			</div>
			<ul class="flex flex-col gap-1">
				{#each history as item, idx (item.id ?? idx)}
					<li>
						<button
							class="flex w-full items-center gap-3 rounded-xl px-2 py-2 text-left transition-colors hover:bg-quinary"
							onclick={() => void playRecognized(item)}
						>
							<Artwork src={item.coverUrl} width={44} radius="8px" />
							<span class="min-w-0 flex-1">
								<span class="block truncate text-[14px] font-medium text-primary">{item.title}</span>
								<span class="block truncate text-[12px] text-secondary">{item.artist}</span>
							</span>
							<Play size={15} class="flex-none text-tertiary" />
						</button>
					</li>
				{/each}
			</ul>
		</section>
	{/if}
</div>
