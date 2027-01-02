import {
  callBackend,
  looksLikeUrl,
  musicItemToTrack,
  type MusicItem,
  type PreviewTrack,
  type ResolvedPreview,
  type SearchResponse,
  type ToastLevel,
  type Track,
} from "./downloadsBridge";

export async function lookupAddInput(
  input: string,
): Promise<
  | { kind: "preview"; preview: ResolvedPreview }
  | { kind: "search"; searchResults: SearchResponse }
> {
  if (looksLikeUrl(input)) {
    const preview = await callBackend<ResolvedPreview>(
      "resolve_url",
      { url: input },
      35000,
    );
    return { kind: "preview", preview };
  }
  const searchResults = await callBackend<SearchResponse>(
    "search",
    { query: input },
    25000,
  );
  return { kind: "search", searchResults };
}

export async function fetchCollectionPreview(
  item: MusicItem,
): Promise<ResolvedPreview> {
  const url =
    item.kind === "album"
      ? item.id
      : `https://music.youtube.com/playlist?list=${encodeURIComponent(item.id)}`;
  return callBackend<ResolvedPreview>("resolve_url", { url }, 35000);
}

export async function enqueueSearchSong(
  item: MusicItem,
  onNotify: (message: string, level?: ToastLevel) => void,
): Promise<void> {
  try {
    await callBackend("enqueue_track", { track: musicItemToTrack(item) });
    onNotify(`Queued "${item.title}"`, "ok");
  } catch (err) {
    onNotify(err instanceof Error ? err.message : "Queue failed", "error");
  }
}

export async function enqueuePreviewTrack(
  pt: PreviewTrack,
  onNotify: (message: string, level?: ToastLevel) => void,
): Promise<void> {
  try {
    if (pt.track) {
      await callBackend("enqueue_track", { track: pt.track });
    } else {
      await callBackend("enqueue_spotify_track", {
        key: pt.key,
        title: pt.title,
        artist: pt.artist,
        album: pt.album ?? null,
        durationSec: pt.durationSec ?? null,
        thumbnail: pt.thumbnail ?? null,
      });
    }
    onNotify(`Queued "${pt.title}"`, "ok");
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Could not match track",
      "error",
    );
  }
}

export async function enqueueSelectedPreview(
  preview: ResolvedPreview,
  selectedKeys: Set<string>,
  onNotify: (message: string, level?: ToastLevel) => void,
): Promise<boolean> {
  const chosen = preview.tracks.filter((t) => selectedKeys.has(t.key));
  if (chosen.length === 0) return false;
  const ytTracks = chosen.filter((t) => !!t.track).map((t) => t.track as Track);
  const spTracks = chosen
    .filter((t) => !t.track)
    .map((t) => ({
      key: t.key,
      title: t.title,
      artist: t.artist,
      album: t.album ?? null,
      durationSec: t.durationSec ?? null,
      thumbnail: t.thumbnail ?? null,
    }));
  const list =
    preview.kind !== "track"
      ? {
          id: `${preview.source}:${preview.kind}:${preview.id}`,
          kind: preview.kind,
          title: preview.title,
          subtitle: preview.subtitle,
          thumbnail: preview.thumbnail ?? null,
          meta: `${chosen.length} tracks`,
        }
      : undefined;
  try {
    await callBackend("enqueue_batch", {
      list,
      tracks: ytTracks,
      spotifyTracks: spTracks,
    });
    onNotify(
      spTracks.length > 0
        ? `Matching and queueing ${chosen.length} track${chosen.length === 1 ? "" : "s"}`
        : `Queued ${ytTracks.length} track${ytTracks.length === 1 ? "" : "s"}`,
      "ok",
    );
    return true;
  } catch (err) {
    onNotify(
      err instanceof Error ? err.message : "Batch enqueue failed",
      "error",
    );
    return false;
  }
}
