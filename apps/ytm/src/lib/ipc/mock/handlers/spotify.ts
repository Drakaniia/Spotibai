import type {
  SpotifyAccount,
  SpotifyLibraryItem,
  SpotifyResourceKind,
  SpotifySection,
} from "$lib/ipc";
import { emit } from "../bus";

let account: SpotifyAccount = {
  configured: true,
  profile: null,
  connecting: false,
  error: null,
};
let signInTimer: ReturnType<typeof setTimeout>;

function setAccount(state: Partial<SpotifyAccount>) {
  account = { ...account, ...state };
  emit("spotify://account-changed", account);
  return account;
}

function item(
  kind: SpotifyResourceKind,
  id: string,
  title: string,
  subtitle: string,
): SpotifyLibraryItem {
  return {
    kind,
    id,
    title,
    subtitle,
    url: `https://open.spotify.com/${kind}/${id}`,
  };
}

const track = item(
  "track",
  "0VjIjW4GlUZAMYd2vXMi3b",
  "Blinding Lights",
  "The Weeknd",
);
const secondTrack = item(
  "track",
  "7MXVkk9YMctZqd1Srtv4MB",
  "Starboy",
  "The Weeknd, Daft Punk",
);
const library: Record<SpotifySection, SpotifyLibraryItem[]> = {
  playlists: [
    item("playlist", "37i9dQZF1DX4WYpdgoIcn6", "Late Night", "Preview account"),
  ],
  likedSongs: [track],
  albums: [
    item("album", "4yP0hdKOZPNshxUOjY0cZj", "After Hours", "The Weeknd"),
  ],
  playlistTracks: [track],
  albumTracks: [track],
};

export const handlers = {
  spotify_account: () => account,
  spotify_connect: () => {
    signInTimer = setTimeout(
      () =>
        setAccount({
          connecting: false,
          profile: { display_name: "Preview account" },
        }),
      700,
    );
    return setAccount({ connecting: true });
  },
  spotify_cancel: () => {
    clearTimeout(signInTimer);
    return setAccount({ connecting: false });
  },
  spotify_disconnect: () => setAccount({ profile: null }),
  spotify_library_page: ({
    section,
    offset,
  }: {
    section: SpotifySection;
    offset: number;
  }) => ({
    items: offset === 0 ? library[section] : [secondTrack],
    nextOffset: section === "likedSongs" && offset === 0 ? 1 : null,
  }),
  spotify_open: ({ kind, id }: { kind: SpotifyResourceKind; id: string }) => {
    window.open(
      `https://open.spotify.com/${kind}/${id}`,
      "_blank",
      "noopener,noreferrer",
    );
  },
};
