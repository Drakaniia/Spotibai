import { trackFromMusicItem, type MusicItem, type Track } from '$lib/ipc';

export type ContextMenuTarget =
	| {
			kind: 'track';
			track: Track;
			removable?: boolean;
			onremove?: () => void;
			triggerKey: string;
	  }
	| {
			kind: 'item';
			item: MusicItem;
			triggerKey: string;
	  };

export interface MenuAnchor {
	x: number;
	y: number;
	rect?: { top: number; bottom: number; left: number; right: number };
}

function anchorFrom(eventOrEl: MouseEvent | HTMLElement): MenuAnchor {
	if ('getBoundingClientRect' in eventOrEl) {
		const r = eventOrEl.getBoundingClientRect();
		return { x: r.right, y: r.bottom, rect: { top: r.top, bottom: r.bottom, left: r.left, right: r.right } };
	}
	if (eventOrEl.type === 'contextmenu') {
		return { x: eventOrEl.clientX, y: eventOrEl.clientY };
	}
	const el =
		eventOrEl.currentTarget && 'getBoundingClientRect' in eventOrEl.currentTarget
			? (eventOrEl.currentTarget as HTMLElement)
			: null;
	if (el) {
		const r = el.getBoundingClientRect();
		return { x: r.right, y: r.bottom, rect: { top: r.top, bottom: r.bottom, left: r.left, right: r.right } };
	}
	return { x: eventOrEl.clientX, y: eventOrEl.clientY };
}

class ContextMenuState {
	target = $state<ContextMenuTarget | null>(null);
	anchor = $state<MenuAnchor | null>(null);

	openTrack(
		track: Track,
		eventOrEl: MouseEvent | HTMLElement,
		opts?: { removable?: boolean; onremove?: () => void; key?: string }
	) {
		const triggerKey = opts?.key ?? `track:${track.setVideoId ?? track.videoId}`;
		this.target = {
			kind: 'track',
			track,
			removable: opts?.removable,
			onremove: opts?.onremove,
			triggerKey
		};
		this.anchor = anchorFrom(eventOrEl);
	}

	openItem(item: MusicItem, eventOrEl: MouseEvent | HTMLElement, key?: string) {
		const triggerKey = key ?? `item:${item.kind}:${item.id}`;
		if (item.kind === 'song' || item.kind === 'video') {
			this.target = {
				kind: 'track',
				track: trackFromMusicItem(item),
				triggerKey
			};
		} else {
			this.target = {
				kind: 'item',
				item,
				triggerKey
			};
		}
		this.anchor = anchorFrom(eventOrEl);
	}

	close() {
		this.target = null;
		this.anchor = null;
	}

	isOpen(key: string): boolean {
		return this.target?.triggerKey === key;
	}
}

export type TrackShortcutAction = 'playlist' | 'like' | 'queue' | 'radio' | 'artist' | 'album';

export function resolveTrackShortcut(
	e: Pick<KeyboardEvent, 'key' | 'altKey' | 'ctrlKey' | 'metaKey'>,
	track: Track
): TrackShortcutAction | null {
	if (e.ctrlKey || e.metaKey) return null;
	const key = e.key.toLowerCase();
	if (e.altKey) {
		if (key === 'a' && track.artists.some((a) => a.id)) return 'artist';
		return null;
	}
	if (key === 'p') return 'playlist';
	if (key === 'l') return 'like';
	if (key === 'q') return 'queue';
	if (key === 'r') return 'radio';
	if (key === 'a' && track.album?.id) return 'album';
	return null;
}

export const contextMenu = new ContextMenuState();
