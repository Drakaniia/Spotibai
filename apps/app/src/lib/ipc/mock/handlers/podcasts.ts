import type {
  EpisodeProgress,
  PodcastEpisode,
  PodcastHome,
  PodcastShow,
  PodcastShowPage,
} from "$lib/ipc";

const MOCK_SHOWS: PodcastShow[] = [
  {
    browseId: "MPSP_mock_syntax",
    title: "Syntax",
    author: "Wes Bos & Scott Tolinski",
    thumbnailUrl: null,
    description: "Tasty web development treats.",
  },
  {
    browseId: "MPSP_mock_rustacean",
    title: "Rustacean Station",
    author: "Rust Community",
    thumbnailUrl: null,
    description:
      "A community project for creating podcast content for the Rust programming language.",
  },
];

const MOCK_EPISODES: PodcastEpisode[] = [
  {
    videoId: "mock_ep_101",
    title: "Svelte 5 Runes in Production",
    showTitle: "Syntax",
    showBrowseId: "MPSP_mock_syntax",
    thumbnailUrl: null,
    description: "Deep dive into Svelte 5 signals and migration stories.",
    published: "2d ago",
    durationText: "48 min",
    playedPercent: 25,
  },
  {
    videoId: "mock_ep_102",
    title: "Async Rust Without Tears",
    showTitle: "Rustacean Station",
    showBrowseId: "MPSP_mock_rustacean",
    thumbnailUrl: null,
    description: "Patterns for tokio services and desktop apps.",
    published: "5d ago",
    durationText: "1 hr 4 min",
    playedPercent: 0,
  },
];

const subscribed = new Map<string, PodcastShow>([
  [MOCK_SHOWS[0]!.browseId, MOCK_SHOWS[0]!],
]);
const progress = new Map<string, EpisodeProgress>([
  [
    MOCK_EPISODES[0]!.videoId,
    {
      episode: MOCK_EPISODES[0]!,
      positionMs: 720_000,
      durationMs: 2_880_000,
      updatedAt: Date.now() - 60_000,
      finished: false,
      fraction: 0.25,
    },
  ],
]);

export const handlers = {
  get_podcast_home: (): PodcastHome => ({
    popular: MOCK_EPISODES,
    shows: MOCK_SHOWS,
    more: [{ topic: "Technology", shows: MOCK_SHOWS }],
  }),
  search_podcast_shows: ({ query }: { query: string }): PodcastShow[] => {
    const q = query.trim().toLowerCase();
    return MOCK_SHOWS.filter(
      (s) =>
        s.title.toLowerCase().includes(q) || s.author.toLowerCase().includes(q),
    );
  },
  search_podcast_episodes: ({ query }: { query: string }): PodcastEpisode[] => {
    const q = query.trim().toLowerCase();
    return MOCK_EPISODES.filter(
      (e) =>
        e.title.toLowerCase().includes(q) ||
        e.showTitle.toLowerCase().includes(q),
    );
  },
  get_podcast_show: ({ browseId }: { browseId: string }): PodcastShowPage => {
    const show = MOCK_SHOWS.find((s) => s.browseId === browseId) ?? {
      browseId,
      title: "Podcast Show",
      author: "Unknown",
      thumbnailUrl: null,
      description: null,
    };
    return {
      show,
      episodes: MOCK_EPISODES.filter(
        (e) => !e.showBrowseId || e.showBrowseId === browseId,
      ),
      continuation: null,
    };
  },
  get_podcast_more_episodes: () => ({ episodes: [], continuation: null }),
  get_podcast_latest_episodes: () => MOCK_EPISODES,
  list_subscribed_podcasts: () => Array.from(subscribed.values()),
  is_podcast_subscribed: ({ browseId }: { browseId: string }) =>
    subscribed.has(browseId),
  toggle_podcast_subscription: ({ show }: { show: PodcastShow }) => {
    if (subscribed.has(show.browseId)) {
      subscribed.delete(show.browseId);
      return false;
    }
    subscribed.set(show.browseId, show);
    return true;
  },
  list_podcast_progress: () => Array.from(progress.values()),
  play_podcast_episode: ({ episode }: { episode: PodcastEpisode }) => {
    if (!progress.has(episode.videoId)) {
      progress.set(episode.videoId, {
        episode,
        positionMs: 45_000,
        durationMs: 1_800_000,
        updatedAt: Date.now(),
        finished: false,
        fraction: 0.025,
      });
    }
  },
};
