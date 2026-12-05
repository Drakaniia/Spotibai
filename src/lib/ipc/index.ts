// Typed IPC bindings to the Rust Tauri backend (SPEC §5.1 fallback for pre-1.0 tauri-specta).
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type ItemKind =
	| 'song'
	| 'video'
	| 'album'
	| 'playlist'
	| 'artist'
	| 'episode'
	| 'podcast'
	| 'unknown';

export interface ArtistRef {
	name: string;
	id: string | null;
}

export interface AlbumRef {
	name: string;
	id: string | null;
}

export interface MusicItem {
	kind: ItemKind;
	id: string;
	title: string;
	subtitle: string;
	artists: ArtistRef[];
	album: AlbumRef | null;
	thumbnail: string | null;
	wide: boolean;
	durationSec: number | null;
	explicit: boolean;
}

export type ShelfLayout = 'tracks' | 'square' | 'video' | 'circle';

export interface BrowseLink {
	browseId: string;
	params: string | null;
}

export interface Shelf {
	title: string;
	strapline: string | null;
	layout: ShelfLayout;
	items: MusicItem[];
	seeAll: BrowseLink | null;
}

export interface Track {
	videoId: string;
	title: string;
	artists: ArtistRef[];
	album: AlbumRef | null;
	durationSec: number | null;
	explicit: boolean;
	thumbnail: string | null;
	index: number | null;
	plays: string | null;
	setVideoId?: string | null;
	/** Non-YouTube audio (radio, podcast, Subsonic, device file). Absent = YouTube by videoId. */
	source?: TrackSource | null;
}

export type TrackSource =
	| { kind: 'url'; url: string; headers?: Record<string, string>; live?: boolean }
	| { kind: 'file'; path: string };

export interface LibraryToggle {
	playlistId: string;
	saved: boolean;
}

export interface HeaderInfo {
	title: string;
	subtitle: string;
	meta: string;
	description: string | null;
	thumbnail: string | null;
	artists: ArtistRef[];
	explicit: boolean;
	library: LibraryToggle | null;
}

export interface HomePage {
	shelves: Shelf[];
	continuation: string | null;
}

export interface Category {
	title: string;
	color: string;
	link: BrowseLink;
}

export interface CategoryGroup {
	title: string;
	categories: Category[];
}

export interface ExplorePage {
	shelves: Shelf[];
	categories: CategoryGroup[];
}

export interface AlbumPage extends HeaderInfo {
	id: string;
	tracks: Track[];
	playlistId: string | null;
	more: Shelf[];
}

export interface PlaylistPage extends HeaderInfo {
	id: string;
	tracks: Track[];
	continuation: string | null;
	isLocal: boolean;
}

export interface SubscriptionInfo {
	channelId: string;
	subscribed: boolean;
}

export interface ArtistPage {
	id: string;
	name: string;
	description: string | null;
	heroImage: string | null;
	audience: string | null;
	subscription: SubscriptionInfo | null;
	topSongs: Track[];
	topSongsSeeAll: BrowseLink | null;
	shelves: Shelf[];
}

export interface SearchResults {
	top: MusicItem[];
	songs: MusicItem[];
	artists: MusicItem[];
	albums: MusicItem[];
	playlists: MusicItem[];
	videos: MusicItem[];
}

export interface SuggestionQuery {
	text: string;
	typed: string;
	rest: string;
}

export interface Suggestions {
	queries: SuggestionQuery[];
	items: MusicItem[];
}

export interface BrowsePage {
	title: string;
	shelves: Shelf[];
	grid: MusicItem[];
	tracks: Track[];
}

export interface SavedItem {
	kind: string;
	id: string;
	title: string;
	subtitle: string;
	thumbnail: string | null;
	playlistId?: string | null;
}

export interface LocalPlaylistSummary {
	id: string;
	title: string;
	description: string | null;
	trackCount: number;
	thumbnail: string | null;
	updatedAt: number;
}

export interface LibrarySnapshot {
	isRemote: boolean;
	likedSongs: Track[];
	savedAlbums: SavedItem[];
	savedArtists: SavedItem[];
	savedPlaylists: SavedItem[];
	localPlaylists: LocalPlaylistSummary[];
}

export interface AccountProfile {
	name: string;
	email: string;
	thumbnail: string | null;
}

export interface AuthState {
	signedIn: boolean;
	account: AccountProfile | null;
	loginInProgress: boolean;
	error: string | null;
}

export type RepeatMode = 'off' | 'all' | 'one';
export type QueueTier = 'context' | 'user' | 'autoplay';

export interface QueueEntry {
	entryId: string;
	track: Track;
	tier: QueueTier;
}

