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

const LATEST_RELEASE_URL = 'https://api.github.com/repos/Drakaniia/Spotibai/releases/latest';
const APK_PROGRESS_EVENT = 'apk-installer://progress';
// Must match InstallerPlugin.NEEDS_PERMISSION in the Android shell.
const NEEDS_INSTALL_PERMISSION = 'needs_install_permission';

const inTauri = () => typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
const isDesktop = () => inTauri() && !/android|iphone|ipad/i.test(navigator.userAgent);
const isAndroid = () => inTauri() && /android/i.test(navigator.userAgent);

interface AndroidRelease {
	version: string;
	notes: string | null;
	url: string;
}

/** True when dotted version `a` is newer than `b` (pre-release suffixes ignored). */
function isNewer(a: string, b: string): boolean {
	const parse = (v: string) => v.replace(/^v/i, '').split('-')[0].split('.').map((n) => parseInt(n, 10) || 0);
	const [pa, pb] = [parse(a), parse(b)];
	for (let i = 0; i < Math.max(pa.length, pb.length); i++) {
		const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
		if (diff !== 0) return diff > 0;
	}
	return false;
}

/** The newest published release that ships an APK and is newer than this build, if any. */
async function findAndroidRelease(): Promise<AndroidRelease | null> {
	const res = await fetch(LATEST_RELEASE_URL, { headers: { Accept: 'application/vnd.github+json' } });
	if (!res.ok) throw new Error(`Update check failed (HTTP ${res.status})`);
	const rel = (await res.json()) as {
		tag_name?: string;
		body?: string;
		assets?: Array<{ name?: string; browser_download_url?: string }>;
	};
	const version = (rel.tag_name ?? '').replace(/^v/i, '');
	const apks = (rel.assets ?? []).filter((a) => a.name?.endsWith('.apk') && a.browser_download_url);
	const apk = apks.find((a) => /universal/i.test(a.name ?? '')) ?? apks[0];
	if (!version || !apk?.browser_download_url || !isNewer(version, __APP_VERSION__)) return null;
	return { version, notes: rel.body?.trim() || null, url: apk.browser_download_url };
}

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

let notes = $state<string | null>(null);
let promptOpen = $state(false);

let pendingUpdate: Update | null = null;
let androidRelease: AndroidRelease | null = null;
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
	if (!(isDesktop() || isAndroid()) || busy) return false;
	busy = true;
	status = 'checking';
	error = null;
	try {
		if (isAndroid()) {
			androidRelease = await findAndroidRelease();
			availableVersion = androidRelease?.version ?? null;
			notes = androidRelease?.notes ?? null;
			status = androidRelease ? 'available' : silent ? 'idle' : 'up-to-date';
			return androidRelease !== null;
		}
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
			status = pendingUpdate || androidRelease ? (downloaded ? 'ready' : 'available') : 'idle';
		} else {
			status = 'error';
			error = e instanceof Error ? e.message : String(e);
		}
		return false;
	} finally {
		busy = false;
	}
}

/** Downloads the APK in Rust, then opens the system installer on it. */
async function installAndroid(release: AndroidRelease): Promise<void> {
	busy = true;
	error = null;
	status = 'downloading';
	progress = 0;
	let unlisten = () => {};
	try {
		const [{ invoke }, { listen }] = await Promise.all([
			import('@tauri-apps/api/core'),
			import('@tauri-apps/api/event')
		]);
		unlisten = await listen<number>(APK_PROGRESS_EVENT, ({ payload }) => {
			progress = payload;
			if (payload >= 100) status = 'installing';
		});
		await invoke('plugin:apk-installer|download_and_install', { url: release.url });
		status = 'ready'; // the system installer is open; this app is replaced when the user confirms
	} catch (e) {
		const msg = e instanceof Error ? e.message : String(e);
		status = 'error';
		error = msg.includes(NEEDS_INSTALL_PERMISSION)
			? 'Allow Spotibai to install apps on the settings screen that just opened, then tap Update again.'
			: msg;
	} finally {
		unlisten();
		busy = false;
	}
}

async function installUpdate(): Promise<void> {
	if (busy) return;
	if (isAndroid()) {
		if (androidRelease) await installAndroid(androidRelease);
		return;
	}
	if (!isDesktop() || !pendingUpdate) return;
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
		return isDesktop() || isAndroid();
	},
	get notes() {
		return notes;
	},
	/** Android: the launch-time "update available" modal. */
	get promptOpen() {
		return promptOpen;
	},
	dismissPrompt: () => {
		promptOpen = false;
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
	if (import.meta.env.DEV) return () => {};
	if (isAndroid()) {
		// One check per launch; the user decides in the modal, nothing installs by itself.
		const first = setTimeout(() => {
			void checkForUpdate(true).then((found) => (promptOpen = found));
		}, FIRST_CHECK_MS);
		return () => clearTimeout(first);
	}
	if (!isDesktop()) return () => {};
	const first = setTimeout(() => void backgroundRun(), FIRST_CHECK_MS);
	const loop = setInterval(() => void backgroundRun(), CHECK_EVERY_MS);
	return () => {
		clearTimeout(first);
		clearInterval(loop);
	};
}
