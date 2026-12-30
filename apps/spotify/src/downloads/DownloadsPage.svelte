<script lang="ts">
  import { FolderOpen, Play, SlidersHorizontal, X } from "@lucide/svelte";
  import { onMount } from "svelte";
  import DownloadsAddTab from "./DownloadsAddTab.svelte";
  import DownloadsLibraryTab from "./DownloadsLibraryTab.svelte";
  import DownloadsMiniPlayer from "./DownloadsMiniPlayer.svelte";
  import DownloadsQueueTab from "./DownloadsQueueTab.svelte";
  import DownloadsSettings from "./DownloadsSettings.svelte";
  import {
    callBackend,
    formatArtists,
    formatBytes,
    localAudioUrl,
    looksLikeUrl,
    musicItemToTrack,
    type DownloadEntry,
    type DownloadQuality,
    type DownloadsSnapshot,
    type MusicItem,
    type PreviewTrack,
    type ResolvedPreview,
    type SearchResponse,
    type ToastLevel,
    type Track,
  } from "./downloadsBridge";

  interface Props {
    snapshot: DownloadsSnapshot | null;
    toast: { message: string; level: ToastLevel } | null;
    onClose: () => void;
    onNotify: (message: string, level?: ToastLevel) => void;
    onSnapshotUpdate: (snap: DownloadsSnapshot) => void;
  }

  let { snapshot, toast, onClose, onNotify, onSnapshotUpdate }: Props = $props();

  type TabId = "library" | "queue" | "add";
  type SortKey = "recent" | "title" | "artist" | "size" | "duration";

  let activeTab = $state<TabId>("library");
  let libraryQuery = $state("");
  let sortBy = $state<SortKey>("recent");

  // Search / URL Resolver state
  let addInput = $state("");
  let isResolving = $state(false);
  let addError = $state<string | null>(null);
  let preview = $state<ResolvedPreview | null>(null);
  let selectedKeys = $state<Set<string>>(new Set());
  let searchResults = $state<SearchResponse | null>(null);
  let busyIds = $state<Set<string>>(new Set());

  // Local audio player state
  let audioEl = $state<HTMLAudioElement | null>(null);
  let playingEntry = $state<DownloadEntry | null>(null);
  let isPlaying = $state(false);
  let currentTime = $state(0);
  let duration = $state(0);
  let volume = $state(0.9);
  let showSettings = $state(false);

  const entries = $derived(snapshot?.entries ?? []);
  const lists = $derived(snapshot?.lists ?? []);
  const doneEntries = $derived(entries.filter((e) => e.state === "done"));
  const queueEntries = $derived(
    entries
      .filter((e) => e.state !== "done")
      .sort((a, b) => {
        const rank = { downloading: 0, queued: 1, failed: 2, done: 3 } as const;
        return rank[a.state] - rank[b.state] || a.addedAt - b.addedAt;
      }),
  );
  const activeCount = $derived(
    entries.filter((e) => e.state === "downloading" || e.state === "queued").length +
      (snapshot?.matchingCount ?? 0),
  );
  const failedCount = $derived(entries.filter((e) => e.state === "failed").length);
  const entryById = $derived.by(() => {
    const map = new Map<string, DownloadEntry>();
    for (const e of entries) map.set(e.videoId, e);
    return map;
  });

  const filteredLibrary = $derived.by(() => {
    const q = libraryQuery.trim().toLowerCase();
    const filtered = q
      ? doneEntries.filter((e) => {
          const hay = `${e.track.title} ${formatArtists(e.track.artists)} ${e.track.album?.name ?? ""}`.toLowerCase();
          return hay.includes(q);
        })
      : [...doneEntries];
    filtered.sort((a, b) => {
      switch (sortBy) {
        case "title":
          return a.track.title.localeCompare(b.track.title);
        case "artist":
          return formatArtists(a.track.artists).localeCompare(formatArtists(b.track.artists));
        case "size":
          return b.bytesDownloaded - a.bytesDownloaded;
        case "duration":
          return (b.track.durationSec ?? 0) - (a.track.durationSec ?? 0);
        default:
          return b.updatedAt - a.updatedAt;
      }
    });
    return filtered;
  });

  const allPreviewSelected = $derived(
    !!preview && preview.tracks.length > 0 && selectedKeys.size === preview.tracks.length,
  );

  onMount(() => {
    const onPlay = (e: Event) => {
      const media = e.target;
      if (playingEntry && media instanceof HTMLMediaElement && media !== audioEl && !media.muted) {
        stopPlayer();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (showSettings) showSettings = false;
        else onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    document.addEventListener("play", onPlay, true);
    return () => {
      window.removeEventListener("keydown", onKey);
      document.removeEventListener("play", onPlay, true);
    };
  });

  function pauseSpotifyMedia(): void {
    for (const el of document.querySelectorAll<HTMLMediaElement>("audio, video")) {
      if (el !== audioEl && !el.paused) {
        try {
          el.pause();
        } catch {}
      }
    }
  }

  function playEntry(entry: DownloadEntry): void {
    if (entry.state !== "done") return;
    if (playingEntry?.videoId === entry.videoId && audioEl) {
      if (audioEl.paused) {
        pauseSpotifyMedia();
        audioEl.play().catch(() => onNotify("Could not play audio file", "error"));
      } else {
        audioEl.pause();
      }
      return;
    }
    pauseSpotifyMedia();
    playingEntry = entry;
    currentTime = 0;
    duration = entry.track.durationSec ?? 0;
    requestAnimationFrame(() => {
      if (!audioEl || playingEntry?.videoId !== entry.videoId) return;
      audioEl.src = localAudioUrl(entry.videoId);
      audioEl.volume = volume;
      audioEl.play().catch(() => onNotify("Could not play audio file", "error"));
    });
  }

  function playAll(): void {
    const first = filteredLibrary[0] ?? doneEntries[0];
    if (first) playEntry(first);
  }

  function playAdjacent(delta: number): void {
    if (!playingEntry || filteredLibrary.length === 0) return;
    const idx = filteredLibrary.findIndex((e) => e.videoId === playingEntry?.videoId);
    const nextIdx = idx < 0 ? 0 : (idx + delta + filteredLibrary.length) % filteredLibrary.length;
    playEntry(filteredLibrary[nextIdx]);
  }

  function playList(tracks: Track[]): void {
    for (const t of tracks) {
      const entry = entryById.get(t.videoId);
      if (entry?.state === "done") {
        playEntry(entry);
        return;
      }
    }
    onNotify("No downloaded tracks in this list yet", "warn");
  }

  function stopPlayer(): void {
    if (audioEl) {
      audioEl.pause();
      audioEl.removeAttribute("src");
    }
    playingEntry = null;
    isPlaying = false;
    currentTime = 0;
    duration = 0;
  }

  async function runAddLookup(rawOverride?: string): Promise<void> {
    const input = (rawOverride ?? addInput).trim();
    if (!input || isResolving) return;
    isResolving = true;
    addError = null;
    try {
      if (looksLikeUrl(input)) {
        searchResults = null;
        const resolved = await callBackend<ResolvedPreview>("resolve_url", { url: input }, 35000);
        preview = resolved;
        selectedKeys = new Set(resolved.tracks.map((t) => t.key));
      } else {
        preview = null;
        selectedKeys = new Set();
        const res = await callBackend<SearchResponse>("search", { query: input }, 25000);
        searchResults = res;
      }
    } catch (err) {
      addError = err instanceof Error ? err.message : "Lookup failed";
    } finally {
      isResolving = false;
    }
  }

  function togglePreviewKey(key: string): void {
    const next = new Set(selectedKeys);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    selectedKeys = next;
  }

  function toggleAllPreview(): void {
    if (!preview) return;
    selectedKeys = allPreviewSelected ? new Set() : new Set(preview.tracks.map((t) => t.key));
  }

  async function openCollectionPreview(item: MusicItem): Promise<void> {
    isResolving = true;
    addError = null;
    try {
      const url =
        item.kind === "album"
          ? item.id
          : `https://music.youtube.com/playlist?list=${encodeURIComponent(item.id)}`;
      const resolved = await callBackend<ResolvedPreview>("resolve_url", { url }, 35000);
      preview = resolved;
      selectedKeys = new Set(resolved.tracks.map((t) => t.key));
    } catch (err) {
      addError = err instanceof Error ? err.message : "Could not load collection";
    } finally {
      isResolving = false;
    }
  }

  async function downloadSearchSong(item: MusicItem): Promise<void> {
    busyIds = new Set(busyIds).add(item.id);
    try {
      await callBackend("enqueue_track", { track: musicItemToTrack(item) });
      onNotify(`Queued "${item.title}"`, "ok");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Queue failed", "error");
    } finally {
      const next = new Set(busyIds);
      next.delete(item.id);
      busyIds = next;
    }
  }

  async function downloadPreviewTrack(pt: PreviewTrack): Promise<void> {
    busyIds = new Set(busyIds).add(pt.key);
    try {
      if (pt.track) {
        await callBackend("enqueue_track", { track: pt.track });
      } else {
        await callBackend("enqueue_spotify_track", {
          title: pt.title,
          artist: pt.artist,
          album: pt.album ?? null,
          durationSec: pt.durationSec ?? null,
          thumbnail: pt.thumbnail ?? null,
        });
      }
      onNotify(`Queued "${pt.title}"`, "ok");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Could not match track", "error");
    } finally {
      const next = new Set(busyIds);
      next.delete(pt.key);
      busyIds = next;
    }
  }

  async function downloadSelectedPreview(): Promise<void> {
    if (!preview) return;
    const chosen = preview.tracks.filter((t) => selectedKeys.has(t.key));
    if (chosen.length === 0) return;
    const ytTracks = chosen.filter((t) => !!t.track).map((t) => t.track as Track);
    const spTracks = chosen
      .filter((t) => !t.track)
      .map((t) => ({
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
      activeTab = "queue";
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Batch enqueue failed", "error");
    }
  }

  async function removeEntry(videoId: string): Promise<void> {
    if (playingEntry?.videoId === videoId) stopPlayer();
    try {
      const snap = await callBackend<DownloadsSnapshot>("cancel_or_remove", { videoId });
      onSnapshotUpdate(snap);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Remove failed", "error");
    }
  }

  async function retryEntry(videoId: string): Promise<void> {
    try {
      const snap = await callBackend<DownloadsSnapshot>("retry", { videoId });
      onSnapshotUpdate(snap);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Retry failed", "error");
    }
  }

  async function retryFailed(): Promise<void> {
    try {
      const res = await callBackend<{ retried: number }>("retry_failed");
      onNotify(res.retried > 0 ? `Retrying ${res.retried} tracks` : "No failed downloads", "ok");
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Retry failed", "error");
    }
  }

  async function removeList(id: string): Promise<void> {
    try {
      const snap = await callBackend<DownloadsSnapshot>("remove_list", { id });
      onSnapshotUpdate(snap);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Remove list failed", "error");
    }
  }

  async function updateSettings(patch: {
    quality?: DownloadQuality;
    saveOpusAsOgg?: boolean;
    concurrency?: number;
  }): Promise<void> {
    try {
      const snap = await callBackend<DownloadsSnapshot>("update_settings", patch);
      onSnapshotUpdate(snap);
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Failed to save settings", "error");
    }
  }

  async function openFolder(videoId?: string): Promise<void> {
    try {
      const res = await callBackend<{ opened: boolean; path: string }>("open_folder", {
        videoId: videoId ?? null,
      });
      if (!res.opened) {
        onNotify(`Saved in: ${res.path}`, "ok");
      }
    } catch (err) {
      onNotify(err instanceof Error ? err.message : "Could not open folder", "error");
    }
  }

  function progressPct(entry: DownloadEntry): number {
    if (entry.state === "done") return 100;
    if (!entry.totalBytes || entry.totalBytes <= 0) return 0;
    return Math.min(100, Math.round((entry.bytesDownloaded / entry.totalBytes) * 100));
  }
</script>

<div class="dl-shell" tabindex="-1" role="dialog" aria-label="Downloads">
  <audio
    bind:this={audioEl}
    onplay={() => (isPlaying = true)}
    onpause={() => (isPlaying = false)}
    ontimeupdate={() => {
      if (audioEl) currentTime = audioEl.currentTime;
    }}
    onloadedmetadata={() => {
      if (audioEl && Number.isFinite(audioEl.duration)) duration = audioEl.duration;
    }}
    onended={() => playAdjacent(1)}
  ></audio>

  <div class="dl-scroll">
    <header class="dl-hero">
      <div class="dl-top">
        <div class="dl-title">
          <h1>Downloads</h1>
          <p class="dl-meta">
            {doneEntries.length} {doneEntries.length === 1 ? "song" : "songs"} · {formatBytes(snapshot?.stats.downloadsBytes ?? 0)}
            {#if activeCount > 0}
              <span> · {activeCount} active</span>
            {/if}
          </p>
        </div>
        <div class="dl-actions">
          {#if doneEntries.length > 0}
            <button type="button" class="play-hero-btn" aria-label="Play downloaded tracks" title="Play downloads" onclick={playAll}>
              <Play size={17} fill="currentColor" />
            </button>
          {/if}
          {#if snapshot?.platform === "desktop"}
            <button type="button" class="icon-btn" aria-label="Open folder" title="Open folder" onclick={() => openFolder()}>
              <FolderOpen />
            </button>
          {/if}
          <button type="button" class="icon-btn" aria-label="Download settings" title="Download settings" aria-expanded={showSettings} onclick={() => (showSettings = !showSettings)}>
            <SlidersHorizontal />
          </button>
          <button type="button" class="icon-btn" aria-label="Close Downloads" title="Close (Esc)" onclick={onClose}>
            <X />
          </button>
        </div>
      </div>

      {#if showSettings && snapshot}
        <DownloadsSettings {snapshot} onUpdate={updateSettings} />
      {/if}

      <div class="dl-tabs" role="tablist" aria-label="Downloads views">
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "library"}
          class="tab-pill"
          class:active={activeTab === "library"}
          onclick={() => (activeTab = "library")}
        >
          Library <span class="tab-count">{doneEntries.length}</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "queue"}
          class="tab-pill"
          class:active={activeTab === "queue"}
          onclick={() => (activeTab = "queue")}
        >
          Queue
          {#if queueEntries.length + (snapshot?.matchingCount ?? 0) > 0}
            <span class="tab-count active-badge">
              {queueEntries.length + (snapshot?.matchingCount ?? 0)}
            </span>
          {/if}
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={activeTab === "add"}
          class="tab-pill"
          class:active={activeTab === "add"}
          onclick={() => (activeTab = "add")}
        >
          Add music
        </button>
      </div>
    </header>

    <main class="dl-body">
      {#if activeTab === "library"}
        <DownloadsLibraryTab
          {lists}
          {doneEntries}
          {filteredLibrary}
          {playingEntry}
          {isPlaying}
          platform={snapshot?.platform}
          bind:libraryQuery
          bind:sortBy
          onPlayEntry={playEntry}
          onPlayList={playList}
          onRemoveList={removeList}
          onRemoveEntry={removeEntry}
          onOpenFolder={openFolder}
          onFindMusic={() => (activeTab = "add")}
        />
      {:else if activeTab === "queue"}
        <DownloadsQueueTab
          {entries}
          {queueEntries}
          {failedCount}
          matchingCount={snapshot?.matchingCount ?? 0}
          onRetryFailed={retryFailed}
          onRetryEntry={retryEntry}
          onRemoveEntry={removeEntry}
          onGoToAdd={() => (activeTab = "add")}
          {progressPct}
        />
      {:else}
        <DownloadsAddTab
          bind:addInput
          {isResolving}
          {addError}
          {preview}
          {selectedKeys}
          {allPreviewSelected}
          {searchResults}
          {busyIds}
          {entryById}
          onSubmit={runAddLookup}
          onClearPreview={() => (preview = null)}
          onToggleAllPreview={toggleAllPreview}
          onTogglePreviewKey={togglePreviewKey}
          onDownloadSelectedPreview={downloadSelectedPreview}
          onDownloadPreviewTrack={downloadPreviewTrack}
          onDownloadSearchSong={downloadSearchSong}
          onOpenCollectionPreview={openCollectionPreview}
          onPlayEntry={playEntry}
        />
      {/if}
    </main>
  </div>

  {#if toast}
    <div class={`dl-toast ${toast.level}`} role="status">{toast.message}</div>
  {/if}

  {#if playingEntry}
    <DownloadsMiniPlayer
      {playingEntry}
      {isPlaying}
      {currentTime}
      {duration}
      {volume}
      onPlayToggle={playEntry}
      onPrev={() => playAdjacent(-1)}
      onNext={() => playAdjacent(1)}
      onSeek={(val) => {
        currentTime = val;
        if (audioEl) audioEl.currentTime = val;
      }}
      onVolumeChange={(val) => {
        volume = val;
        if (audioEl) audioEl.volume = val;
      }}
      onStop={stopPlayer}
    />
  {/if}
</div>
