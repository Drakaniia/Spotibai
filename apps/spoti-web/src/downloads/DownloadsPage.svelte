<script lang="ts">
  import { FolderOpen, Pause, Play, SlidersHorizontal, X } from "@lucide/svelte";
  import { onMount } from "svelte";
  import DownloadsAddTab from "./DownloadsAddTab.svelte";
  import DownloadsLibraryTab from "./DownloadsLibraryTab.svelte";
  import DownloadsMiniPlayer from "./DownloadsMiniPlayer.svelte";
  import DownloadsQueueTab from "./DownloadsQueueTab.svelte";
  import DownloadsSettings from "./DownloadsSettings.svelte";
  import {
    enqueuePreviewTrack,
    enqueueSearchSong,
    enqueueSelectedPreview,
    fetchCollectionPreview,
    lookupAddInput,
  } from "./downloadsAddActions";
  import {
    cancelAllActive,
    clearAllCompleted,
    clearAllFailed,
    clearAudioCache,
    openDownloadsFolder,
    progressPct,
    removeManyEntries,
    removeSavedList,
    removeSingleEntry,
    retryAllFailed,
    retryManyEntries,
    retrySingleEntry,
    saveDownloadSettings,
    setQueuePaused,
    updateDownloadsDir,
  } from "./downloadsQueueActions";
  import {
    formatArtists,
    formatBytes,
    localAudioUrl,
    type DownloadEntry,
    type DownloadedList,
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
  type RepeatMode = "off" | "all" | "one";

  let activeTab = $state<TabId>("library");
  let libraryQuery = $state("");
  let sortBy = $state<SortKey>("recent");

  let addInput = $state("");
  let isResolving = $state(false);
  let addError = $state<string | null>(null);
  let preview = $state<ResolvedPreview | null>(null);
  let selectedKeys = $state<Set<string>>(new Set());
  let searchResults = $state<SearchResponse | null>(null);
  let busyIds = $state<Set<string>>(new Set());

  let audioEl = $state<HTMLAudioElement | null>(null);
  let playingEntry = $state<DownloadEntry | null>(null);
  let playQueue = $state<DownloadEntry[] | null>(null);
  let isPlaying = $state(false);
  let currentTime = $state(0);
  let duration = $state(0);
  let volume = $state(0.9);
  let shuffle = $state(false);
  let repeatMode = $state<RepeatMode>("off");
  let showSettings = $state(false);

  let confirmState = $state<{
    title: string;
    message: string;
    confirmLabel: string;
    action: () => Promise<void>;
  } | null>(null);
  let libraryTabRef = $state<{ clearSelection: () => void } | null>(null);
  let queueTabRef = $state<{ clearSelection: () => void } | null>(null);

  const paused = $derived(!!snapshot?.paused);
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
      ? doneEntries.filter((e) =>
          `${e.track.title} ${formatArtists(e.track.artists)} ${e.track.album?.name ?? ""}`
            .toLowerCase()
            .includes(q),
        )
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
        if (confirmState) confirmState = null;
        else if (showSettings) showSettings = false;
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
    playQueue = null;
    const first = filteredLibrary[0] ?? doneEntries[0];
    if (first) playEntry(first);
  }

  function playEntries(list: DownloadEntry[]): void {
    if (list.length === 0) return;
    playQueue = list;
    playEntry(list[0]);
  }

  function playAdjacent(delta: number, fromEnded = false): void {
    const pool = playQueue && playQueue.length > 0 ? playQueue : filteredLibrary;
    if (!playingEntry || pool.length === 0) return;
    if (fromEnded && repeatMode === "one") {
      if (audioEl) {
        audioEl.currentTime = 0;
        audioEl.play().catch(() => {});
      }
      return;
    }
    const idx = pool.findIndex((e) => e.videoId === playingEntry?.videoId);
    if (shuffle && pool.length > 1) {
      let nextIdx = idx;
      while (nextIdx === idx) nextIdx = Math.floor(Math.random() * pool.length);
      playEntry(pool[nextIdx]);
      return;
    }
    if (fromEnded && repeatMode === "off" && idx === pool.length - 1 && delta > 0) {
      isPlaying = false;
      return;
    }
    const nextIdx = idx < 0 ? 0 : (idx + delta + pool.length) % pool.length;
    playEntry(pool[nextIdx]);
  }

  function cycleRepeat(): void {
    repeatMode = repeatMode === "off" ? "all" : repeatMode === "all" ? "one" : "off";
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
      const result = await lookupAddInput(input);
      if (result.kind === "preview") {
        searchResults = null;
        preview = result.preview;
        selectedKeys = new Set(result.preview.tracks.map((t) => t.key));
      } else {
        preview = null;
        selectedKeys = new Set();
        searchResults = result.searchResults;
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
      const resolved = await fetchCollectionPreview(item);
      preview = resolved;
      selectedKeys = new Set(resolved.tracks.map((t) => t.key));
    } catch (err) {
      addError = err instanceof Error ? err.message : "Could not load collection";
    } finally {
      isResolving = false;
    }
  }

  async function withBusy(id: string, task: () => Promise<void>): Promise<void> {
    busyIds = new Set(busyIds).add(id);
    try {
      await task();
    } finally {
      const next = new Set(busyIds);
      next.delete(id);
      busyIds = next;
    }
  }

  function downloadSearchSong(item: MusicItem): Promise<void> {
    return withBusy(item.id, () => enqueueSearchSong(item, onNotify));
  }

  function downloadPreviewTrack(pt: PreviewTrack): Promise<void> {
    return withBusy(pt.key, () => enqueuePreviewTrack(pt, onNotify));
  }

  async function downloadSelectedPreview(): Promise<void> {
    if (!preview) return;
    const queued = await enqueueSelectedPreview(preview, selectedKeys, onNotify);
    if (queued) activeTab = "queue";
  }

  function askConfirm(
    title: string,
    message: string,
    confirmLabel: string,
    action: () => Promise<void>,
  ): void {
    confirmState = { title, message, confirmLabel, action };
  }

  function confirmRemoveEntry(entry: DownloadEntry): void {
    const isSaved = entry.state === "done";
    askConfirm(
      isSaved ? "Delete download?" : entry.state === "failed" ? "Remove failed item?" : "Cancel download?",
      isSaved
        ? `Delete "${entry.track.title}" from offline storage?`
        : `Remove "${entry.track.title}" from the queue?`,
      isSaved ? "Delete" : "Remove",
      async () => {
        if (playingEntry?.videoId === entry.videoId) stopPlayer();
        await removeSingleEntry(entry.videoId, onSnapshotUpdate, onNotify);
      },
    );
  }

  function confirmRemoveMany(videoIds: string[], source: "library" | "queue"): void {
    if (videoIds.length === 0) return;
    const count = videoIds.length;
    askConfirm(
      source === "library" ? `Delete ${count} downloads?` : `Remove ${count} queue items?`,
      source === "library"
        ? `This permanently deletes ${count} downloaded ${count === 1 ? "song" : "songs"} from offline storage.`
        : `This cancels or removes ${count} ${count === 1 ? "item" : "items"} from the queue.`,
      source === "library" ? "Delete all" : "Remove all",
      async () => {
        if (playingEntry && videoIds.includes(playingEntry.videoId)) stopPlayer();
        await removeManyEntries(videoIds, onSnapshotUpdate, onNotify, () => {
          if (source === "library") libraryTabRef?.clearSelection();
          else queueTabRef?.clearSelection();
        });
      },
    );
  }

  function confirmRemoveList(list: DownloadedList): void {
    askConfirm(
      "Remove saved collection?",
      `Remove "${list.title}"? Tracks not used by other collections will also be deleted.`,
      "Remove",
      () => removeSavedList(list.id, onSnapshotUpdate, onNotify),
    );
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
    onended={() => playAdjacent(1, true)}
  ></audio>

  <div class="dl-scroll">
    <header class="dl-hero">
      <div class="dl-top">
        <div class="dl-title">
          <h1>Downloads</h1>
          <p class="dl-meta">
            {doneEntries.length} {doneEntries.length === 1 ? "song" : "songs"} · {formatBytes(snapshot?.stats.downloadsBytes ?? 0)}
            {#if activeCount > 0}
              <span> · {activeCount} {paused ? "paused" : "active"}</span>
            {:else if paused}
              <span> · paused</span>
            {/if}
          </p>
        </div>
        <div class="dl-actions">
          {#if activeCount > 0 || paused}
            <button
              type="button"
              class="icon-btn"
              class:active-pause={paused}
              aria-label={paused ? "Resume all downloads" : "Pause all downloads"}
              title={paused ? "Resume all downloads" : "Pause all downloads"}
              onclick={() => setQueuePaused(!paused, onSnapshotUpdate, onNotify)}
            >
              {#if paused}
                <Play size={16} fill="currentColor" />
              {:else}
                <Pause size={16} fill="currentColor" />
              {/if}
            </button>
          {/if}
          {#if doneEntries.length > 0}
            <button type="button" class="play-hero-btn" aria-label="Play downloaded tracks" title="Play downloads" onclick={playAll}>
              <Play size={17} fill="currentColor" />
            </button>
          {/if}
          {#if snapshot?.platform === "desktop"}
            <button type="button" class="icon-btn" aria-label="Open folder" title="Open folder" onclick={() => openDownloadsFolder(undefined, onNotify)}>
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
        <DownloadsSettings
          {snapshot}
          onUpdate={(patch) => saveDownloadSettings(patch, onSnapshotUpdate, onNotify)}
          onClearCache={() => clearAudioCache(onSnapshotUpdate, onNotify)}
          onSetDownloadsDir={(path) => updateDownloadsDir(path, onSnapshotUpdate, onNotify)}
        />
      {/if}

      <div class="dl-tabs" role="tablist" aria-label="Downloads views">
        <button type="button" role="tab" aria-selected={activeTab === "library"} class="tab-pill" class:active={activeTab === "library"} onclick={() => (activeTab = "library")}>
          Library <span class="tab-count">{doneEntries.length}</span>
        </button>
        <button type="button" role="tab" aria-selected={activeTab === "queue"} class="tab-pill" class:active={activeTab === "queue"} onclick={() => (activeTab = "queue")}>
          Queue
          {#if queueEntries.length + (snapshot?.matchingCount ?? 0) > 0}
            <span class="tab-count active-badge">
              {queueEntries.length + (snapshot?.matchingCount ?? 0)}
            </span>
          {/if}
        </button>
        <button type="button" role="tab" aria-selected={activeTab === "add"} class="tab-pill" class:active={activeTab === "add"} onclick={() => (activeTab = "add")}>
          Add music
        </button>
      </div>
    </header>

    <main class="dl-body">
      {#if activeTab === "library"}
        <DownloadsLibraryTab
          bind:this={libraryTabRef}
          {lists}
          {doneEntries}
          {filteredLibrary}
          {entryById}
          {playingEntry}
          {isPlaying}
          platform={snapshot?.platform}
          bind:libraryQuery
          bind:sortBy
          onPlayEntry={playEntry}
          onPlayEntries={playEntries}
          onPlayList={playList}
          onRemoveList={confirmRemoveList}
          onRemoveEntry={confirmRemoveEntry}
          onRemoveMany={(ids) => confirmRemoveMany(ids, "library")}
          onOpenFolder={(videoId) => openDownloadsFolder(videoId, onNotify)}
          onFindMusic={() => (activeTab = "add")}
        />
      {:else if activeTab === "queue"}
        <DownloadsQueueTab
          bind:this={queueTabRef}
          {entries}
          {queueEntries}
          {failedCount}
          doneCount={doneEntries.length}
          matchingCount={snapshot?.matchingCount ?? 0}
          {paused}
          onTogglePaused={() => setQueuePaused(!paused, onSnapshotUpdate, onNotify)}
          onRetryFailed={() => retryAllFailed(onNotify)}
          onClearFailed={() =>
            askConfirm(
              "Clear failed downloads?",
              `Remove all ${failedCount} failed ${failedCount === 1 ? "item" : "items"} from the queue?`,
              "Clear failed",
              () => clearAllFailed(onNotify),
            )}
          onCancelAll={() =>
            askConfirm(
              "Cancel all active downloads?",
              "Stop and remove all queued and downloading tracks from the queue?",
              "Cancel all",
              () => cancelAllActive(onNotify),
            )}
          onClearCompleted={() =>
            askConfirm(
              "Clear completed list?",
              "Remove all finished downloads from your library list?",
              "Clear completed",
              () => clearAllCompleted(onNotify),
            )}
          onRetryEntry={(id) => retrySingleEntry(id, onSnapshotUpdate, onNotify)}
          onRetryMany={(ids) => retryManyEntries(ids, onSnapshotUpdate, onNotify, () => queueTabRef?.clearSelection())}
          onRemoveEntry={confirmRemoveEntry}
          onRemoveMany={(ids) => confirmRemoveMany(ids, "queue")}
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

  {#if confirmState}
    <div
      class="dl-modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-labelledby="dl-confirm-title"
      tabindex="-1"
      onclick={(e) => {
        if (e.target === e.currentTarget) confirmState = null;
      }}
      onkeydown={(e) => {
        if (e.key === "Escape") confirmState = null;
      }}
    >
      <div class="dl-modal">
        <h3 id="dl-confirm-title">{confirmState.title}</h3>
        <p>{confirmState.message}</p>
        <div class="dl-modal-actions">
          <button type="button" class="pill-btn small" onclick={() => (confirmState = null)}>Cancel</button>
          <button
            type="button"
            class="pill-btn small danger"
            onclick={() => {
              const fn = confirmState?.action;
              confirmState = null;
              if (fn) void fn();
            }}
          >
            {confirmState.confirmLabel}
          </button>
        </div>
      </div>
    </div>
  {/if}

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
      {shuffle}
      {repeatMode}
      onPlayToggle={playEntry}
      onPrev={() => playAdjacent(-1)}
      onNext={() => playAdjacent(1)}
      onToggleShuffle={() => (shuffle = !shuffle)}
      onCycleRepeat={cycleRepeat}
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
