<script lang="ts">
	import Check from '@lucide/svelte/icons/check';
	import Ellipsis from '@lucide/svelte/icons/ellipsis';
	import ExternalLink from '@lucide/svelte/icons/external-link';
	import ListPlus from '@lucide/svelte/icons/list-plus';
	import Mic from '@lucide/svelte/icons/mic';
	import MicOff from '@lucide/svelte/icons/mic-off';
	import Play from '@lucide/svelte/icons/play';
	import RefreshCw from '@lucide/svelte/icons/refresh-cw';
	import Search from '@lucide/svelte/icons/search';
	import Square from '@lucide/svelte/icons/square';
	import Trash2 from '@lucide/svelte/icons/trash-2';
	import X from '@lucide/svelte/icons/x';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { onDestroy, onMount } from 'svelte';
	import Artwork from '$lib/components/Artwork.svelte';
	import PageTitle from '$lib/components/PageTitle.svelte';
	import { api, type RecognizedTrack, type Track } from '$lib/ipc';
	import { contextMenu } from '$lib/state/contextMenu.svelte';
	import { player } from '$lib/state/player.svelte';
	import { settings } from '$lib/state/settings.svelte';

	const ASK_AT_SEC = [4, 7, 10, 13] as const;
	const MAX_LISTEN_SEC = ASK_AT_SEC[ASK_AT_SEC.length - 1];
	const RING_BARS = 48;
	const STRIP_BARS = 24;
	const SILENCE_RMS = 0.015;
	const SILENCE_HINT_MS = 2200;

	type Phase = 'idle' | 'listening' | 'matching' | 'found' | 'not_found' | 'error';
	type MatchStage = 'capturing' | 'fingerprinting' | 'matching' | 'lookup';

	const STAGE_STEPS: { id: MatchStage; label: string }[] = [
		{ id: 'capturing', label: 'Capturing' },
		{ id: 'fingerprinting', label: 'Fingerprinting' },
		{ id: 'matching', label: 'Matching' },
		{ id: 'lookup', label: 'Looking up track' }
	];

	let phase = $state<Phase>('idle');
	let matchStage = $state<MatchStage>('capturing');
	let elapsedSec = $state(0);
	let level = $state(0);
	let ringBars = $state<number[]>(Array(RING_BARS).fill(0.06));
	let stripBars = $state<number[]>(Array(STRIP_BARS).fill(0.08));
	let signalDetected = $state(false);
	let showSilenceHint = $state(false);
	let lookupInFlight = $state(false);
	let attemptCount = $state(0);
	let match = $state<RecognizedTrack | null>(null);
	let errorMessage = $state<string | null>(null);
	let permissionDenied = $state(false);
	let history = $state<RecognizedTrack[]>([]);
	let prefersReducedMotion = $state(false);

	let sessionId = 0;
	let wasPlayingBeforeListen = false;
	let stream: MediaStream | null = null;
	let ctx: AudioContext | null = null;
	let analyser: AnalyserNode | null = null;
	let processor: ScriptProcessorNode | null = null;
	let silentGain: GainNode | null = null;
	let rafId: number | null = null;
	let stopTimer: ReturnType<typeof setTimeout> | null = null;
	let stageTimers: ReturnType<typeof setTimeout>[] = [];
	let chunks: Int16Array[] = [];
	let capturedSamples = 0;
	let sampleRate = 48_000;
	let lastLoudAt = 0;
	let nextAskIdx = 0;
	let activeLookup: Promise<RecognizedTrack | null> | null = null;
	let freqData = new Uint8Array(128);
	let smoothedRing = new Float32Array(RING_BARS);
	let smoothedStrip = new Float32Array(STRIP_BARS);

	const motionEnabled = $derived(!settings.reducedMotion && !prefersReducedMotion);
	const stageIndex = $derived(STAGE_STEPS.findIndex((s) => s.id === matchStage));
	const progressRatio = $derived(Math.min(1, elapsedSec / MAX_LISTEN_SEC));

	onMount(() => {
		const mq = window.matchMedia?.('(prefers-reduced-motion: reduce)');
		const onChange = (e: MediaQueryListEvent) => (prefersReducedMotion = e.matches);
		if (mq) {
			prefersReducedMotion = mq.matches;
			mq.addEventListener('change', onChange);
		}

		void loadHistory();

		if (page.url.searchParams.get('listen') === '1') {
			void startListening();
		}

		return () => {
			mq?.removeEventListener('change', onChange);
		};
	});

	onDestroy(() => {
		sessionId++;
		clearStageTimers();
		cleanupAudio();
		resumeIfNeeded();
	});

	async function loadHistory() {
		try {
			history = await api.recognizeHistory();
		} catch {
			// Ignore initial history load failures.
		}
	}

	function pausePlayerForListen() {
		if (player.playing) {
			wasPlayingBeforeListen = true;
			player.pause();
		}
	}

	function resumeIfNeeded() {
		if (wasPlayingBeforeListen) {
			wasPlayingBeforeListen = false;
			player.resume();
		}
	}

	function clearStageTimers() {
		for (const t of stageTimers) clearTimeout(t);
		stageTimers = [];
	}

	function runMatchingStageSequence(sid: number) {
		clearStageTimers();
		matchStage = 'fingerprinting';
		stageTimers.push(
			setTimeout(() => {
				if (sessionId === sid && phase === 'matching') matchStage = 'matching';
			}, 450),
			setTimeout(() => {
				if (sessionId === sid && phase === 'matching') matchStage = 'lookup';
			}, 1150)
		);
	}

	function cleanupAudio() {
		if (rafId !== null) {
			cancelAnimationFrame(rafId);
			rafId = null;
		}
		if (stopTimer) {
			clearTimeout(stopTimer);
			stopTimer = null;
		}
		processor?.disconnect();
		processor = null;
		silentGain?.disconnect();
		silentGain = null;
		analyser?.disconnect();
		analyser = null;
		if (ctx) {
			void ctx.close();
			ctx = null;
		}
		if (stream) {
			for (const track of stream.getTracks()) track.stop();
			stream = null;
		}
		level = 0;
		signalDetected = false;
		smoothedRing.fill(0);
		smoothedStrip.fill(0);
		ringBars = Array(RING_BARS).fill(0.06);
		stripBars = Array(STRIP_BARS).fill(0.08);
	}

	function snapshotSamples(): number[] {
		const merged = new Array<number>(capturedSamples);
		let offset = 0;
		for (const c of chunks) {
			for (let i = 0; i < c.length; i++) merged[offset++] = c[i];
		}
		return merged;
	}

	function formatMicError(err: unknown): { text: string; denied: boolean } {
		const raw = String(err);
		const name = typeof err === 'object' && err !== null && 'name' in err ? String((err as { name?: unknown }).name) : '';
		if (name === 'NotAllowedError' || name === 'PermissionDeniedError' || /denied|permission/i.test(raw)) {
			return {
				text: 'Microphone access was blocked. Allow microphone permission in your device or browser settings and try again.',
				denied: true
			};
		}
		if (name === 'NotFoundError' || /not found|no device/i.test(raw)) {
			return {
				text: 'No microphone was found on this device. Connect a microphone and try again.',
				denied: false
			};
		}
		return {
			text: `Microphone access failed: ${raw}`,
			denied: false
		};
	}

	function startSpectrumLoop(sid: number) {
		const tick = () => {
			if (sessionId !== sid || phase !== 'listening' || !analyser) return;
			analyser.getByteFrequencyData(freqData);
			const bins = freqData.length;
			const nextRing = new Array<number>(RING_BARS);
			const nextStrip = new Array<number>(STRIP_BARS);

			// Mirror spectrum around the circle so bass + highs form a balanced radial halo.
			const half = RING_BARS / 2;
			for (let i = 0; i < half; i++) {
				const u = i / half;
				const idx = Math.min(bins - 1, Math.floor(Math.pow(u, 1.45) * (bins * 0.72)));
				const raw = freqData[idx] / 255;
				const val = Math.max(0.06, Math.min(1, raw * 1.18));
				const prev = smoothedRing[i];
				const next = motionEnabled ? prev + (val - prev) * (val > prev ? 0.38 : 0.14) : val;
				smoothedRing[i] = next;
				smoothedRing[RING_BARS - 1 - i] = next;
			}
			for (let i = 0; i < RING_BARS; i++) nextRing[i] = smoothedRing[i];

			for (let i = 0; i < STRIP_BARS; i++) {
				const u = (i + 0.5) / STRIP_BARS;
				const idx = Math.min(bins - 1, Math.floor(Math.pow(u, 1.35) * (bins * 0.7)));
				const raw = freqData[idx] / 255;
				const val = Math.max(0.08, Math.min(1, raw * 1.25));
				const prev = smoothedStrip[i];
				const next = motionEnabled ? prev + (val - prev) * (val > prev ? 0.42 : 0.16) : val;
				smoothedStrip[i] = next;
				nextStrip[i] = next;
			}

			ringBars = nextRing;
			stripBars = nextStrip;
			rafId = requestAnimationFrame(tick);
		};
		rafId = requestAnimationFrame(tick);
	}

	function triggerProgressiveLookup(sid: number, isFinal: boolean) {
		if (activeLookup || sessionId !== sid) return;
		const rate = sampleRate;
		const pcm = snapshotSamples();
		attemptCount += 1;
		lookupInFlight = true;

		const task = api
			.recognizeAudio(pcm, rate)
			.then(async (found) => {
				if (sessionId !== sid) return null;
				if (found) {
					handleFound(found);
					return found;
				}
				return null;
			})
			.catch((err) => {
				if (sessionId !== sid) return null;
				if (isFinal) {
					handleError(`Recognition failed: ${String(err)}`);
				}
				return null;
			})
			.finally(() => {
				if (sessionId === sid) {
					lookupInFlight = false;
					activeLookup = null;
				}
			});

		activeLookup = task;
		if (isFinal) {
			void finalizeAfterLastLookup(sid, task);
		}
	}

	async function finalizeAfterLastLookup(sid: number, task: Promise<RecognizedTrack | null>) {
		const found = await task;
		if (sessionId !== sid || phase === 'found' || phase === 'error' || phase === 'idle') return;
		if (!found) {
			clearStageTimers();
			cleanupAudio();
			phase = 'not_found';
			resumeIfNeeded();
		}
	}

	function handleFound(found: RecognizedTrack) {
		clearStageTimers();
		cleanupAudio();
		wasPlayingBeforeListen = false;
		match = found;
		errorMessage = null;
		showSilenceHint = false;
		phase = 'found';
		void loadHistory();
	}

	function handleError(message: string, denied = false) {
		clearStageTimers();
		cleanupAudio();
		errorMessage = message;
		permissionDenied = denied;
		showSilenceHint = false;
		phase = 'error';
		resumeIfNeeded();
	}

	function finishCapture(sid: number) {
		if (sessionId !== sid || phase !== 'listening') return;
		phase = 'matching';
		runMatchingStageSequence(sid);
		const finalPending = activeLookup;
		cleanupAudio();
		if (finalPending) {
			void finalizeAfterLastLookup(sid, finalPending);
		} else {
			triggerProgressiveLookup(sid, true);
		}
	}

	async function startListening() {
		if (phase === 'listening') {
			cancelListening();
			return;
		}
		if (phase === 'matching') return;

		sessionId++;
		const sid = sessionId;
		clearStageTimers();
		cleanupAudio();

		match = null;
		errorMessage = null;
		permissionDenied = false;
		showSilenceHint = false;
		elapsedSec = 0;
		attemptCount = 0;
		lookupInFlight = false;
		nextAskIdx = 0;
		chunks = [];
		capturedSamples = 0;
		activeLookup = null;
		matchStage = 'capturing';

		pausePlayerForListen();

		try {
			if (!navigator.mediaDevices?.getUserMedia) {
				throw new Error('Audio recording is not supported in this browser or WebView.');
			}
			const acquired = await navigator.mediaDevices.getUserMedia({
				audio: {
					echoCancellation: false,
					noiseSuppression: false,
					autoGainControl: false
				}
			});
			if (sessionId !== sid) {
				for (const t of acquired.getTracks()) t.stop();
				return;
			}
			stream = acquired;
			ctx = new AudioContext();
			if (ctx.state === 'suspended') {
				await ctx.resume();
			}
			sampleRate = Math.round(ctx.sampleRate);
			const source = ctx.createMediaStreamSource(stream);
			analyser = ctx.createAnalyser();
			analyser.fftSize = 256;
			analyser.smoothingTimeConstant = 0.78;
			freqData = new Uint8Array(analyser.frequencyBinCount);

			// shortcut: ScriptProcessorNode avoids bundling a separate AudioWorklet worker file; zero-gain sink keeps WebView pulling frames silently.
			processor = ctx.createScriptProcessor(4096, 1, 1);
			silentGain = ctx.createGain();
			silentGain.gain.value = 0;

			lastLoudAt = performance.now();
			phase = 'listening';

			processor.onaudioprocess = (ev) => {
				if (sessionId !== sid || phase !== 'listening') return;
				const input = ev.inputBuffer.getChannelData(0);
				const pcm = new Int16Array(input.length);
				let sumSq = 0;
				for (let i = 0; i < input.length; i++) {
					const s = Math.max(-1, Math.min(1, input[i]));
					sumSq += s * s;
					pcm[i] = s < 0 ? Math.round(s * 32768) : Math.round(s * 32767);
				}
				const rms = Math.sqrt(sumSq / input.length);
				level = Math.min(1, rms * 4.5);
				const now = performance.now();
				if (rms >= SILENCE_RMS) {
					lastLoudAt = now;
					signalDetected = true;
					showSilenceHint = false;
				} else if (now - lastLoudAt >= SILENCE_HINT_MS) {
					signalDetected = false;
					showSilenceHint = true;
				}

				chunks.push(pcm);
				capturedSamples += pcm.length;
				elapsedSec = capturedSamples / sampleRate;

				const nextAsk = ASK_AT_SEC[nextAskIdx];
				if (nextAsk !== undefined && elapsedSec >= nextAsk && !activeLookup) {
					nextAskIdx++;
					const isFinal = nextAsk >= MAX_LISTEN_SEC;
					if (isFinal) {
						finishCapture(sid);
					} else {
						triggerProgressiveLookup(sid, false);
					}
				}
			};

			source.connect(analyser);
			source.connect(processor);
			processor.connect(silentGain);
			silentGain.connect(ctx.destination);

			startSpectrumLoop(sid);

			stopTimer = setTimeout(() => {
				if (sessionId === sid && phase === 'listening') {
					finishCapture(sid);
				}
			}, (MAX_LISTEN_SEC + 1.5) * 1000);
		} catch (e) {
			if (sessionId !== sid) return;
			const formatted = formatMicError(e);
			handleError(formatted.text, formatted.denied);
		}
	}

	function cancelListening() {
		sessionId++;
		clearStageTimers();
		cleanupAudio();
		chunks = [];
		capturedSamples = 0;
		activeLookup = null;
		lookupInFlight = false;
		showSilenceHint = false;
		elapsedSec = 0;
		phase = 'idle';
		resumeIfNeeded();
	}

	function toTrack(item: RecognizedTrack): Track | null {
		if (!item.videoId) return null;
		return {
			videoId: item.videoId,
			title: item.title,
			artists: item.artist ? [{ name: item.artist, id: null }] : [],
			album: item.album ? { name: item.album, id: null } : null,
			durationSec: null,
			explicit: false,
			thumbnail: item.coverUrl,
			index: null,
			plays: null
		};
	}

	async function playRecognized(item: RecognizedTrack) {
		const track = toTrack(item);
		if (track) {
			wasPlayingBeforeListen = false;
			player.play(track, undefined, 'Recognized');
			return;
		}
		await goto(`/search?q=${encodeURIComponent(`${item.title} ${item.artist}`.trim())}`);
	}

	function queueNext(item: RecognizedTrack) {
		const track = toTrack(item);
		if (track) player.enqueue(track, true);
	}

	function openMatchMenu(item: RecognizedTrack, e: MouseEvent) {
		const track = toTrack(item);
		if (track) contextMenu.openTrack(track, e, { key: `recognized:${track.videoId}` });
	}

	async function deleteHistoryItem(id: number | null | undefined) {
		if (id == null) return;
		await api.recognizeDeleteHistory(id);
		history = history.filter((item) => item.id !== id);
	}

	async function clearHistory() {
		await api.recognizeClearHistory();
		history = [];
	}

	function ringBarTransform(index: number, total: number): string {
		const angle = (index / total) * 360 - 90;
		return `rotate(${angle} 120 120)`;
	}
