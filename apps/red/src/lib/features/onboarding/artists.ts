import type { MusicItem, SavedItem, Shelf, Track } from "$lib/ipc";

export const MAX_ARTIST_PICKS = 6;

// Catalog IDs and portraits for a starter grid that can render before search loads.
export const starterArtists: SavedItem[] = [
  [
    "UClYV6hHlupm_S_ObS1W-DYw",
    "The Weeknd",
    "https://lh3.googleusercontent.com/U-SAmNOu4TynE818gLCfKsuHZ0U5YNEtO9mrjSI9WCCKERs98LzrCal5kajBBTQNwdcisoB2Bn-pHp4",
  ],
  [
    "UC0076UMUgEng8HORUw_MYHA",
    "Ariana Grande",
    "https://yt3.googleusercontent.com/DU6Kpr5TYKcW6QHvMnsJau5_8QSuix8LCLtf5UEaziZZdXw8SxvcxJ9YWmVIQuzhg2R-MVHYgjdGCQ",
  ],
  [
    "UCeKDV9JgivrXehVluw5bKFA",
    "SZA",
    "https://lh3.googleusercontent.com/c-ILO8kXxjY6HhqSkoClWPUtPfHYQW6iHr51EiQOaZiUZ7IZr_WwwkyqclAOFyZgLpC3R0dPXuZiRt0",
  ],
  [
    "UCyD3XWRK9ko-izf2nBSFitw",
    "Post Malone",
    "https://lh3.googleusercontent.com/48LfK4z6o-CCEWgHQnQfg0ltcT9tbZSN0qjSh0FSJsJI5GF48j2-pH219ciG1ML-PI80ZGD4Vz6sjg",
  ],
  [
    "UCf_gP4AMRSgAfyzbkeS9k4g",
    "Travis Scott",
    "https://yt3.googleusercontent.com/r9k_FpAswxhQnl_cudiaT2ocWFccR6SzEFXgZ9a12iR5eDPSILlIL2EQewyQ-yYSt1JFyH1pqnoBXxs",
  ],
  [
    "UCKskshF_wMq6fCRsQY60kSg",
    "Miguel",
    "https://lh3.googleusercontent.com/3G-GPXOmE9n0qzVWDMVMfAr1F4jtMdHu58fOO811AqI85tERf8TR3OAJdNu3kzm58aDpnoa4Pl7FChw",
  ],
  [
    "UCYR9erHSNBPjjNswR4FrMaw",
    "ZAYN",
    "https://lh3.googleusercontent.com/8Cizh7XvhtlW0ysf6LdNSfy7CbzZ_5ukXxzfMmcPFjnlnv_GGeMi4ATE_Yva77Hm8lbvC5tg-mulmcM",
  ],
  [
    "UC4CVrwAB1TblttvcZi7-qcw",
    "070 Shake",
    "https://lh3.googleusercontent.com/4bs1VaKH8tOZFuvijTQQx_rRDtSCSdXZYJR2qWuov_EJfPZLw3ZVglpuPmqwAdxVjZhgIW27J5B_ZAbF",
  ],
].map(([id, title, thumbnail]) => ({
  kind: "artist",
  id,
  title,
  subtitle: "Artist",
  thumbnail,
}));

export function artistPicks(items: readonly MusicItem[]): SavedItem[] {
  const artists = new Map<string, SavedItem>();
  for (const { kind, id, title, subtitle, thumbnail } of items) {
    if (kind === "artist" && id && title && !artists.has(id)) {
      artists.set(id, {
        kind,
        id,
        title,
        subtitle: subtitle || "Artist",
        thumbnail,
      });
    }
  }
  return [...artists.values()];
}

export function artistShelf(
  artists: readonly SavedItem[],
  tracksByArtist: readonly Track[][],
): Shelf | null {
  if (!artists.length) return null;
  const tracks = new Map<string, MusicItem>();
  for (let index = 0; index < 3; index++) {
    for (const songs of tracksByArtist) {
      const track = songs[index];
      if (!track || tracks.has(track.videoId)) continue;
      tracks.set(track.videoId, {
        kind: "song",
        id: track.videoId,
        title: track.title,
        subtitle: "",
        artists: track.artists,
        album: track.album,
        thumbnail: track.thumbnail,
        wide: false,
        durationSec: track.durationSec,
        explicit: track.explicit,
      });
    }
  }
  return {
    title: "From your artists",
    strapline: null,
    seeAll: null,
    layout: tracks.size ? "tracks" : "circle",
    items: tracks.size
      ? [...tracks.values()]
      : artists.map(({ id, title, subtitle, thumbnail }) => ({
          kind: "artist",
          id,
          title,
          subtitle,
          thumbnail,
          artists: [],
          album: null,
          wide: false,
          durationSec: null,
          explicit: false,
        })),
  };
}
