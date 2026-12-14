// Desktop WebView audio bridge: executes commands emitted by `plugins/player/src/desktop.rs`
// and reports HTMLAudioElement state/ended/error events back to Rust's PlaybackController.

import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { audioOutput } from '$lib/state/audioOutput.svelte';
import { sleepTimer } from '$lib/state/sleepTimer.svelte';

type DesktopCommand =
	| {
			type: 'load';
			url: string;
			videoId?: string | null;
			startPositionMs?: number | null;
			durationMs?: number | null;
			title?: string | null;
			artist?: string | null;
			album?: string | null;
			artworkUrl?: string | null;
	  }
	| { type: 'pause' }
	| { type: 'resume' }
	| { type: 'seek'; positionMs: number }
	| { type: 'stop' }
	| { type: 'setVolume'; volume: number; muted: boolean };

let started = false;
let desktopAudioEl: HTMLAudioElement | null = null;

export function getDesktopAudioElement(): HTMLAudioElement | null {
	return desktopAudioEl;
}

export async function startDesktopAudio(): Promise<void> {
	if (
		started ||
		typeof window === 'undefined' ||
		!('__TAURI_INTERNALS__' in window) ||
		typeof Audio === 'undefined'
	) {
		return;
	}
	started = true;

	const audio = new Audio();
	audio.preload = 'auto';
	desktopAudioEl = audio;
	audioOutput.register(audio);
	let holdNext = false;

	let currentVideoId: string | null = null;
	let fallbackDurationMs = 0;
	let pendingSeekMs: number | null = null;
	let lastTimeReport = 0;

	const report = (event: Record<string, unknown>) => {
		void invoke('desktop_player_event', { event }).catch(() => {});
	};

	const durationMs = () => {
		if (Number.isFinite(audio.duration) && audio.duration > 0) {
			return Math.round(audio.duration * 1000);
		}
		return fallbackDurationMs;
	};

	const reportState = (playbackState: 'IDLE' | 'BUFFERING' | 'READY' | 'ENDED') => {
		report({
			type: 'state',
			isPlaying: !audio.paused && !audio.ended && playbackState !== 'IDLE',
			playbackState,
			positionMs: Math.max(0, Math.round((audio.currentTime || 0) * 1000)),
			durationMs: durationMs(),
			videoId: currentVideoId
		});
	};

	audio.addEventListener('loadedmetadata', () => {
		if (pendingSeekMs !== null && pendingSeekMs > 0) {
			audio.currentTime = pendingSeekMs / 1000;
			pendingSeekMs = null;
		}
		reportState(audio.paused ? 'READY' : 'READY');
	});

	audio.addEventListener('waiting', () => reportState('BUFFERING'));
	audio.addEventListener('playing', () => {
		lastTimeReport = performance.now();
		reportState('READY');
	});
	audio.addEventListener('pause', () => {
		if (!audio.ended) reportState('READY');
	});
	audio.addEventListener('seeked', () => reportState('READY'));
	audio.addEventListener('timeupdate', () => {
		const now = performance.now();
		if (now - lastTimeReport < 450) return;
		lastTimeReport = now;
		reportState('READY');
	});
	audio.addEventListener('ended', () => {
		reportState('ENDED');
		holdNext = sleepTimer.consumeEndOfSong();
		report({ type: 'ended', videoId: currentVideoId });
	});
	audio.addEventListener('error', () => {
		const code = audio.error?.code ?? 0;
		const message = audio.error?.message || `HTMLAudio error (code ${code})`;
		report({
			type: 'error',
			videoId: currentVideoId,
			code: `HTML_AUDIO_${code}`,
			message
		});
	});

	if ('mediaSession' in navigator) {
		const bind = (action: MediaSessionAction, command: string) => {
			try {
				navigator.mediaSession.setActionHandler(action, () => {
					report({ type: 'remoteCommand', command });
				});
			} catch {
				// Ignore unsupported MediaSession actions.
			}
		};
		bind('play', 'play');
		bind('pause', 'pause');
		bind('nexttrack', 'next');
		bind('previoustrack', 'previous');
	}

	await listen<DesktopCommand>('spotibai-player://desktop-cmd', ({ payload: cmd }) => {
		switch (cmd.type) {
			case 'load': {
				currentVideoId = cmd.videoId ?? null;
				fallbackDurationMs = Math.max(0, cmd.durationMs ?? 0);
				pendingSeekMs = cmd.startPositionMs && cmd.startPositionMs > 0 ? cmd.startPositionMs : null;
				audio.crossOrigin = cmd.url.startsWith('http://127.0.0.1:') ? 'anonymous' : null;
				audio.src = cmd.url;
				audio.load();
				if ('mediaSession' in navigator && typeof MediaMetadata !== 'undefined') {
					navigator.mediaSession.metadata = new MediaMetadata({
						title: cmd.title ?? '',
						artist: cmd.artist ?? '',
						album: cmd.album ?? '',
						artwork: cmd.artworkUrl ? [{ src: cmd.artworkUrl }] : []
					});
				}
				if (holdNext) {
					// Sleep timer "end of song": next track loads but stays paused.
					holdNext = false;
					audio.pause();
					break;
				}
				void audio.play().catch((err) => {
					report({
						type: 'error',
						videoId: currentVideoId,
						code: 'PLAY_REJECTED',
						message: String(err)
					});
				});
				break;
			}
			case 'pause':
				audio.pause();
				break;
			case 'resume':
				void audio.play().catch(() => {});
				break;
			case 'seek':
				if (audio.readyState >= 1) {
					audio.currentTime = Math.max(0, cmd.positionMs / 1000);
				} else {
					pendingSeekMs = cmd.positionMs;
				}
				break;
			case 'stop':
				audio.pause();
				audio.removeAttribute('src');
				audio.load();
				currentVideoId = null;
				fallbackDurationMs = 0;
				pendingSeekMs = null;
				break;
			case 'setVolume': {
				const clamped = Number.isFinite(cmd.volume) ? Math.min(1, Math.max(0, cmd.volume)) : 1;
				audio.volume = clamped * clamped;
				audio.muted = Boolean(cmd.muted);
				break;
			}
		}
	});
}
