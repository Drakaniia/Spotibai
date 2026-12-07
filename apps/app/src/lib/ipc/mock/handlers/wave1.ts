import type {
	CastSnapshot,
	CastTarget,
	RecognizedTrack,
	ReplayRange,
	ReplaySummary,
	StatsBadge,
	WrappedPeriod,
	WrappedSummary
} from '../../index';

let castState: CastSnapshot = {
	scanning: false,
	connecting: false,
	devices: [],
	active: null,
	status: { state: 'idle', positionMs: 0, volume: 1, mediaId: null },
	error: null
};

let recognized: RecognizedTrack[] = [];

const emptyReplay = (range: ReplayRange): ReplaySummary => ({
	range,
	heading: range === 'week' ? 'This week' : range === 'all' ? 'All time' : 'Recent',
	sinceMs: 0,
	minutes: 0,
	plays: 0,
	songs: 0,
	artists: 0,
	topSongs: [],
	topArtists: [],
	topAlbums: [],
	topGenres: [],
	hours: Array(24).fill(0),
	weekdays: Array(7).fill(0),
	memberSinceMs: null
});

const emptyWrapped = (period: WrappedPeriod): WrappedSummary => ({
	period,
	sinceMs: 0,
	untilMs: Date.now(),
	minutes: 0,
	plays: 0,
	songs: 0,
	artists: 0,
	topSongs: [],
	topArtists: [],
	topAlbum: null,
	hours: Array(24).fill(0),
	peakHour: 20,
	clock: 'evening',
	clockTitle: 'Sunset chaser',
	clockLine: 'Evenings are when you press play',
	months: [],
	busiestDayMs: null,
	busiestDayMinutes: 0,
	streakDays: 0,
	onRepeat: null,
	first: null
});

export const handlers = {
	stats_get_replay: ({ range }: { range: ReplayRange }) => emptyReplay(range),
	stats_get_wrapped: ({ period }: { period: WrappedPeriod }) => emptyWrapped(period),
	stats_get_badges: (): StatsBadge[] => [],

	cast_get_state: () => castState,
	cast_scan: () => castState.devices,
	cast_connect: ({ target }: { target: CastTarget }) => {
		castState = { ...castState, active: target, connecting: false, error: null };
		return castState;
	},
	cast_disconnect: () => {
		castState = { ...castState, active: null, connecting: false };
		return castState;
	},
	cast_set_volume: ({ level }: { level: number }) => {
		castState = { ...castState, status: { ...castState.status, volume: level } };
	},

	recognize_audio: (): RecognizedTrack | null => null,
	recognize_history: () => recognized,
	recognize_clear_history: () => {
		recognized = [];
	}
};