export interface QueueSnapshot {
	entries: QueueEntry[];
	currentIndex: number | null;
	sourceTitle: string;
	shuffle: boolean;
	repeat: RepeatMode;
}

export interface PlayerStateSnapshot {
	currentTrack: Track | null;
	currentIndex: number | null;
	playing: boolean;
	buffering: boolean;
	positionMs: number;
	durationMs: number;
	sourceTitle: string;
	shuffle: boolean;
	repeat: RepeatMode;
	error: string | null;
	/** Master volume 0..1 (persisted). */
	volume: number;
	muted: boolean;
	/** Active stream description, web format ("YouTube · Opus 160 kbps · 48.0 kHz"); null while loading. */
	streamInfo: string | null;
	/** Live radio: no duration, no seeking. */
	live: boolean;
	shuffleMode: ShuffleMode;
	smartShuffleAvailable: boolean;
	autoplay: boolean;
	sleepTimer: SleepTimerState;
	/** Loudness-normalization gain on the current track (dB), null when none. */
	loudnessGainDb: number | null;
}

export type ShuffleMode = 'off' | 'on' | 'smart';

export interface SleepTimerState {
	mode: 'off' | 'minutes' | 'endOfTrack';
	/** Unix ms when playback pauses (minutes mode). */
	endsAtMs: number | null;
	remainingMs: number | null;
	/** Wind-down fade progress 0 (not started) .. 1 (silent). */
	windDown: number;
}

export interface PlayerHydration {
	state: PlayerStateSnapshot;
	queue: QueueSnapshot;
}

export interface PoTokenPair {
	player_request_po_token: string;
	streaming_data_po_token: string;
}

export interface IntegrityToken {
	token_bytes: number[];
	expires_in_secs: number;
}

export interface LyricSyllable {
	startMs: number;
	endMs: number;
	startChar: number;
	endChar: number;
}

export interface LyricWord {
	startMs: number;
	endMs: number;
	text: string;
	syllables?: LyricSyllable[];
}

export interface LyricLine {
	timeMs: number;
	text: string;
	words: LyricWord[];
	sungUntilMs: number | null;
	background: LyricLine | null;
	alignment: 'start' | 'end';
}

export interface LyricsQuery {
	videoId: string;
	title: string;
	artist: string;
	durationMs: number;
	album: string | null;
	isrc: string | null;
}

export interface LyricsResult {
	source: string;
	label: string;
	lines: LyricLine[];
	ttml: string;
	wordSynced: boolean;
	synced: boolean;
}

export function trackFromMusicItem(item: MusicItem): Track {
	return {
		videoId: item.id,
		title: item.title,
		artists: item.artists.length ? item.artists : item.subtitle ? [{ name: item.subtitle, id: null }] : [],
		album: item.album,
		durationSec: item.durationSec,
		explicit: item.explicit,
		thumbnail: item.thumbnail,
		index: null,
		plays: null
	};
}

export function artistLine(artists: readonly ArtistRef[], fallback = ''): string {
	return artists.map((a) => a.name).filter(Boolean).join(', ') || fallback;
}

export function itemHref(item: Pick<MusicItem, 'kind' | 'id'>): string | null {
	switch (item.kind) {
		case 'album':
			return `/album/${encodeURIComponent(item.id)}`;
		case 'artist':
			return `/artist/${encodeURIComponent(item.id)}`;
		case 'playlist':
			return `/playlist/${encodeURIComponent(item.id)}`;
		default:
			return null;
	}
}

