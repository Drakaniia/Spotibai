import type { Update } from '@tauri-apps/plugin-updater';
import { player } from '$lib/state/player.svelte';

const FIRST_CHECK_MS = 10_000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
const IDLE_BEFORE_INSTALL_MS = 60_000;
const IDLE_POLL_MS = 5_000;

export type UpdateStatus =
	| 'idle'
	| 'checking'
	| 'up-to-date'
	| 'available'
	| 'downloading'
	| 'ready'
	| 'installing'
	| 'error';

const isDesktop = () =>
	typeof window !== 'undefined' &&
	'__TAURI_INTERNALS__' in window &&
	!/android|iphone|ipad/i.test(navigator.userAgent);

/** Resolves once the player has been paused/stopped for IDLE_BEFORE_INSTALL_MS. */
function whenIdle(): Promise<void> {
	return new Promise((resolve) => {
		let idleSince = player.playing ? 0 : Date.now();
		const timer = setInterval(() => {
			if (player.playing) idleSince = 0;
			else if (!idleSince) idleSince = Date.now();
			else if (Date.now() - idleSince >= IDLE_BEFORE_INSTALL_MS) {
				clearInterval(timer);
				resolve();
			}
		}, IDLE_POLL_MS);
	});
}

let status = $state<UpdateStatus>('idle');
let availableVersion = $state<string | null>(null);
let progress = $state<number | null>(null);
let error = $state<string | null>(null);

let pendingUpdate: Update | null = null;
let downloaded = false;
let busy = false;

async function downloadPending(): Promise<void> {
	if (!pendingUpdate || downloaded) return;
	status = 'downloading';
	progress = null;
	let total = 0;
	let received = 0;
	await pendingUpdate.download((ev) => {
		if (ev.event === 'Started') total = ev.data.contentLength ?? 0;
		else if (ev.event === 'Progress') {
			received += ev.data.chunkLength;
			if (total > 0) progress = Math.min(100, Math.round((received / total) * 100));
		} else if (ev.event === 'Finished') {
			progress = 100;
		}
	});
	downloaded = true;
	status = 'ready';
}

async function applyPending(): Promise<void> {
	if (!pendingUpdate) return;
	status = 'installing';
	await pendingUpdate.install(); // Windows: installer closes and relaunches the app
	const { relaunch } = await import('@tauri-apps/plugin-process');
	await relaunch();
}

async function checkForUpdate(silent = false): Promise<boolean> {
	if (!isDesktop() || busy) return false;
	busy = true;
	status = 'checking';
	error = null;
	try {
		const { check } = await import('@tauri-apps/plugin-updater');
		const update = await check();
		if (!update) {
			pendingUpdate = null;
			downloaded = false;
			availableVersion = null;
			status = silent ? 'idle' : 'up-to-date';
			return false;
		}
		if (pendingUpdate?.version !== update.version) {
			downloaded = false;
			progress = null;
		}
		pendingUpdate = update;
		availableVersion = update.version;
		status = downloaded ? 'ready' : 'available';
		return true;
	} catch (e) {
		if (silent) {
			console.warn('updater:', e);
			status = pendingUpdate ? (downloaded ? 'ready' : 'available') : 'idle';
		} else {
			status = 'error';
			error = e instanceof Error ? e.message : String(e);
		}
		return false;
	} finally {
		busy = false;
	}
}

async function installUpdate(): Promise<void> {
	if (!isDesktop() || !pendingUpdate || busy) return;
	busy = true;
	error = null;
	try {
		await downloadPending();
		await applyPending();
	} catch (e) {
		status = 'error';
		error = e instanceof Error ? e.message : String(e);
	} finally {
		busy = false;
	}
}

async function backgroundRun(): Promise<void> {
	const found = await checkForUpdate(true);
	if (!found || !pendingUpdate || busy) return;
	busy = true;
	try {
		await downloadPending(); // background; playback untouched
	} catch (e) {
		console.warn('updater:', e);
		status = 'available';
		return;
	} finally {
		busy = false;
	}
	await whenIdle();
	if (!pendingUpdate || !downloaded || busy) return;
	busy = true;
	try {
		await applyPending();
	} catch (e) {
		console.warn('updater:', e);
		status = 'ready';
	} finally {
		busy = false;
	}
}

export const updater = {
	get supported() {
		return isDesktop();
	},
	get status() {
		return status;
	},
	get availableVersion() {
		return availableVersion;
	},
	get progress() {
		return progress;
	},
	get error() {
		return error;
	},
	check: () => checkForUpdate(false),
	install: () => installUpdate()
};

/** Starts the background update loop. Returns a stop function. */
export function startUpdater(): () => void {
	if (!isDesktop() || import.meta.env.DEV) return () => {};
	const first = setTimeout(() => void backgroundRun(), FIRST_CHECK_MS);
	const loop = setInterval(() => void backgroundRun(), CHECK_EVERY_MS);
	return () => {
		clearTimeout(first);
		clearInterval(loop);
	};
}
