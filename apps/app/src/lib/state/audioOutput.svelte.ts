const KEY = 'spotibai.audioOutput';

type SinkAudio = HTMLAudioElement & { setSinkId?: (id: string) => Promise<void> };

class AudioOutput {
	devices = $state<{ id: string; label: string }[]>([]);
	selected = $state('default');
	error = $state<string | null>(null);
	#el: SinkAudio | null = null;

	get supported() {
		return typeof HTMLMediaElement !== 'undefined' && 'setSinkId' in HTMLMediaElement.prototype;
	}

	/** Called once by the desktop audio layer with its element. */
	register(el: HTMLAudioElement) {
		this.#el = el;
		const saved = localStorage.getItem(KEY);
		if (saved && saved !== 'default') void this.select(saved);
	}

	async refresh() {
		try {
			const all = await navigator.mediaDevices.enumerateDevices();
			let n = 0;
			this.devices = all
				.filter((d) => d.kind === 'audiooutput')
				.map((d) => ({
					id: d.deviceId,
					label: d.label || (d.deviceId === 'default' ? 'System default' : `Output ${++n}`)
				}));
		} catch (e) {
			this.error = String(e);
		}
	}

	async select(id: string) {
		this.error = null;
		try {
			await this.#el?.setSinkId?.(id);
			this.selected = id;
			localStorage.setItem(KEY, id);
		} catch (e) {
			this.error = `Cannot use that output: ${e}`;
			this.selected = 'default';
			localStorage.removeItem(KEY);
		}
	}
}

export const audioOutput = new AudioOutput();
