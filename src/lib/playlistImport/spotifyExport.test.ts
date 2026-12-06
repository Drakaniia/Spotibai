import { describe, expect, it } from 'vitest';
import { parseSpotifyPlaylists, previewSpotifyPlaylist } from './spotifyExport';
import type { MusicItem, Track } from '$lib/ipc';

const item = (id: string, title: string, artist: string, album = 'Album'): MusicItem => ({
	kind: 'song', id, title, subtitle: '', artists: [{ name: artist, id: null }],
	album: { name: album, id: null }, thumbnail: null, wide: false, durationSec: null, explicit: false
});
const track = (videoId: string): Track => ({
	videoId, title: videoId, artists: [], album: null, thumbnail: null, durationSec: null,
	explicit: false, index: null, plays: null
});
const entry = (title: string, uri: string, albumName = 'Album') => ({
	track: { trackName: title, artistName: 'Beyoncé', albumName, trackUri: `spotify:track:${uri}` }
});
const exportFile = (items: unknown[]) => JSON.stringify({ playlists: [{ name: 'Mix', items }] });

describe('Spotify account exports', () => {
	it('rejects an unrelated file and a playlist with missing items', () => {
		expect(() => parseSpotifyPlaylists(['{"streams":[]}'])).toThrow();
		expect(() => parseSpotifyPlaylists(['{"playlists":[{"name":"Mix"}]}'])).toThrow();
	});

	it('previews mirrors in source order, keeping first occurrences and reporting skipped items', async () => {
		const [playlist] = parseSpotifyPlaylists([
			exportFile([entry('B', 'b'), entry('A', 'a'), entry('B', 'b'), entry('Missing', 'm'), { episode: {} }])
		]);
		const preview = await previewSpotifyPlaylist(playlist!, [track('a'), track('b'), track('old')], async (query) =>
			query.startsWith('A ') ? [item('a', 'A', 'Beyonce')] : query.startsWith('B ') ? [item('b', 'B', 'Beyoncé')] : []
		);
		expect(preview.tracks.map((t) => t.videoId)).toEqual(['b', 'a']);
		expect(preview.removed.map((t) => t.videoId)).toEqual(['old']);
		expect(preview.reordered).toBe(true);
		expect(preview.repeated).toBe(1);
		expect(preview.unmatched.map((t) => t.title)).toEqual(['Missing']);
		expect(playlist?.unsupported).toBe(1);
	});

	it('prefers the right album and avoids guessing between different recordings', async () => {
		const [playlist] = parseSpotifyPlaylists([exportFile([entry('A', 'a'), entry('Live', 'b', 'Unknown')])]);
		const preview = await previewSpotifyPlaylist(playlist!, [], async (query) => query.startsWith('A ')
			? [item('wrong', 'A', 'Beyoncé', 'Live'), item('right', 'A', 'Beyoncé')]
			: [item('one', 'Live', 'Beyoncé'), item('two', 'Live', 'Beyoncé', 'Other')]);
		expect(preview.tracks.map((t) => t.videoId)).toEqual(['right']);
		expect(preview.unmatched.map((t) => t.title)).toEqual(['Live']);
	});
});
