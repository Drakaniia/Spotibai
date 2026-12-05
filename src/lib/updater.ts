import { player } from '$lib/state/player.svelte';

const FIRST_CHECK_MS = 10_000;
const CHECK_EVERY_MS = 6 * 60 * 60 * 1000;
const IDLE_BEFORE_INSTALL_MS = 60_000;
const IDLE_POLL_MS = 5_000;

const isDesktop = () =>
	'__TAURI_INTERNALS__' in window && !/android|iphone|ipad/i.test(navigator.userAgent);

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

let busy = false;

async function checkOnce(): Promise<void> {
	if (busy) return;
	busy = true;
	try {
		const { check } = await import('@tauri-apps/plugin-updater');
		const update = await check();
		if (!update) return;
		await update.download(); // background; playback untouched
		await whenIdle();
		await update.install(); // Windows: installer closes and relaunches the app
		const { relaunch } = await import('@tauri-apps/plugin-process');
		await relaunch();
	} catch (e) {
		console.warn('updater:', e);
	} finally {
		busy = false;
	}
}

/** Starts the background update loop. Returns a stop function. */
export function startUpdater(): () => void {
	if (!isDesktop() || import.meta.env.DEV) return () => {};
	const first = setTimeout(checkOnce, FIRST_CHECK_MS);
	const loop = setInterval(checkOnce, CHECK_EVERY_MS);
	return () => {
		clearTimeout(first);
		clearInterval(loop);
	};
}
