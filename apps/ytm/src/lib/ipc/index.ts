// Typed IPC bindings to the Rust Tauri backend (SPEC §5.1 fallback for pre-1.0 tauri-specta).
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type ItemKind =
  | "song"
  | "video"
  | "album"
  | "playlist"
  | "artist"
  | "episode"
  | "podcast"
  | "unknown";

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

export type ShelfLayout = "tracks" | "square" | "video" | "circle";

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
  | {
      kind: "url";
      url: string;
      headers?: Record<string, string>;
      live?: boolean;
    }
  | { kind: "file"; path: string };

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

export interface HomeChip {
  title: string;
  params: string | null;
  selected: boolean;
}

export interface HomePage {
  chips?: HomeChip[];
  shelves: Shelf[];
  continuation: string | null;
}

export interface ForYouPage {
  signedIn: boolean;
  chips: HomeChip[];
  recapShelves: Shelf[];
  mixedShelves: Shelf[];
  homeShelves: Shelf[];
  historyShelves: Shelf[];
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

export type SpotifyImportDestination = "device" | "youtube";

export interface SpotifyAccount {
  configured: boolean;
  profile: { display_name: string | null } | null;
  connecting: boolean;
  error: string | null;
}

export type SpotifySection =
  "playlists" | "likedSongs" | "albums" | "playlistTracks" | "albumTracks";
export type SpotifyResourceKind = "playlist" | "album" | "track" | "episode";

export interface SpotifyLibraryItem {
  id: string;
  kind: SpotifyResourceKind;
  title: string;
  subtitle: string;
  url: string;
  album?: string | null;
  durationSec?: number | null;
  thumbnail?: string | null;
}

export interface SpotifyLibraryPage {
  items: SpotifyLibraryItem[];
  nextOffset: number | null;
}

export interface SpotifyImportRequest {
  sourceTitle: string;
  description: string | null;
  destination: SpotifyImportDestination;
  targetId: string | null;
  expected: [string, string | null][];
  tracks: Track[];
}

export interface SpotifyImportResult {
  id: string;
  warning: string | null;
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

export interface Onboarding {
  pending: boolean;
  artists: SavedItem[];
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

export type RepeatMode = "off" | "all" | "one";
export type QueueTier = "context" | "user" | "autoplay";

export interface RadioChip {
  title: string;
  playlistId: string;
  selected: boolean;
}

export interface QueueEntry {
  entryId: string;
  track: Track;
  tier: QueueTier;
  smart?: boolean;
}

export interface QueueSnapshot {
  entries: QueueEntry[];
  currentIndex: number | null;
  sourceTitle: string;
  sourceHref?: string | null;
  shuffle: boolean;
  smartShuffle?: boolean;
  repeat: RepeatMode;
}

export interface AudioInfo {
  codec: string | null;
  kbps: number | null;
  sampleRate: number | null;
  bitDepth: number | null;
  lossless: boolean;
  sourceLabel: string;
}

export interface PlayerStateSnapshot {
  currentTrack: Track | null;
  currentIndex: number | null;
  playing: boolean;
  buffering: boolean;
  positionMs: number;
  durationMs: number;
  sourceTitle: string;
  sourceHref?: string | null;
  shuffle: boolean;
  smartShuffle?: boolean;
  radioChips?: RadioChip[];
  repeat: RepeatMode;
  error: string | null;
  /** Master volume 0..1 (persisted). */
  volume: number;
  muted: boolean;
  /** Active audio codec/bitrate/sample-rate metadata; null while loading. */
  audioInfo?: AudioInfo | null;
  /** Active stream description, web format ("YouTube · Opus 160 kbps · 48.0 kHz"); null while loading. */
  streamInfo: string | null;
  /** Live radio: no duration, no seeking. */
  live: boolean;
  /** Podcast episode: shows -15s/+30s skip controls and tracks resume position. */
  isPodcast?: boolean;
  shuffleMode: ShuffleMode;
  smartShuffleAvailable: boolean;
  autoplay: boolean;
  sleepTimer: SleepTimerState;
  /** Loudness-normalization gain on the current track (dB), null when none. */
  loudnessGainDb: number | null;
}

export type ShuffleMode = "off" | "on" | "smart";

export interface SleepTimerState {
  mode: "off" | "minutes" | "endOfTrack";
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
  alignment: "start" | "end";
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

export interface PodcastShow {
  browseId: string;
  title: string;
  author: string;
  thumbnailUrl: string | null;
  description: string | null;
}

export interface PodcastEpisode {
  videoId: string;
  title: string;
  showTitle: string;
  showBrowseId: string | null;
  thumbnailUrl: string | null;
  description: string | null;
  published: string | null;
  durationText: string | null;
  playedPercent: number;
}

export interface PodcastShowPage {
  show: PodcastShow;
  episodes: PodcastEpisode[];
  continuation: string | null;
}

export interface MoreEpisodes {
  episodes: PodcastEpisode[];
  continuation: string | null;
}

export interface TopicShows {
  topic: string;
  shows: PodcastShow[];
}

export interface PodcastHome {
  popular: PodcastEpisode[];
  shows: PodcastShow[];
  more: TopicShows[];
}

export interface EpisodeProgress {
  episode: PodcastEpisode;
  positionMs: number;
  durationMs: number;
  updatedAt: number;
  finished: boolean;
  fraction: number;
}

export const PODCAST_TOPICS = [
  "News",
  "Comedy",
  "True crime",
  "Sports",
  "Business",
  "Technology",
  "Health",
  "Science",
  "History",
  "Society & culture",
  "Education",
  "Self-improvement",
  "Music",
  "TV & film",
  "Gaming",
  "Kids & family",
] as const;

export interface RadioStation {
  uuid: string;
  name: string;
  streamUrl: string;
  favicon: string | null;
  homepage: string | null;
  tags: string[];
  country: string | null;
  countryCode: string | null;
  codec: string | null;
  bitrate: number;
  hls: boolean;
}

export const RADIO_TAGS = [
  "pop",
  "rock",
  "jazz",
  "classical",
  "electronic",
  "lo-fi",
  "hip hop",
  "news",
  "ambient",
  "chillout",
  "indie",
  "metal",
  "country",
  "blues",
  "r&b",
  "talk",
] as const;

export interface RoomTrack {
  id: string;
  title: string;
  artist: string;
  thumb?: string | null;
  length?: string | null;
  album?: string | null;
}

export interface RoomMember {
  id: string;
  name: string;
  host?: boolean;
}

export type TogetherPhase =
  "connecting" | "finding" | "waiting" | "live" | "lost" | "ended";

export interface RoomChatLine {
  name: string;
  text: string;
  mine?: boolean;
  system?: boolean;
  at: number;
}

export interface RoomView {
  code: string;
  hosting: boolean;
  myName: string;
  myId: string;
  phase: TogetherPhase;
  relays: number;
  members: RoomMember[];
  hostName: string | null;
  open: boolean;
  chat: RoomChatLine[];
  track: RoomTrack | null;
  hostPrivate: boolean;
  holding: boolean;
  endedReason: string | null;
  requests: RoomMember[];
  askToJoin: boolean;
}

export function trackFromMusicItem(item: MusicItem): Track {
  return {
    videoId: item.id,
    title: item.title,
    artists: item.artists.length
      ? item.artists
      : item.subtitle
        ? [{ name: item.subtitle, id: null }]
        : [],
    album: item.album,
    durationSec: item.durationSec,
    explicit: item.explicit,
    thumbnail: item.thumbnail,
    index: null,
    plays: null,
  };
}

export function artistLine(
  artists: readonly ArtistRef[],
  fallback = "",
): string {
  return (
    artists
      .map((a) => a.name)
      .filter(Boolean)
      .join(", ") || fallback
  );
}

/** Daily Mixes are made on this device each day (`mix_1`..`mix_5`), so they cannot be saved. */
export const isDailyMix = (id: string) => id.startsWith("mix_");

export function itemHref(item: Pick<MusicItem, "kind" | "id">): string | null {
  switch (item.kind) {
    case "album":
      return `/album/${encodeURIComponent(item.id)}`;
    case "artist":
      return `/artist/${encodeURIComponent(item.id)}`;
    case "playlist":
      return `/playlist/${encodeURIComponent(item.id)}`;
    case "podcast":
      return `/podcast/${encodeURIComponent(item.id)}`;
    default:
      return null;
  }
}

export const api = {
  getHome: (params?: string | null) =>
    invoke<HomePage>("get_home", { params: params ?? null }),
  getHomeContinuation: (token: string) =>
    invoke<HomePage>("get_home_continuation", { token }),
  getForYou: (homeParams?: string | null) =>
    invoke<ForYouPage>("get_for_you", { homeParams: homeParams ?? null }),
  getCharts: (country: string, countryName: string) =>
    invoke<Shelf[]>("get_charts", { country, countryName }),
  getExplore: () => invoke<ExplorePage>("get_explore"),
  getBrowse: (
    browseId: string,
    params?: string | null,
    fallbackTitle?: string,
  ) =>
    invoke<BrowsePage>("get_browse", {
      browseId,
      params: params ?? null,
      fallbackTitle: fallbackTitle ?? null,
    }),
  searchCatalog: (query: string) =>
    invoke<SearchResults>("search_catalog", { query }),
  searchSuggestions: (input: string) =>
    invoke<Suggestions>("search_suggestions", { input }),
  getAlbum: (id: string) => invoke<AlbumPage>("get_album", { id }),
  getArtist: (id: string) => invoke<ArtistPage>("get_artist", { id }),
  getPlaylist: (id: string) => invoke<PlaylistPage>("get_playlist", { id }),
  searchSpotifyImportSongs: (query: string) =>
    invoke<MusicItem[]>("search_spotify_import_songs", { query }),
  getSpotifyPlaylistSource: (id: string) =>
    invoke<string | null>("spotify_playlist_source", { id }),
  getSpotifyRefreshTracks: (id: string) =>
    invoke<Track[]>("spotify_refresh_tracks", { id }),
  applySpotifyImport: (request: SpotifyImportRequest) =>
    invoke<SpotifyImportResult>("apply_spotify_import", { request }),
  spotifyAccount: () => invoke<SpotifyAccount>("spotify_account"),
  spotifyConnect: () => invoke<SpotifyAccount>("spotify_connect"),
  spotifyCancel: () => invoke<SpotifyAccount>("spotify_cancel"),
  spotifyDisconnect: () => invoke<SpotifyAccount>("spotify_disconnect"),
  onSpotifyAccountChanged: (handler: (account: SpotifyAccount) => void) =>
    listen<SpotifyAccount>("spotify://account-changed", ({ payload }) =>
      handler(payload),
    ),
  spotifyLibraryPage: (
    section: SpotifySection,
    id: string | null,
    offset: number,
  ) =>
    invoke<SpotifyLibraryPage>("spotify_library_page", { section, id, offset }),
  spotifyOpen: (kind: SpotifyResourceKind, id: string) =>
    invoke<void>("spotify_open", { kind, id }),
  spotifyResolveTrack: (params: {
    spotifyId: string;
    title: string;
    artist: string;
    album?: string | null;
    durationSec?: number | null;
  }) => invoke<Track>("spotify_resolve_track", params),
  getSongRadio: (videoId: string) =>
    invoke<Track[]>("get_song_radio", { videoId }),

  getPodcastHome: () => invoke<PodcastHome>("get_podcast_home"),
  searchPodcastShows: (query: string) =>
    invoke<PodcastShow[]>("search_podcast_shows", { query }),
  searchPodcastEpisodes: (query: string) =>
    invoke<PodcastEpisode[]>("search_podcast_episodes", { query }),
  getPodcastShow: (browseId: string) =>
    invoke<PodcastShowPage>("get_podcast_show", { browseId }),
  getPodcastMoreEpisodes: (show: PodcastShow, token: string) =>
    invoke<MoreEpisodes>("get_podcast_more_episodes", { show, token }),
  getPodcastLatestEpisodes: (perShow?: number) =>
    invoke<PodcastEpisode[]>("get_podcast_latest_episodes", {
      perShow: perShow ?? null,
    }),
  listSubscribedPodcasts: () =>
    invoke<PodcastShow[]>("list_subscribed_podcasts"),
  isPodcastSubscribed: (browseId: string) =>
    invoke<boolean>("is_podcast_subscribed", { browseId }),
  togglePodcastSubscription: (show: PodcastShow) =>
    invoke<boolean>("toggle_podcast_subscription", { show }),
  listPodcastProgress: () => invoke<EpisodeProgress[]>("list_podcast_progress"),
  playPodcastEpisode: (episode: PodcastEpisode) =>
    invoke<void>("play_podcast_episode", { episode }),

  radioPopular: (limit?: number) =>
    invoke<RadioStation[]>("radio_popular", { limit: limit ?? null }),
  radioSearch: (opts: {
    query?: string;
    tag?: string;
    countryCode?: string;
    limit?: number;
  }) =>
    invoke<RadioStation[]>("radio_search", {
      query: opts.query ?? null,
      tag: opts.tag ?? null,
      countryCode: opts.countryCode ?? null,
      limit: opts.limit ?? null,
    }),
  radioFavorites: () => invoke<RadioStation[]>("radio_favorites"),
  radioToggleFavorite: (station: RadioStation) =>
    invoke<boolean>("radio_toggle_favorite", { station }),
  radioRecents: () => invoke<RadioStation[]>("radio_recents"),
  radioAddCustom: (name: string, streamUrl: string) =>
    invoke<RadioStation>("radio_add_custom", { name, streamUrl }),
  radioRemoveFavorite: (uuid: string) =>
    invoke<void>("radio_remove_favorite", { uuid }),
  playRadioStation: (station: RadioStation) =>
    invoke<void>("play_radio_station", { station }),

  getLibrary: () => invoke<LibrarySnapshot>("get_library"),
  getOnboarding: () => invoke<Onboarding>("get_onboarding"),
  finishOnboarding: (artists: SavedItem[]) =>
    invoke<void>("finish_onboarding", { artists }),
  refreshLibrary: () => invoke<LibrarySnapshot>("refresh_library"),
  toggleLike: (track: Track) => invoke<boolean>("toggle_like", { track }),
  isLiked: (videoId: string) => invoke<boolean>("is_liked", { videoId }),
  toggleSaveItem: (item: SavedItem) =>
    invoke<boolean>("toggle_save_item", { item }),
  isSavedItem: (kind: string, id: string) =>
    invoke<boolean>("is_saved_item", { kind, id }),
  createPlaylist: (title: string, description?: string | null) =>
    invoke<LocalPlaylistSummary>("create_playlist", {
      title,
      description: description ?? null,
    }),
  renamePlaylist: (id: string, title: string) =>
    invoke<void>("rename_playlist", { id, title }),
  deletePlaylist: (id: string) => invoke<void>("delete_playlist", { id }),
  addToPlaylist: (playlistId: string, track: Track) =>
    invoke<void>("add_to_playlist", { playlistId, track }),
  removeFromPlaylist: (
    playlistId: string,
    videoId: string,
    setVideoId?: string | null,
  ) =>
    invoke<void>("remove_from_playlist", {
      playlistId,
      videoId,
      setVideoId: setVideoId ?? null,
    }),

  authGetState: () => invoke<AuthState>("auth_get_state"),
  authOpenLogin: () => invoke<AuthState>("auth_open_login"),
  authCheckLogin: () => invoke<AuthState>("auth_check_login"),
  authCancelLogin: () => invoke<AuthState>("auth_cancel_login"),
  authSignOut: () => invoke<AuthState>("auth_sign_out"),
  onAuthChanged: (cb: (state: AuthState) => void): Promise<UnlistenFn> =>
    listen<AuthState>("auth://changed", (e) => cb(e.payload)),

  getRecentSearches: () => invoke<string[]>("get_recent_searches"),
  addRecentSearch: (query: string) =>
    invoke<string[]>("add_recent_search", { query }),
  removeRecentSearch: (query: string) =>
    invoke<string[]>("remove_recent_search", { query }),
  clearRecentSearches: () => invoke<void>("clear_recent_searches"),
  recordPlay: (track: Track) => invoke<void>("record_play", { track }),
  getRecentHistory: () => invoke<Track[]>("get_recent_history"),
  clearPlayHistory: () => invoke<void>("clear_play_history"),
  clearLyricsCache: () => invoke<number>("clear_lyrics_cache"),
  getLyrics: (
    query: LyricsQuery,
    sourceOrder?: string[],
    disabledSources?: string[],
    forceRefresh = false,
  ) =>
    invoke<LyricsResult | null>("get_lyrics", {
      query,
      sourceOrder: sourceOrder ?? null,
      disabledSources: disabledSources ?? null,
      forceRefresh,
    }),

  onLibraryChanged: (
    cb: (snap: LibrarySnapshot) => void,
  ): Promise<UnlistenFn> =>
    listen<LibrarySnapshot>("library://changed", (e) => cb(e.payload)),

  playerGetState: () => invoke<PlayerHydration>("player_get_state"),
  playerPlayContext: (
    tracks: Track[],
    startIndex: number,
    sourceTitle: string,
    sourceHref?: string | null,
  ) =>
    invoke<void>("player_play_context", {
      tracks,
      startIndex,
      sourceTitle,
      sourceHref: sourceHref ?? null,
    }),
  playerPlayTrack: (
    track: Track,
    sourceTitle: string,
    sourceHref?: string | null,
  ) =>
    invoke<void>("player_play_track", {
      track,
      sourceTitle,
      sourceHref: sourceHref ?? null,
    }),
  playerEnqueue: (track: Track, playNext: boolean) =>
    invoke<void>("player_enqueue", { track, playNext }),
  playerJump: (index: number) => invoke<void>("player_jump", { index }),
  playerRemoveQueueItem: (index: number) =>
    invoke<void>("player_remove_queue_item", { index }),
  playerTogglePlay: () => invoke<void>("player_toggle_play"),
  playerPause: () => invoke<void>("player_pause"),
  playerResume: () => invoke<void>("player_resume"),
  playerStop: () => invoke<void>("player_stop"),
  playerNext: () => invoke<void>("player_next"),
  playerPrevious: () => invoke<void>("player_previous"),
  playerSeek: (positionMs: number) =>
    invoke<void>("player_seek", { positionMs }),
  playerToggleShuffle: () => invoke<void>("player_toggle_shuffle"),
  playerCycleRepeat: () => invoke<void>("player_cycle_repeat"),
  playerSetAutoplay: (enabled: boolean) =>
    invoke<void>("player_set_autoplay", { enabled }),
  playerSetCrossfade: (ms: number) =>
    invoke<void>("player_set_crossfade", { ms }),
  playerSetShuffleMode: (mode: "balanced" | "random") =>
    invoke<void>("player_set_shuffle_mode", { mode }),
  playerSetKeepQueued: (keep: boolean) =>
    invoke<void>("player_set_keep_queued", { keep }),
  playerSetPlayNextInOrder: (enabled: boolean) =>
    invoke<void>("player_set_play_next_in_order", { enabled }),
  playerReshuffle: () => invoke<void>("player_reshuffle"),
  playerSetSmartShuffleEnabled: (enabled: boolean) =>
    invoke<void>("player_set_smart_shuffle_enabled", { enabled }),
  playerSetSmartShuffleInterval: (interval: number) =>
    invoke<void>("player_set_smart_shuffle_interval", { interval }),
  playerSelectRadioChip: (playlistId: string) =>
    invoke<void>("player_select_radio_chip", { playlistId }),
  windowSetAlwaysOnTop: (onTop: boolean) =>
    invoke<void>("window_set_always_on_top", { onTop }),
  windowSetMaterial: (material: "off" | "mica" | "acrylic", dark: boolean) =>
    invoke<void>("window_set_material", { material, dark }),
  windowToggleMini: () => invoke<boolean>("window_toggle_mini"),
  windowSetMiniMode: (mode: "compact" | "artwork") =>
    invoke<void>("window_set_mini_mode", { mode }),
  windowFocusMain: () => invoke<void>("window_focus_main"),
  playerSetVolume: (volume: number, muted?: boolean, persist?: boolean) =>
    invoke<void>("player_set_volume", { volume, muted, persist }),
  playerToggleMute: () => invoke<void>("player_toggle_mute"),
  playerSetPoToken: (poToken: PoTokenPair | null) =>
    invoke<void>("player_set_po_token", { poToken }),

  ensureVisitorData: () => invoke<string | null>("ensure_visitor_data"),
  fetchBotguardChallenge: () =>
    invoke<Record<string, unknown>>("fetch_botguard_challenge"),
  generateIntegrityToken: (botguardResponse: string) =>
    invoke<IntegrityToken>("generate_integrity_token", { botguardResponse }),

  onPlayerState: (
    cb: (snap: PlayerStateSnapshot) => void,
  ): Promise<UnlistenFn> =>
    listen<PlayerStateSnapshot>("player://state", (e) => cb(e.payload)),
  onPlayerQueue: (cb: (snap: QueueSnapshot) => void): Promise<UnlistenFn> =>
    listen<QueueSnapshot>("player://queue", (e) => cb(e.payload)),

  togetherGetState: () => invoke<RoomView | null>("together_get_state"),
  togetherCreateRoom: (name: string, askToJoin = true) =>
    invoke<RoomView>("together_create_room", { name, askToJoin }),
  togetherJoinRoom: (code: string, name: string) =>
    invoke<RoomView>("together_join_room", { code, name }),
  togetherLeaveRoom: () => invoke<void>("together_leave_room"),
  togetherApprove: (id: string) => invoke<void>("together_approve", { id }),
  togetherReject: (id: string) => invoke<void>("together_reject", { id }),
  togetherRemoveMember: (id: string) =>
    invoke<void>("together_remove_member", { id }),
  togetherSetAskToJoin: (on: boolean) =>
    invoke<void>("together_set_ask_to_join", { on }),
  togetherSetOpen: (on: boolean) => invoke<void>("together_set_open", { on }),
  togetherSendChat: (text: string) =>
    invoke<void>("together_send_chat", { text }),
  onTogetherState: (cb: (view: RoomView | null) => void): Promise<UnlistenFn> =>
    listen<RoomView | null>("together://state", (e) => cb(e.payload)),
  onTogetherNotice: (cb: (text: string) => void): Promise<UnlistenFn> =>
    listen<string>("together://notice", (e) => cb(e.payload)),

  downloadsGetSnapshot: () =>
    invoke<DownloadsSnapshot>("downloads_get_snapshot"),
  downloadsEnqueueTrack: (track: Track) =>
    invoke<DownloadEntry>("downloads_enqueue_track", { track }),
  downloadsEnqueueList: (list: DownloadedList) =>
    invoke<void>("downloads_enqueue_list", { list }),
  downloadsRetryTrack: (videoId: string) =>
    invoke<void>("downloads_retry_track", { videoId }),
  downloadsRemoveTrack: (videoId: string) =>
    invoke<void>("downloads_remove_track", { videoId }),
  downloadsRemoveList: (id: string) =>
    invoke<void>("downloads_remove_list", { id }),
  downloadsGetList: (id: string) =>
    invoke<DownloadedList | null>("downloads_get_list", { id }),
  downloadsUpdateSettings: (settings: DownloadSettings) =>
    invoke<DownloadSettings>("downloads_update_settings", { settings }),
  downloadsRunSmartNow: () => invoke<number>("downloads_run_smart_now"),
  downloadsClearCache: () => invoke<StorageStats>("downloads_clear_cache"),
  downloadsSetDeviceConditions: (
    onWifi: boolean,
    batteryPct: number,
    charging: boolean,
  ) =>
    invoke<void>("downloads_set_device_conditions", {
      onWifi,
      batteryPct,
      charging,
    }),
  onDownloadsChanged: (
    cb: (snap: DownloadsSnapshot) => void,
  ): Promise<UnlistenFn> =>
    listen<DownloadsSnapshot>("downloads://changed", (e) => cb(e.payload)),

  getOfflineBackup: () => invoke<OfflineBackup>("get_offline_backup"),
  localAudioList: () => invoke<Track[]>("local_audio_list"),
  localAudioImport: (paths: string[]) =>
    invoke<Track[]>("local_audio_import", { paths }),
  localAudioRemove: (videoId: string) =>
    invoke<void>("local_audio_remove", { videoId }),

  blendExportCode: (name: string) =>
    invoke<string>("blend_export_code", { name }),
  blendCompute: (myName: string, friendCode: string) =>
    invoke<BlendResult>("blend_compute", { myName, friendCode }),

  djBuildSet: (vibe: DjVibe, excludeIds: string[] = []) =>
    invoke<DjSessionSet>("dj_build_set", { vibe, excludeIds }),

  statsGetReplay: (range: ReplayRange) =>
    invoke<ReplaySummary>("stats_get_replay", { range }),
  statsGetWrapped: (period: WrappedPeriod) =>
    invoke<WrappedSummary>("stats_get_wrapped", { period }),
  statsGetBadges: () => invoke<StatsBadge[]>("stats_get_badges"),

  castGetState: () => invoke<CastSnapshot>("cast_get_state"),
  castScan: () => invoke<CastTarget[]>("cast_scan"),
  castConnect: (target: CastTarget) =>
    invoke<CastSnapshot>("cast_connect", { target }),
  castDisconnect: () => invoke<CastSnapshot>("cast_disconnect"),
  castSetVolume: (level: number) => invoke<void>("cast_set_volume", { level }),
  onCastState: (cb: (snap: CastSnapshot) => void): Promise<UnlistenFn> =>
    listen<CastSnapshot>("cast://state", (e) => cb(e.payload)),

  recognizeAudio: (samples: number[], sampleRate: number) =>
    invoke<RecognizedTrack | null>("recognize_audio", { samples, sampleRate }),
  recognizeHistory: () => invoke<RecognizedTrack[]>("recognize_history"),
  recognizeDeleteHistory: (id: number) =>
    invoke<void>("recognize_delete_history", { id }),
  recognizeClearHistory: () => invoke<void>("recognize_clear_history"),
};

export type DownloadState = "queued" | "downloading" | "done" | "failed";
export type DownloadQuality = "low" | "medium" | "high" | "highest";

export interface DownloadSettings {
  quality: DownloadQuality;
  streamQualityWifi: DownloadQuality;
  streamQualityCellular: DownloadQuality;
  wifiOnly: boolean;
  smartDownloads: boolean;
  smartDownloadLimit: number;
  smartDownloadMinBattery: number;
  smartDownloadMixes: boolean;
  streamDownloadsWhenOnline: boolean;
  exportCompatibleDownloads: boolean;
  saveOpusAsOgg?: boolean;
  songCacheLimitMb: number;
}

export interface OfflineBackupTrack {
  track: Track;
  origin: "download" | "smart" | "cache" | "local" | string;
  bytes: number;
  addedAt: number;
}

export interface OfflineBackup {
  tracks: OfflineBackupTrack[];
  totalBytes: number;
  downloadedCount: number;
  cachedCount: number;
  localCount: number;
  artists: string[];
}

export interface BlendResult {
  myName: string;
  theirName: string;
  matchPercent: number;
  summary: string;
  sharedArtists: string[];
  sharedTracks: Track[];
  tracks: Track[];
}

export type DjVibe =
  "forYou" | "favorites" | "discovery" | "throwback" | "chill";

export interface DjSessionSet {
  vibe: DjVibe;
  title: string;
  commentary: string;
  seedArtists: string[];
  tracks: Track[];
}

export interface DownloadEntry {
  videoId: string;
  state: DownloadState;
  bytesDownloaded: number;
  totalBytes: number | null;
  filePath: string | null;
  exportedPath: string | null;
  mimeType: string | null;
  error: string | null;
  smartDownload: boolean;
  addedAt: number;
  updatedAt: number;
  track: Track;
}

export interface DownloadedList {
  id: string;
  kind: "album" | "playlist" | string;
  title: string;
  subtitle: string;
  thumbnail: string | null;
  meta: string;
  tracks: Track[];
  addedAt: number;
}

export interface StorageStats {
  downloadsBytes: number;
  downloadsCount: number;
  cacheBytes: number;
  cacheCount: number;
}

export interface DownloadsSnapshot {
  entries: DownloadEntry[];
  lists: DownloadedList[];
  settings: DownloadSettings;
  stats: StorageStats;
}

export type ReplayRange = "week" | "month" | "year" | "all";

export interface TopEntry {
  key: string;
  title: string;
  subtitle: string;
  thumbnail: string | null;
  plays: number;
  listenedMs: number;
  minutes: number;
  track: Track | null;
  browseId: string | null;
}

export interface ReplaySummary {
  range: ReplayRange;
  heading: string;
  sinceMs: number;
  minutes: number;
  plays: number;
  songs: number;
  artists: number;
  topSongs: TopEntry[];
  topArtists: TopEntry[];
  topAlbums: TopEntry[];
  topGenres: TopEntry[];
  hours: number[];
  weekdays: number[];
  memberSinceMs: number | null;
}

export type WrappedPeriod =
  | { kind: "year"; year: number }
  | { kind: "rolling12Months" }
  | { kind: "allTime" };

export interface MonthMinutes {
  month: string;
  year: number;
  minutes: number;
}

export interface WrappedSummary {
  period: WrappedPeriod;
  sinceMs: number;
  untilMs: number;
  minutes: number;
  plays: number;
  songs: number;
  artists: number;
  topSongs: TopEntry[];
  topArtists: TopEntry[];
  topAlbum: TopEntry | null;
  hours: number[];
  peakHour: number;
  clock: "night" | "morning" | "day" | "evening";
  clockTitle: string;
  clockLine: string;
  months: MonthMinutes[];
  busiestDayMs: number | null;
  busiestDayMinutes: number;
  streakDays: number;
  onRepeat: TopEntry | null;
  first: TopEntry | null;
}

export type StatsBadge =
  | { kind: "dayStreak"; days: number }
  | { kind: "newArtists"; count: number }
  | { kind: "artistHours"; artist: string; hours: number };

export type CastKind = "chromecast" | "dlna";

export interface CastTarget {
  id: string;
  name: string;
  kind: CastKind;
  host: string;
  port: number;
  model?: string | null;
  transportUrl?: string | null;
  renderingUrl?: string | null;
}

export type RemoteState =
  | "idle"
  | "loading"
  | "buffering"
  | "playing"
  | "paused"
  | "finished"
  | "error"
  | "gone";

export interface RemoteStatus {
  state: RemoteState;
  positionMs: number;
  volume: number;
  mediaId: string | null;
}

export interface CastSnapshot {
  scanning: boolean;
  connecting: boolean;
  devices: CastTarget[];
  active: CastTarget | null;
  status: RemoteStatus;
  error: string | null;
}

export interface RecognizedTrack {
  id?: number | null;
  title: string;
  artist: string;
  album: string | null;
  coverUrl: string | null;
  shazamUrl: string | null;
  videoId?: string | null;
  foundAt: number;
}
