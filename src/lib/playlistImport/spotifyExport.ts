import { trackFromMusicItem, type MusicItem, type Track } from '$lib/ipc';

interface SpotifyTrack {
	title: string;
	artist: string;
	album: string;
	uri: string;
}

export interface SpotifyPlaylist {
	title: string;
	description: string;
	modified: string;
	tracks: SpotifyTrack[];
	unsupported: number;
}

export interface SpotifyPreview {
	tracks: Track[];
	added: Track[];
	removed: Track[];
	reordered: boolean;
	repeated: number;
	unmatched: SpotifyTrack[];
}

type ExportItem = {
	track?: { trackName?: unknown; artistName?: unknown; albumName?: unknown; trackUri?: unknown } | null;
	localTrack?: unknown;
};

type ExportPlaylist = {
	name?: unknown;
	description?: unknown;
	lastModifiedDate?: unknown;
	items?: unknown;
};

function valueOf(value: unknown): string {
	return typeof value === 'string' ? value.trim() : '';
}

export function parseSpotifyPlaylists(files: string[]): SpotifyPlaylist[] {
	return files.flatMap((file) => {
		const data = JSON.parse(file.replace(/^\uFEFF/, '')) as { playlists?: unknown } | null;
		if (!Array.isArray(data?.playlists)) throw new Error('Choose Playlist JSON files from your Spotify account export.');
		return (data.playlists as (ExportPlaylist | null)[]).map((playlist) => {
			const title = valueOf(playlist?.name);
			if (!title || !Array.isArray(playlist?.items)) throw new Error('A playlist in this export is missing its name or track list.');
			const tracks: SpotifyTrack[] = [];
			for (const item of playlist.items as (ExportItem | null)[]) {
				const track = item?.track;
				const title = valueOf(track?.trackName);
				const artist = valueOf(track?.artistName);
				const uri = valueOf(track?.trackUri);
				if (title && artist && !item?.localTrack && !uri.startsWith('spotify:local:')) {
					tracks.push({ title, artist, uri, album: valueOf(track?.albumName) });
				}
			}
			return {
				title, description: valueOf(playlist.description), modified: valueOf(playlist.lastModifiedDate),
				tracks, unsupported: playlist.items.length - tracks.length
			};
		});
	});
}

function normalize(value: string): string {
	return value.normalize('NFKD').toLowerCase().replace(/\p{M}/gu, '').replace(/[^\p{L}\p{N}]+/gu, ' ').trim();
}

function recordingTitle(title: string): string {
	return normalize(title.replace(/\s*[([]\s*(?:feat\.?|ft\.?)\s+[^\])]+[\])]\s*$/i, ''));
}

function matchTrack(source: SpotifyTrack, candidates: MusicItem[]): Track | null {
	const title = recordingTitle(source.title);
	const artist = normalize(source.artist);
	const album = normalize(source.album);
	const candidatesById = new Map<string, MusicItem>();
	for (const item of candidates) {
		if (item.kind !== 'song' || recordingTitle(item.title) !== title) continue;
		const names = item.artists.map(({ name }) => normalize(name));
		if (names.includes(artist) || names.join(' ') === artist) {
			candidatesById.set(item.id, item);
		}
	}
	const matches = [...candidatesById.values()];
	const albumMatches = album ? matches.filter((item) => normalize(item.album?.name ?? '') === album) : [];
	const chosen = albumMatches.length === 1 ? albumMatches[0] : matches.length === 1 ? matches[0] : undefined;
	return chosen ? trackFromMusicItem(chosen) : null;
}

export async function previewSpotifyPlaylist(
	playlist: SpotifyPlaylist,
	current: Track[],
	search: (query: string) => Promise<MusicItem[]>,
	onProgress?: (matched: number, total: number) => void,
	signal?: AbortSignal
): Promise<SpotifyPreview> {
	const unique = new Map<string, SpotifyTrack>();
	for (const track of playlist.tracks) {
		const key = track.uri || JSON.stringify([track.title, track.artist, track.album]);
		if (!unique.has(key)) unique.set(key, track);
	}
	const sources = [...unique.values()];
	let repeated = playlist.tracks.length - sources.length;
	const found = new Map<string, Track>();
	const unmatched: SpotifyTrack[] = [];
	for (let start = 0; start < sources.length; start += 4) {
		signal?.throwIfAborted();
		const batch = sources.slice(start, start + 4);
		const results = await Promise.all(batch.map(async (source) =>
			matchTrack(source, await search(`${source.title} ${source.artist}`))
		));
		signal?.throwIfAborted();
		results.forEach((track, index) => {
			if (!track) unmatched.push(batch[index]!);
			else if (found.has(track.videoId)) repeated++;
			else found.set(track.videoId, track);
		});
		onProgress?.(start + batch.length, sources.length);
	}
	const tracks = [...found.values()];
	const available = new Map(found);
	const removed = current.filter((track) => !available.delete(track.videoId));
	const existing = new Set(current.map((track) => track.videoId));
	const added = tracks.filter((track) => !existing.has(track.videoId));
	const retained = [...new Set(current.filter((track) => found.has(track.videoId)).map((track) => track.videoId))];
	const ordered = tracks.filter((track) => existing.has(track.videoId));
	const reordered = ordered.some((track, index) => track.videoId !== retained[index]);
	return { tracks, added, removed, reordered, repeated, unmatched };
}
