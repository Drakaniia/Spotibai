export type Item = {
  id: string;
  type: "track" | "album" | "playlist" | "episode" | "show" | "artist";
  name: string;
  detail: string;
  image?: string;
  owner?: string;
};

export type Account = {
  configured: boolean;
  connecting: boolean;
  profile?: { id: string; display_name?: string; product?: string };
  error?: string;
};
export type Device = {
  id: string;
  name: string;
  is_active: boolean;
  is_restricted: boolean;
};
export type Media = {
  id?: string;
  name?: string;
  type?: string;
  artists?: { name: string }[];
  images?: { url: string }[];
  owner?: { id?: string; display_name?: string };
  album?: Media;
  track?: Media;
  item?: Media;
};
export type ResponseData = Omit<Media, "artists"> & {
  artists?: { items: Media[] };
  items?: Media[];
  tracks?: { items: Media[] };
  albums?: { items: Media[] };
  playlists?: { items: Media[] };
  next?: string;
  limit?: number;
  devices?: Device[];
  queue?: Media[];
  currently_playing?: Media;
  is_playing?: boolean;
};

const supported = ["track", "album", "playlist", "episode", "show", "artist"];
export function normalize(raw?: Media | null): Item | undefined {
  const m = raw?.track ?? raw?.item ?? (raw?.type ? raw : raw?.album);
  if (
    !m?.id ||
    !/^[a-zA-Z0-9]+$/.test(m.id) ||
    !m.type ||
    !supported.includes(m.type)
  )
    return;
  return {
    id: m.id,
    type: m.type as Item["type"],
    name: m.name || "Untitled",
    detail:
      m.artists?.map((a) => a.name).join(", ") ||
      m.owner?.display_name ||
      m.type,
    image: (m.images ?? m.album?.images)?.[0]?.url,
    owner: m.owner?.id,
  };
}

export function parseLink(value: string): Item | undefined {
  const match = value
    .trim()
    .match(
      /^(?:spotify:|https:\/\/open\.spotify\.com\/(?:intl-[a-z]+\/)?)(\w+)[/:]([a-zA-Z0-9]{22})(?:[?#].*)?$/,
    );
  return match
    ? normalize({ type: match[1], id: match[2], name: "Spotify " + match[1] })
    : undefined;
}

export function items(data: ResponseData): Item[] {
  const rows = data.items ??
    data.queue ?? [
      ...(data.tracks?.items ?? []),
      ...(data.albums?.items ?? []),
      ...(data.playlists?.items ?? []),
      ...(data.artists?.items ?? []),
    ];
  return rows.map(normalize).filter((item): item is Item => !!item);
}

export function uri(item: Item) {
  return "spotify:" + item.type + ":" + item.id;
}
export function togglePin(pins: Item[], item: Item) {
  return pins.some((p) => uri(p) === uri(item))
    ? pins.filter((p) => uri(p) !== uri(item))
    : [item, ...pins];
}