</script>

<PageTitle title="Recognize Song" />

<div class="mx-auto flex w-full max-w-2xl flex-col items-center gap-6 px-4 pb-12">
	{#if phase === 'found' && match}
		<section
			class="relative mt-4 flex w-full flex-col items-center rounded-3xl border border-[var(--labelDivider)] bg-quinary/60 p-6 text-center"
			aria-label="Matched song"
		>
			<div
				class="pointer-events-none absolute -top-10 size-56 rounded-full opacity-35 blur-3xl"
				style:background="var(--ot-seed, var(--key))"
			></div>
			<div class="relative shadow-2xl rounded-2xl overflow-hidden">
				<Artwork src={match.coverUrl} width={196} radius="16px" />
			</div>
			<h2 class="relative mt-5 max-w-full truncate text-[22px] font-bold text-primary">{match.title}</h2>
			<p class="relative mt-1 max-w-full truncate text-[14px] text-secondary">
				{[match.artist, match.album].filter(Boolean).join(' · ')}
			</p>
			{#if match.videoId}
				<span class="relative mt-2 inline-flex items-center gap-1 rounded-full bg-key/15 px-2.5 py-0.5 text-[11px] font-medium text-key">
					<Check size={12} /> Saved to Recognized playlist
				</span>
			{/if}

			<div class="relative mt-5 flex flex-wrap items-center justify-center gap-2">
				<button
					type="button"
					class="inline-flex items-center gap-1.5 rounded-full bg-key px-4 py-2 text-[13px] font-semibold text-white transition-transform active:scale-95"
					onclick={() => match && void playRecognized(match)}
				>
					{#if match.videoId}
						<Play size={14} /> Play now
					{:else}
						<Search size={14} /> Find in catalog
					{/if}
				</button>
				{#if match.videoId}
					<button
						type="button"
						class="inline-flex items-center gap-1.5 rounded-full bg-quaternary px-3.5 py-2 text-[13px] font-medium text-primary hover:bg-tertiary/30"
						onclick={() => match && queueNext(match)}
					>
						<ListPlus size={14} /> Play next
					</button>
					<button
						type="button"
						aria-label="More actions and add to playlist"
						class="grid size-9 place-items-center rounded-full bg-quaternary text-primary hover:bg-tertiary/30"
						onclick={(e) => match && openMatchMenu(match, e)}
					>
						<Ellipsis size={16} />
					</button>
				{/if}
				<button
					type="button"
					class="inline-flex items-center gap-1.5 rounded-full bg-quaternary px-3.5 py-2 text-[13px] font-medium text-primary hover:bg-tertiary/30"
					onclick={() => void startListening()}
				>
					<RefreshCw size={13} /> Listen again
				</button>
				{#if match.shazamUrl}
					<a
						href={match.shazamUrl}
						target="_blank"
						rel="noreferrer"
						class="inline-flex items-center gap-1 rounded-full bg-quaternary px-3.5 py-2 text-[13px] text-secondary hover:text-primary"
					>
						Shazam <ExternalLink size={12} />
					</a>
				{/if}
			</div>
		</section>
	{:else}
		<div class="flex flex-col items-center gap-4 pt-3">
			<div class="relative grid size-64 place-items-center">
				<!-- Orbiting radial spectrum ring while listening -->
				<svg
					viewBox="0 0 240 240"
					class="pointer-events-none absolute inset-0 size-full transition-opacity duration-300 {phase === 'listening' ? 'opacity-100' : 'opacity-20'}"
					aria-hidden="true"
				>
					{#if phase === 'matching'}
						<circle
							cx="120"
							cy="120"
							r="96"
							fill="none"
							stroke="var(--key)"
							stroke-opacity="0.18"
							stroke-width="3"
						/>
						<circle
							cx="120"
							cy="120"
							r="96"
							fill="none"
							stroke="var(--key)"
							stroke-width="3.5"
							stroke-linecap="round"
							stroke-dasharray="145 460"
							class={motionEnabled ? 'origin-center animate-[radar-spin_1.3s_linear_infinite]' : ''}
						/>
						<circle
							cx="120"
							cy="120"
							r="82"
							fill="none"
							stroke="var(--ot-seed, var(--key))"
							stroke-opacity="0.35"
							stroke-width="1.5"
							stroke-dasharray="28 32"
							class={motionEnabled ? 'origin-center animate-[radar-spin-rev_2.8s_linear_infinite]' : ''}
						/>
					{:else}
						{#if phase === 'listening'}
							<circle
								cx="120"
								cy="120"
								r="78"
								fill="none"
								stroke="var(--key)"
								stroke-opacity="0.2"
								stroke-width="3"
							/>
							<circle
								cx="120"
								cy="120"
								r="78"
								fill="none"
								stroke="var(--key)"
								stroke-width="3"
								stroke-linecap="round"
								stroke-dasharray={2 * Math.PI * 78}
								stroke-dashoffset={2 * Math.PI * 78 * (1 - progressRatio)}
								transform="rotate(-90 120 120)"
							/>
						{/if}
						{#each ringBars as mag, i (i)}
							{@const len = phase === 'listening' ? 6 + mag * 34 : 5}
							<line
								x1="120"
								y1={36 - len}
								x2="120"
								y2="36"
								transform={ringBarTransform(i, RING_BARS)}
								stroke={signalDetected || phase !== 'listening' ? 'var(--key)' : 'var(--labelTertiary)'}
								stroke-opacity={phase === 'listening' ? 0.35 + mag * 0.65 : 0.45}
								stroke-width="3"
								stroke-linecap="round"
							/>
						{/each}
					{/if}
				</svg>

				<button
					type="button"
					class="relative z-10 grid size-32 place-items-center rounded-full transition-transform active:scale-95 {phase === 'listening' || phase === 'matching'
						? 'bg-key text-white shadow-[0_0_52px_var(--ot-seed)]'
						: 'bg-quinary text-primary hover:bg-quaternary'}"
					style:transform={phase === 'listening' && motionEnabled ? `scale(${1 + level * 0.1})` : undefined}
					disabled={phase === 'matching'}
					aria-label={phase === 'listening' ? 'Stop listening' : phase === 'matching' ? 'Matching song' : 'Tap to identify a song'}
					onclick={() => void startListening()}
				>
					{#if phase === 'listening'}
						<Square size={30} />
					{:else if phase === 'matching'}
						<div class="flex items-end gap-1 h-9" aria-hidden="true">
							{#each [0, 1, 2, 3, 4] as bar (bar)}
								<span
									class="w-1.5 rounded-full bg-white {motionEnabled ? 'animate-[wave-bounce_0.9s_ease-in-out_infinite]' : 'h-5'}"
									style:animation-delay="{bar * 120}ms"
									style:height={motionEnabled ? undefined : '18px'}
								></span>
							{/each}
						</div>
					{:else if phase === 'error' && permissionDenied}
						<MicOff size={38} />
					{:else}
						<Mic size={40} />
					{/if}
				</button>
			</div>

			<!-- Live horizontal audio activity strip -->
			{#if phase === 'listening'}
				<div class="flex flex-col items-center gap-2">
					<div class="flex h-10 items-center gap-1" role="status" aria-live="polite" aria-label={signalDetected ? 'Audio signal detected' : 'Waiting for audio'}>
						{#each stripBars as bar, i (i)}
							<span
								class="w-1 rounded-full transition-colors duration-150 {signalDetected ? 'bg-key' : 'bg-tertiary/60'}"
								style:height="{Math.round(5 + bar * 32)}px"
								style:opacity={signalDetected ? 0.5 + bar * 0.5 : 0.45}
							></span>
						{/each}
					</div>
					<p class="text-[11px] font-medium tracking-wide uppercase {signalDetected ? 'text-key' : 'text-tertiary'}">
						{#if lookupInFlight}
							Checking fingerprint (attempt {attemptCount})…
						{:else if signalDetected}
							Recording audio · {elapsedSec.toFixed(1)}s / {MAX_LISTEN_SEC}s
						{:else}
							Listening for sound · {elapsedSec.toFixed(1)}s / {MAX_LISTEN_SEC}s
						{/if}
					</p>
				</div>
			{/if}

			<!-- Multi-stage matching loader -->
			{#if phase === 'matching'}
				<div class="flex w-full max-w-sm flex-col items-center gap-3 rounded-2xl border border-[var(--labelDivider)] bg-quinary/70 px-4 py-3.5" role="status" aria-live="polite">
					<div class="flex w-full items-center justify-between gap-1">
						{#each STAGE_STEPS as step, idx (step.id)}
							{@const active = idx === stageIndex}
							{@const done = idx < stageIndex}
							<div class="flex flex-1 flex-col items-center gap-1.5">
								<div class="h-1.5 w-full overflow-hidden rounded-full bg-quaternary">
									<div
										class="h-full rounded-full transition-all duration-300 {done || active ? 'bg-key' : 'bg-transparent'} {active && motionEnabled ? 'animate-pulse' : ''}"
										style:width={done ? '100%' : active ? '75%' : '0%'}
									></div>
								</div>
								<span class="text-[10px] font-medium {active ? 'text-primary' : done ? 'text-key' : 'text-tertiary'}">
									{step.label}
								</span>
							</div>
						{/each}
					</div>
				</div>
			{/if}

			<div class="text-center">
				<p class="type-title-3-emphasized">
					{#if phase === 'listening'}
						{#if attemptCount > 0}
							Still listening… refining match
						{:else}
							Listening…
						{/if}
					{:else if phase === 'matching'}
						{STAGE_STEPS[stageIndex]?.label ?? 'Matching'}…
					{:else if phase === 'not_found'}
						Couldn't name that song
					{:else if phase === 'error'}
						Couldn't start listening
					{:else}
						Tap to identify a song
					{/if}
				</p>
				<p class="mt-1 max-w-md text-[12px] text-secondary">
					{#if phase === 'listening' && showSilenceHint}
						No audio detected — check your microphone or move closer to the speaker.
					{:else if phase === 'not_found'}
						Move closer to the speaker and try again. Playback has been restored if it was playing.
					{:else if phase === 'error' && errorMessage}
						{errorMessage}
					{:else}
						Playback pauses while listening. Only a compact frequency fingerprint leaves your device — never raw audio.
					{/if}
				</p>
			</div>

			{#if phase === 'listening'}
				<button
					type="button"
					class="rounded-full bg-quaternary px-4 py-1.5 text-[13px] font-medium text-primary hover:bg-tertiary/30"
					onclick={() => cancelListening()}
				>
					Stop & resume
				</button>
			{:else if phase === 'not_found' || phase === 'error'}
				<button
					type="button"
					class="inline-flex items-center gap-1.5 rounded-full bg-key px-4 py-2 text-[13px] font-semibold text-white"
					onclick={() => void startListening()}
				>
					<RefreshCw size={14} /> Try again
				</button>
			{/if}
		</div>
	{/if}

	{#if history.length > 0}
		<section class="w-full" aria-label="Recent recognitions">
			<div class="mb-2 flex items-center justify-between">
				<h2 class="type-title-3-emphasized">Recent matches</h2>
				<button
					type="button"
					class="inline-flex items-center gap-1 text-[12px] text-secondary hover:text-red"
					onclick={() => void clearHistory()}
				>
					<Trash2 size={13} /> Clear
				</button>
			</div>
			<ul class="flex flex-col gap-1">
				{#each history as item, idx (item.id ?? `${item.title}-${item.foundAt}-${idx}`)}
					<li class="flex items-center gap-1 rounded-xl pr-1 transition-colors hover:bg-quinary">
						<button
							type="button"
							class="flex min-w-0 flex-1 items-center gap-3 rounded-xl px-2 py-2 text-left"
							onclick={() => void playRecognized(item)}
						>
							<Artwork src={item.coverUrl} width={44} radius="8px" />
							<span class="min-w-0 flex-1">
								<span class="block truncate text-[14px] font-medium text-primary">{item.title}</span>
								<span class="block truncate text-[12px] text-secondary">{item.artist}</span>
							</span>
							<Play size={15} class="flex-none text-tertiary" />
						</button>
						{#if item.id != null}
							<button
								type="button"
								aria-label="Remove {item.title} from history"
								class="grid size-8 flex-none place-items-center rounded-full text-tertiary hover:bg-quaternary hover:text-primary"
								onclick={() => void deleteHistoryItem(item.id)}
							>
								<X size={15} />
							</button>
						{/if}
					</li>
				{/each}
			</ul>
		</section>
	{/if}
</div>

<style>
	@keyframes radar-spin {
		to {
			transform: rotate(360deg);
		}
	}
	@keyframes radar-spin-rev {
		to {
			transform: rotate(-360deg);
		}
	}
	@keyframes wave-bounce {
		0%,
		100% {
			height: 10px;
			opacity: 0.7;
		}
		50% {
			height: 32px;
			opacity: 1;
		}
	}
</style>