export const api = {
	getHome: () => invoke<HomePage>('get_home'),
	getHomeContinuation: (token: string) => invoke<HomePage>('get_home_continuation', { token }),
	getExplore: () => invoke<ExplorePage>('get_explore'),
	getBrowse: (browseId: string, params?: string | null, fallbackTitle?: string) =>
		invoke<BrowsePage>('get_browse', { browseId, params: params ?? null, fallbackTitle: fallbackTitle ?? null }),
	searchCatalog: (query: string) => invoke<SearchResults>('search_catalog', { query }),
	searchSuggestions: (input: string) => invoke<Suggestions>('search_suggestions', { input }),
	getAlbum: (id: string) => invoke<AlbumPage>('get_album', { id }),
	getArtist: (id: string) => invoke<ArtistPage>('get_artist', { id }),
	getPlaylist: (id: string) => invoke<PlaylistPage>('get_playlist', { id }),

	getLibrary: () => invoke<LibrarySnapshot>('get_library'),
	refreshLibrary: () => invoke<LibrarySnapshot>('refresh_library'),
	toggleLike: (track: Track) => invoke<boolean>('toggle_like', { track }),
	isLiked: (videoId: string) => invoke<boolean>('is_liked', { videoId }),
	toggleSaveItem: (item: SavedItem) => invoke<boolean>('toggle_save_item', { item }),
	isSavedItem: (kind: string, id: string) => invoke<boolean>('is_saved_item', { kind, id }),
	createPlaylist: (title: string, description?: string | null) =>
		invoke<LocalPlaylistSummary>('create_playlist', { title, description: description ?? null }),
	renamePlaylist: (id: string, title: string) => invoke<void>('rename_playlist', { id, title }),
	deletePlaylist: (id: string) => invoke<void>('delete_playlist', { id }),
	addToPlaylist: (playlistId: string, track: Track) => invoke<void>('add_to_playlist', { playlistId, track }),
	removeFromPlaylist: (playlistId: string, videoId: string, setVideoId?: string | null) =>
		invoke<void>('remove_from_playlist', { playlistId, videoId, setVideoId: setVideoId ?? null }),

	authGetState: () => invoke<AuthState>('auth_get_state'),
	authOpenLogin: () => invoke<AuthState>('auth_open_login'),
	authCheckLogin: () => invoke<AuthState>('auth_check_login'),
	authCancelLogin: () => invoke<AuthState>('auth_cancel_login'),
	authSignOut: () => invoke<AuthState>('auth_sign_out'),
	onAuthChanged: (cb: (state: AuthState) => void): Promise<UnlistenFn> =>
		listen<AuthState>('auth://changed', (e) => cb(e.payload)),

	getRecentSearches: () => invoke<string[]>('get_recent_searches'),
	addRecentSearch: (query: string) => invoke<string[]>('add_recent_search', { query }),
	removeRecentSearch: (query: string) => invoke<string[]>('remove_recent_search', { query }),
	clearRecentSearches: () => invoke<void>('clear_recent_searches'),
	recordPlay: (track: Track) => invoke<void>('record_play', { track }),
	getRecentHistory: () => invoke<Track[]>('get_recent_history'),
	clearPlayHistory: () => invoke<void>('clear_play_history'),
	clearLyricsCache: () => invoke<number>('clear_lyrics_cache'),
	getLyrics: (
		query: LyricsQuery,
		sourceOrder?: string[],
		disabledSources?: string[],
		forceRefresh = false
	) =>
		invoke<LyricsResult | null>('get_lyrics', {
			query,
			sourceOrder: sourceOrder ?? null,
			disabledSources: disabledSources ?? null,
			forceRefresh
		}),

	onLibraryChanged: (cb: (snap: LibrarySnapshot) => void): Promise<UnlistenFn> =>
		listen<LibrarySnapshot>('library://changed', (e) => cb(e.payload)),

	playerGetState: () => invoke<PlayerHydration>('player_get_state'),
	playerPlayContext: (tracks: Track[], startIndex: number, sourceTitle: string) =>
		invoke<void>('player_play_context', { tracks, startIndex, sourceTitle }),
	playerPlayTrack: (track: Track, sourceTitle: string) =>
		invoke<void>('player_play_track', { track, sourceTitle }),
	playerEnqueue: (track: Track, playNext: boolean) =>
		invoke<void>('player_enqueue', { track, playNext }),
	playerJump: (index: number) => invoke<void>('player_jump', { index }),
	playerRemoveQueueItem: (index: number) => invoke<void>('player_remove_queue_item', { index }),
	playerTogglePlay: () => invoke<void>('player_toggle_play'),
	playerPause: () => invoke<void>('player_pause'),
	playerResume: () => invoke<void>('player_resume'),
	playerStop: () => invoke<void>('player_stop'),
	playerNext: () => invoke<void>('player_next'),
	playerPrevious: () => invoke<void>('player_previous'),
	playerSeek: (positionMs: number) => invoke<void>('player_seek', { positionMs }),
	playerToggleShuffle: () => invoke<void>('player_toggle_shuffle'),
	playerCycleRepeat: () => invoke<void>('player_cycle_repeat'),
	playerSetPoToken: (poToken: PoTokenPair | null) =>
		invoke<void>('player_set_po_token', { poToken }),

	ensureVisitorData: () => invoke<string | null>('ensure_visitor_data'),
	fetchBotguardChallenge: () => invoke<Record<string, unknown>>('fetch_botguard_challenge'),
	generateIntegrityToken: (botguardResponse: string) =>
		invoke<IntegrityToken>('generate_integrity_token', { botguardResponse }),

	onPlayerState: (cb: (snap: PlayerStateSnapshot) => void): Promise<UnlistenFn> =>
		listen<PlayerStateSnapshot>('player://state', (e) => cb(e.payload)),
	onPlayerQueue: (cb: (snap: QueueSnapshot) => void): Promise<UnlistenFn> =>
		listen<QueueSnapshot>('player://queue', (e) => cb(e.payload))
};
