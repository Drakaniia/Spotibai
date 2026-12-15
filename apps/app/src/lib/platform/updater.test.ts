import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

const checkMock = vi.fn();
const relaunchMock = vi.fn();

vi.mock('@tauri-apps/plugin-updater', () => ({
	check: checkMock
}));

vi.mock('@tauri-apps/plugin-process', () => ({
	relaunch: relaunchMock
}));

vi.mock('$lib/state/player.svelte', () => ({
	player: { playing: false }
}));

describe('updater', () => {
	beforeEach(() => {
		vi.resetModules();
		checkMock.mockReset();
		relaunchMock.mockReset();
		vi.stubGlobal('window', { __TAURI_INTERNALS__: {} });
		vi.stubGlobal('navigator', { userAgent: 'Mozilla/5.0 (Windows NT 10.0; Win64; x64)' });
	});

	afterEach(() => {
		vi.unstubAllGlobals();
	});

	it('reports up-to-date when no update is available', async () => {
		checkMock.mockResolvedValueOnce(null);
		const { updater } = await import('./updater.svelte');

		expect(updater.supported).toBe(true);
		expect(await updater.check()).toBe(false);
		expect(updater.status).toBe('up-to-date');
		expect(updater.availableVersion).toBeNull();
	});

	it('tracks available update and installs with progress and relaunch', async () => {
		const download = vi.fn(async (onEvent?: (ev: unknown) => void) => {
			onEvent?.({ event: 'Started', data: { contentLength: 100 } });
			onEvent?.({ event: 'Progress', data: { chunkLength: 50 } });
			onEvent?.({ event: 'Finished' });
		});
		const install = vi.fn().mockResolvedValue(undefined);
		checkMock.mockResolvedValueOnce({ version: '0.5.0', download, install });

		const { updater } = await import('./updater.svelte');
		expect(await updater.check()).toBe(true);
		expect(updater.status).toBe('available');
		expect(updater.availableVersion).toBe('0.5.0');

		await updater.install();
		expect(download).toHaveBeenCalledTimes(1);
		expect(install).toHaveBeenCalledTimes(1);
		expect(relaunchMock).toHaveBeenCalledTimes(1);
		expect(updater.progress).toBe(100);
	});

	it('captures check errors without throwing', async () => {
		checkMock.mockRejectedValueOnce(new Error('network down'));
		const { updater } = await import('./updater.svelte');

		expect(await updater.check()).toBe(false);
		expect(updater.status).toBe('error');
		expect(updater.error).toBe('network down');
	});
});
