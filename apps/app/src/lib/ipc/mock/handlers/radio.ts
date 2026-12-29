import type { RadioStation, Track } from "$lib/ipc";

const MOCK_STATIONS: RadioStation[] = [
  {
    uuid: "mock-somafm-gs",
    name: "SomaFM Groove Salad",
    streamUrl: "https://ice1.somafm.com/groovesalad-128-mp3",
    favicon: null,
    homepage: "https://somafm.com/groovesalad/",
    tags: ["ambient", "chillout", "downtempo"],
    country: "United States",
    countryCode: "US",
    codec: "MP3",
    bitrate: 128,
    hls: false,
  },
  {
    uuid: "mock-fip-paris",
    name: "FIP Paris",
    streamUrl: "https://icecast.radiofrance.fr/fip-hifi.aac",
    favicon: null,
    homepage: "https://www.radiofrance.fr/fip",
    tags: ["jazz", "eclectic", "world"],
    country: "France",
    countryCode: "FR",
    codec: "AAC",
    bitrate: 192,
    hls: false,
  },
  {
    uuid: "mock-lofi-tokyo",
    name: "Nightride FM",
    streamUrl: "https://stream.nightride.fm/nightride.m4a",
    favicon: null,
    homepage: "https://nightride.fm",
    tags: ["electronic", "synthwave", "lo-fi"],
    country: "Germany",
    countryCode: "DE",
    codec: "AAC",
    bitrate: 160,
    hls: false,
  },
];

const favorites = new Map<string, RadioStation>([
  [MOCK_STATIONS[0]!.uuid, MOCK_STATIONS[0]!],
]);
const recents: RadioStation[] = [MOCK_STATIONS[0]!];

export const handlers = {
  get_song_radio: ({ videoId }: { videoId: string }): Track[] => [
    {
      videoId,
      title: "Seed Track",
      artists: [{ name: "Radio Mix", id: null }],
      album: null,
      durationSec: 210,
      explicit: false,
      thumbnail: null,
      index: 0,
      plays: null,
    },
    {
      videoId: `${videoId}_r1`,
      title: "Up Next in Radio",
      artists: [{ name: "Similar Artist", id: null }],
      album: null,
      durationSec: 195,
      explicit: false,
      thumbnail: null,
      index: 1,
      plays: null,
    },
  ],
  radio_popular: () => MOCK_STATIONS,
  radio_search: ({
    query,
    tag,
    countryCode,
  }: {
    query?: string | null;
    tag?: string | null;
    countryCode?: string | null;
  }) =>
    MOCK_STATIONS.filter((s) => {
      if (query && !s.name.toLowerCase().includes(query.toLowerCase()))
        return false;
      if (tag && !s.tags.some((t) => t.toLowerCase() === tag.toLowerCase()))
        return false;
      if (
        countryCode &&
        s.countryCode?.toUpperCase() !== countryCode.toUpperCase()
      )
        return false;
      return true;
    }),
  radio_favorites: () => Array.from(favorites.values()),
  radio_toggle_favorite: ({ station }: { station: RadioStation }) => {
    if (favorites.has(station.uuid)) {
      favorites.delete(station.uuid);
      return false;
    }
    favorites.set(station.uuid, station);
    return true;
  },
  radio_recents: () => recents,
  radio_add_custom: ({
    name,
    streamUrl,
  }: {
    name: string;
    streamUrl: string;
  }): RadioStation => {
    const station: RadioStation = {
      uuid: `custom-${Date.now().toString(16)}`,
      name: name.trim(),
      streamUrl: streamUrl.trim(),
      favicon: null,
      homepage: null,
      tags: [],
      country: null,
      countryCode: null,
      codec: null,
      bitrate: 0,
      hls: streamUrl.toLowerCase().includes(".m3u8"),
    };
    favorites.set(station.uuid, station);
    return station;
  },
  radio_remove_favorite: ({ uuid }: { uuid: string }) => {
    favorites.delete(uuid);
  },
  play_radio_station: ({ station }: { station: RadioStation }) => {
    const idx = recents.findIndex((r) => r.uuid === station.uuid);
    if (idx >= 0) recents.splice(idx, 1);
    recents.unshift(station);
  },
};
