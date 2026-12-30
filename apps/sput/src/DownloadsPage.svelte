<script lang="ts">
  import { onMount } from "svelte";
  import {
    callBackend,
    formatArtists,
    formatBytes,
    formatDuration,
    formatExtension,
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
  } from "./downloads_bridge";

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
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (showSettings) showSettings = false;
        else onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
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
      if (!audioEl) return;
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
    if (!input) return;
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

<div class="dl-shell" role="dialog" aria-label="Downloads">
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
      <div class="dl-hero-top">
        <div class="dl-art" aria-hidden="true">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
            <path d="M12 3v12" />
            <path d="m7 10 5 5 5-5" />
            <path d="M5 20h14" />
          </svg>
        </div>
        <div class="dl-hero-copy">
          <span class="dl-eyebrow">Offline Library</span>
          <h1>Downloads</h1>
          <p class="dl-meta">
            <span>{doneEntries.length} {doneEntries.length === 1 ? "song" : "songs"}</span>
            <span class="dot">•</span>
            <span>{formatBytes(snapshot?.stats.downloadsBytes ?? 0)}</span>
            {#if activeCount > 0}
              <span class="dot">•</span>
              <span class="accent">{activeCount} active</span>
            {/if}
          </p>
        </div>
        <button type="button" class="icon-btn close-btn" aria-label="Close Downloads" title="Close (Esc)" onclick={onClose}>
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.8">
            <path d="M3 3l10 10M13 3L3 13" />
          </svg>
        </button>
      </div>

      <div class="dl-actions">
        <button
          type="button"
          class="play-hero-btn"
          aria-label="Play downloaded tracks"
          disabled={doneEntries.length === 0}
          onclick={playAll}
        >
          <svg viewBox="0 0 24 24" fill="currentColor">
            <path d="M7 5v14l11-7z" />
          </svg>
        </button>

        <button type="button" class="pill-btn primary" onclick={() => (activeTab = "add")}>
          + Add music
        </button>

        {#if snapshot?.platform !== "android"}
          <button type="button" class="pill-btn" onclick={() => openFolder()}>
            Open folder
          </button>
        {/if}

        <button
          type="button"
          class="pill-btn"
          class:active={showSettings}
          onclick={() => (showSettings = !showSettings)}
        >
          Settings
        </button>
      </div>

      {#if showSettings && snapshot}
        <div class="dl-settings">
          <div class="setting-group">
            <span class="setting-label">Audio quality</span>
            <div class="chip-row">
              {#each ["low", "medium", "high", "highest"] as q (q)}
                <button
                  type="button"
                  class="chip"
                  class:active={snapshot.settings.quality === q}
                  onclick={() => updateSettings({ quality: q as DownloadQuality })}
                >
                  {q === "low" ? "Low (96k)" : q === "medium" ? "Medium (160k)" : q === "high" ? "High (256k)" : "Highest"}
                </button>
              {/each}
            </div>
          </div>

          <div class="setting-group">
            <span class="setting-label">Concurrent downloads</span>
            <div class="chip-row">
              {#each [1, 2, 3, 4, 5, 6] as n (n)}
                <button
                  type="button"
                  class="chip"
                  class:active={snapshot.concurrency === n}
                  onclick={() => updateSettings({ concurrency: n })}
                >
                  {n}
                </button>
              {/each}
            </div>
          </div>

          <label class="toggle-row">
            <input
              type="checkbox"
              checked={snapshot.settings.saveOpusAsOgg}
              onchange={(e) =>
                updateSettings({ saveOpusAsOgg: (e.currentTarget as HTMLInputElement).checked })}
            />
            <span>Save Opus streams as <code>.ogg</code></span>
          </label>
        </div>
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
          Add / Search
        </button>
      </div>
    </header>

    <main class="dl-body">
      {#if activeTab === "library"}
        {#if lists.length > 0}
          <section class="dl-section">
            <h2>Saved collections</h2>
            <div class="card-grid">
              {#each lists as list (list.id)}
                <div class="collection-card">
                  <div class="card-art">
                    {#if list.thumbnail}
                      <img src={list.thumbnail} alt="" loading="lazy" />
                    {:else}
                      <div class="art-fallback">♪</div>
                    {/if}
                    <button
                      type="button"
                      class="card-play"
                      aria-label={`Play ${list.title}`}
                      onclick={() => playList(list.tracks)}
                    >
                      <svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 5v14l11-7z" /></svg>
                    </button>
                  </div>
                  <div class="card-title">{list.title}</div>
                  <div class="card-sub">{list.subtitle || list.meta}</div>
                  <button
                    type="button"
                    class="card-remove"
                    aria-label={`Remove ${list.title}`}
                    onclick={() => removeList(list.id)}
                  >
                    Remove
                  </button>
                </div>
              {/each}
            </div>
          </section>
        {/if}

        <div class="toolbar">
          <input
            type="search"
            class="search-input"
            placeholder="Filter downloaded songs..."
            bind:value={libraryQuery}
          />
          <select class="sort-select" aria-label="Sort downloads" bind:value={sortBy}>
            <option value="recent">Recently added</option>
            <option value="title">Title</option>
            <option value="artist">Artist</option>
            <option value="size">File size</option>
            <option value="duration">Duration</option>
          </select>
        </div>

        {#if filteredLibrary.length === 0}
          <div class="empty-state">
            <div class="empty-title">
              {doneEntries.length === 0 ? "No downloads yet" : "No matching downloads"}
            </div>
            <p>
              {doneEntries.length === 0
                ? "Paste a Spotify or YouTube Music link, or search for any song to save it offline."
                : "Try a different filter term."}
            </p>
            {#if doneEntries.length === 0}
              <button type="button" class="pill-btn primary" onclick={() => (activeTab = "add")}>
                Find music to download
              </button>
            {/if}
          </div>
        {:else}
          <div class="track-header" aria-hidden="true">
            <span>#</span>
            <span>Title</span>
            <span class="col-album">Album</span>
            <span class="col-format">Size</span>
            <span class="col-dur">Time</span>
            <span></span>
          </div>
          <div class="track-list">
            {#each filteredLibrary as entry, idx (entry.videoId)}
              {@const current = playingEntry?.videoId === entry.videoId}
              <div
                class="track-row"
                class:current
                role="button"
                tabindex="0"
                ondblclick={() => playEntry(entry)}
                onkeydown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    playEntry(entry);
                  }
                }}
              >
                <button
                  type="button"
                  class="row-play"
                  aria-label={current && isPlaying ? `Pause ${entry.track.title}` : `Play ${entry.track.title}`}
                  onclick={() => playEntry(entry)}
                >
                  {#if current && isPlaying}
                    <svg viewBox="0 0 16 16" fill="currentColor"><rect x="3" y="2" width="3.5" height="12" /><rect x="9.5" y="2" width="3.5" height="12" /></svg>
                  {:else}
                    <span class="row-num">{idx + 1}</span>
                    <svg class="row-play-icon" viewBox="0 0 16 16" fill="currentColor"><path d="M4 2.5v11l9-5.5z" /></svg>
                  {/if}
                </button>
                <div class="row-main">
                  {#if entry.track.thumbnail}
                    <img class="row-thumb" src={entry.track.thumbnail} alt="" loading="lazy" />
                  {:else}
                    <div class="row-thumb fallback">♪</div>
                  {/if}
                  <div class="row-text">
                    <div class="row-title">{entry.track.title}</div>
                    <div class="row-sub">{formatArtists(entry.track.artists) || "Unknown artist"}</div>
                  </div>
                </div>
                <span class="col-album muted">{entry.track.album?.name ?? "—"}</span>
                <span class="col-format">
                  <span class="fmt-badge">{formatExtension(entry.filePath, entry.mimeType)}</span>
                  <span class="muted">{formatBytes(entry.bytesDownloaded)}</span>
                </span>
                <span class="col-dur muted">{formatDuration(entry.track.durationSec)}</span>
                <div class="row-actions">
                  {#if snapshot?.platform !== "android"}
                    <button
                      type="button"
                      class="icon-btn"
                      title="Show in folder"
                      aria-label={`Show ${entry.track.title} in folder`}
                      onclick={() => openFolder(entry.videoId)}
                    >
                      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
                        <path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3l1.5 1.5h4.5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z" />
                      </svg>
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="icon-btn danger"
                    title="Delete download"
                    aria-label={`Delete ${entry.track.title}`}
                    onclick={() => removeEntry(entry.videoId)}
                  >
                    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5">
                      <path d="M2.5 4h11M6 4V2.5h4V4M4.5 4l.7 9.5h5.6L11.5 4" />
                    </svg>
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}

      {:else if activeTab === "queue"}
        <div class="toolbar">
          <div class="queue-summary">
            <span class="status-pill">{entries.filter((e) => e.state === "downloading").length} downloading</span>
            <span class="status-pill">{entries.filter((e) => e.state === "queued").length} queued</span>
            {#if failedCount > 0}
              <span class="status-pill error">{failedCount} failed</span>
            {/if}
            {#if (snapshot?.matchingCount ?? 0) > 0}
              <span class="status-pill matching">Matching {snapshot?.matchingCount} from Spotify…</span>
            {/if}
          </div>
          <div class="queue-btns">
            {#if failedCount > 0}
              <button type="button" class="pill-btn" onclick={retryFailed}>Retry failed</button>
            {/if}
          </div>
        </div>

        {#if queueEntries.length === 0 && (snapshot?.matchingCount ?? 0) === 0}
          <div class="empty-state">
            <div class="empty-title">Queue is empty</div>
            <p>Active, queued, and failed downloads appear here with live progress.</p>
            <button type="button" class="pill-btn primary" onclick={() => (activeTab = "add")}>
              Add songs or links
            </button>
          </div>
        {:else}
          <div class="queue-list">
            {#each queueEntries as entry (entry.videoId)}
              {@const pct = progressPct(entry)}
              <div class="queue-row">
                {#if entry.track.thumbnail}
                  <img class="row-thumb" src={entry.track.thumbnail} alt="" loading="lazy" />
                {:else}
                  <div class="row-thumb fallback">♪</div>
                {/if}
                <div class="queue-main">
                  <div class="queue-top">
                    <div class="row-text">
                      <div class="row-title">{entry.track.title}</div>
                      <div class="row-sub">{formatArtists(entry.track.artists) || "Unknown artist"}</div>
                    </div>
                    <span class={`state-chip ${entry.state}`}>
                      {entry.state === "downloading" && pct > 0 ? `${pct}%` : entry.state}
                    </span>
                  </div>
                  {#if entry.state === "downloading"}
                    <div class="progress-track">
                      <div class="progress-fill" style:width={`${pct}%`}></div>
                    </div>
                    <div class="queue-meta">
                      {formatBytes(entry.bytesDownloaded)}
                      {#if entry.totalBytes} / {formatBytes(entry.totalBytes)}{/if}
                    </div>
                  {:else if entry.state === "failed" && entry.error}
                    <div class="queue-error">{entry.error}</div>
                  {/if}
                </div>
                <div class="row-actions">
                  {#if entry.state === "failed"}
                    <button type="button" class="pill-btn small" onclick={() => retryEntry(entry.videoId)}>
                      Retry
                    </button>
                  {/if}
                  <button
                    type="button"
                    class="icon-btn danger"
                    aria-label={entry.state === "failed" ? "Remove" : "Cancel"}
                    title={entry.state === "failed" ? "Remove" : "Cancel"}
                    onclick={() => removeEntry(entry.videoId)}
                  >
                    <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
                      <path d="M3 3l10 10M13 3L3 13" />
                    </svg>
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}

      {:else}
        <form
          class="add-form"
          onsubmit={(e) => {
            e.preventDefault();
            runAddLookup();
          }}
        >
          <input
            type="text"
            class="add-input"
            placeholder="Paste Spotify or YouTube Music link, or search songs..."
            bind:value={addInput}
            onpaste={() => {
              window.setTimeout(() => {
                if (looksLikeUrl(addInput)) runAddLookup();
              }, 30);
            }}
          />
          <button type="submit" class="pill-btn primary" disabled={isResolving || !addInput.trim()}>
            {isResolving ? "Loading…" : looksLikeUrl(addInput) ? "Load link" : "Search"}
          </button>
        </form>

        {#if addError}
          <div class="banner error">{addError}</div>
        {/if}

        {#if preview}
          <section class="preview-card">
            <div class="preview-head">
              {#if preview.thumbnail}
                <img class="preview-art" src={preview.thumbnail} alt="" />
              {:else}
                <div class="preview-art fallback">♪</div>
              {/if}
              <div class="preview-copy">
                <span class="source-badge" class:spotify={preview.source === "spotify"}>
                  {preview.source === "spotify" ? "Spotify • matched via YouTube Music" : "YouTube Music"}
                </span>
                <h3>{preview.title}</h3>
                <p class="muted">{preview.subtitle} • {preview.tracks.length} tracks</p>
                <div class="preview-btns">
                  <button
                    type="button"
                    class="pill-btn primary"
                    disabled={selectedKeys.size === 0}
                    onclick={downloadSelectedPreview}
                  >
                    Download {selectedKeys.size === preview.tracks.length ? "all" : `selected (${selectedKeys.size})`}
                  </button>
                  <button type="button" class="pill-btn" onclick={toggleAllPreview}>
                    {allPreviewSelected ? "Unselect all" : "Select all"}
                  </button>
                  <button type="button" class="pill-btn" onclick={() => (preview = null)}>
                    Clear
                  </button>
                </div>
              </div>
            </div>

            <div class="preview-tracks">
              {#each preview.tracks as pt (pt.key)}
                {@const existing = pt.track ? entryById.get(pt.track.videoId) : undefined}
                <div class="preview-row">
                  <input
                    type="checkbox"
                    checked={selectedKeys.has(pt.key)}
                    aria-label={`Select ${pt.title}`}
                    onchange={() => togglePreviewKey(pt.key)}
                  />
                  <div class="row-text">
                    <div class="row-title">{pt.title}</div>
                    <div class="row-sub">{pt.artist || pt.album || "Unknown artist"}</div>
                  </div>
                  <span class="muted">{formatDuration(pt.durationSec)}</span>
                  {#if existing?.state === "done"}
                    <span class="state-chip done">Saved</span>
                  {:else if existing}
                    <span class="state-chip queued">{existing.state}</span>
                  {:else}
                    <button
                      type="button"
                      class="pill-btn small"
                      disabled={busyIds.has(pt.key)}
                      onclick={() => downloadPreviewTrack(pt)}
                    >
                      {busyIds.has(pt.key) ? "…" : "Download"}
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
          </section>
        {/if}

        {#if searchResults}
          {#if searchResults.songs.length > 0}
            <section class="dl-section">
              <h2>Songs</h2>
              <div class="search-list">
                {#each searchResults.songs as item (item.id)}
                  {@const existing = entryById.get(item.id)}
                  <div class="search-row">
                    {#if item.thumbnail}
                      <img class="row-thumb" src={item.thumbnail} alt="" loading="lazy" />
                    {:else}
                      <div class="row-thumb fallback">♪</div>
                    {/if}
                    <div class="row-text">
                      <div class="row-title">{item.title}</div>
                      <div class="row-sub">{formatArtists(item.artists) || item.subtitle}</div>
                    </div>
                    <span class="muted col-dur">{formatDuration(item.durationSec)}</span>
                    {#if existing?.state === "done"}
                      <button type="button" class="pill-btn small" onclick={() => playEntry(existing)}>
                        Play
                      </button>
                    {:else if existing}
                      <span class="state-chip queued">{existing.state}</span>
                    {:else}
                      <button
                        type="button"
                        class="pill-btn small primary"
                        disabled={busyIds.has(item.id)}
                        onclick={() => downloadSearchSong(item)}
                      >
                        {busyIds.has(item.id) ? "…" : "Download"}
                      </button>
                    {/if}
                  </div>
                {/each}
              </div>
            </section>
          {/if}

          {#if searchResults.albums.length > 0 || searchResults.playlists.length > 0}
            <section class="dl-section">
              <h2>Albums &amp; Playlists</h2>
              <div class="card-grid">
                {#each [...searchResults.albums.slice(0, 6), ...searchResults.playlists.slice(0, 6)] as item (item.id)}
                  <button
                    type="button"
                    class="collection-card clickable"
                    onclick={() => openCollectionPreview(item)}
                  >
                    <div class="card-art">
                      {#if item.thumbnail}
                        <img src={item.thumbnail} alt="" loading="lazy" />
                      {:else}
                        <div class="art-fallback">♪</div>
                      {/if}
                    </div>
                    <div class="card-title">{item.title}</div>
                    <div class="card-sub">{item.kind} • {item.subtitle}</div>
                  </button>
                {/each}
              </div>
            </section>
          {/if}

          {#if searchResults.songs.length === 0 && searchResults.albums.length === 0 && searchResults.playlists.length === 0}
            <div class="empty-state">
              <div class="empty-title">No results found</div>
              <p>Try another song, artist, or paste a Spotify/YouTube link directly.</p>
            </div>
          {/if}
        {/if}
      {/if}
    </main>
  </div>

  {#if toast}
    <div class={`dl-toast ${toast.level}`} role="status">{toast.message}</div>
  {/if}

  {#if playingEntry}
    <footer class="mini-player" aria-label="Offline audio player">
      <div class="mp-track">
        {#if playingEntry.track.thumbnail}
          <img class="row-thumb" src={playingEntry.track.thumbnail} alt="" />
        {:else}
          <div class="row-thumb fallback">♪</div>
        {/if}
        <div class="row-text">
          <div class="row-title">{playingEntry.track.title}</div>
          <div class="row-sub">
            {formatArtists(playingEntry.track.artists) || "Offline"} • Local file
          </div>
        </div>
      </div>

      <div class="mp-center">
        <div class="mp-controls">
          <button type="button" class="icon-btn" aria-label="Previous" onclick={() => playAdjacent(-1)}>
            <svg viewBox="0 0 16 16" fill="currentColor"><path d="M3 3h1.8v10H3zm2.5 5L13 3v10z" /></svg>
          </button>
          <button
            type="button"
            class="mp-play"
            aria-label={isPlaying ? "Pause" : "Play"}
            onclick={() => playEntry(playingEntry!)}
          >
            {#if isPlaying}
              <svg viewBox="0 0 16 16" fill="currentColor"><rect x="3.5" y="2.5" width="3" height="11" /><rect x="9.5" y="2.5" width="3" height="11" /></svg>
            {:else}
              <svg viewBox="0 0 16 16" fill="currentColor"><path d="M4.5 2.5v11l8.5-5.5z" /></svg>
            {/if}
          </button>
          <button type="button" class="icon-btn" aria-label="Next" onclick={() => playAdjacent(1)}>
            <svg viewBox="0 0 16 16" fill="currentColor"><path d="M11.2 3H13v10h-1.8zM3 3l7.5 5L3 13z" /></svg>
          </button>
        </div>
        <div class="mp-seek">
          <span>{formatDuration(currentTime)}</span>
          <input
            type="range"
            min="0"
            max={Math.max(duration, 1)}
            step="0.5"
            value={currentTime}
            aria-label="Seek"
            oninput={(e) => {
              const val = Number((e.currentTarget as HTMLInputElement).value);
              currentTime = val;
              if (audioEl) audioEl.currentTime = val;
            }}
          />
          <span>{formatDuration(duration)}</span>
        </div>
      </div>

      <div class="mp-right">
        <input
          type="range"
          min="0"
          max="1"
          step="0.02"
          value={volume}
          aria-label="Volume"
          class="vol-slider"
          oninput={(e) => {
            volume = Number((e.currentTarget as HTMLInputElement).value);
            if (audioEl) audioEl.volume = volume;
          }}
        />
        <button type="button" class="icon-btn" aria-label="Close mini player" onclick={stopPlayer}>
          <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
            <path d="M3 3l10 10M13 3L3 13" />
          </svg>
        </button>
      </div>
    </footer>
  {/if}
</div>

<style>
  .dl-shell {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: #121212;
    color: #ffffff;
    font-family: "CircularSp", "Helvetica Neue", Helvetica, Arial, sans-serif;
    border-radius: 8px;
    overflow: hidden;
    box-sizing: border-box;
  }

  .dl-shell *,
  .dl-shell *::before,
  .dl-shell *::after {
    box-sizing: border-box;
  }

  .dl-scroll {
    flex: 1;
    overflow-y: auto;
    overscroll-behavior: contain;
    scrollbar-width: thin;
    scrollbar-color: rgba(255, 255, 255, 0.22) transparent;
  }

  .dl-hero {
    padding: 24px 24px 16px;
    background: linear-gradient(180deg, #1b4d32 0%, #163324 46%, #121212 100%);
  }

  .dl-hero-top {
    display: flex;
    align-items: flex-end;
    gap: 20px;
    position: relative;
  }

  .dl-art {
    width: 132px;
    height: 132px;
    flex-shrink: 0;
    border-radius: 8px;
    background: linear-gradient(135deg, #1ed760 0%, #0d6e38 100%);
    color: #0b0b0b;
    display: flex;
    align-items: center;
    justify-content: center;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
  }

  .dl-art svg {
    width: 58px;
    height: 58px;
  }

  .dl-hero-copy {
    min-width: 0;
    flex: 1;
  }

  .dl-eyebrow {
    font-size: 12px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: rgba(255, 255, 255, 0.85);
  }

  h1 {
    margin: 4px 0 8px;
    font-size: clamp(30px, 5vw, 52px);
    font-weight: 900;
    letter-spacing: -0.03em;
    line-height: 1.05;
  }

  .dl-meta {
    margin: 0;
    font-size: 13px;
    color: rgba(255, 255, 255, 0.82);
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .dl-meta .dot {
    opacity: 0.6;
  }

  .dl-meta .accent {
    color: #1ed760;
    font-weight: 600;
  }

  .close-btn {
    align-self: flex-start;
    width: 34px;
    height: 34px;
    border-radius: 9999px;
    background: rgba(0, 0, 0, 0.35);
    color: #fff;
  }

  .dl-actions {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 10px;
    margin-top: 20px;
  }

  .play-hero-btn {
    width: 48px;
    height: 48px;
    border: 0;
    border-radius: 9999px;
    background: #1ed760;
    color: #000000;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transition: transform 120ms ease, background-color 120ms ease;
  }

  .play-hero-btn:hover:not(:disabled) {
    background: #3be477;
    transform: scale(1.04);
  }

  .play-hero-btn:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .play-hero-btn svg {
    width: 22px;
    height: 22px;
    margin-left: 2px;
  }

  .pill-btn {
    appearance: none;
    border: 1px solid rgba(255, 255, 255, 0.16);
    background: rgba(255, 255, 255, 0.08);
    color: #ffffff;
    font-size: 13px;
    font-weight: 600;
    padding: 8px 16px;
    border-radius: 9999px;
    cursor: pointer;
    transition: background-color 120ms ease, border-color 120ms ease;
  }

  .pill-btn:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.16);
  }

  .pill-btn.active {
    border-color: #1ed760;
    color: #1ed760;
  }

  .pill-btn.primary {
    background: #1ed760;
    border-color: #1ed760;
    color: #000000;
  }

  .pill-btn.primary:hover:not(:disabled) {
    background: #3be477;
  }

  .pill-btn.small {
    padding: 5px 12px;
    font-size: 12px;
  }

  .pill-btn:disabled {
    opacity: 0.45;
    cursor: not-allowed;
  }

  .dl-settings {
    margin-top: 14px;
    padding: 14px 16px;
    border-radius: 8px;
    background: rgba(0, 0, 0, 0.35);
    border: 1px solid rgba(255, 255, 255, 0.08);
    display: flex;
    flex-wrap: wrap;
    gap: 16px 24px;
    align-items: center;
  }

  .setting-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .setting-label {
    font-size: 11px;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #b3b3b3;
  }

  .chip-row {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip {
    appearance: none;
    border: 0;
    background: #282828;
    color: #d4d4d4;
    padding: 5px 10px;
    border-radius: 9999px;
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .chip.active {
    background: #ffffff;
    color: #000000;
  }

  .toggle-row {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    color: #e5e5e5;
    cursor: pointer;
  }

  .toggle-row code {
    font-size: 12px;
    color: #1ed760;
  }

  .dl-tabs {
    display: flex;
    gap: 8px;
    margin-top: 18px;
    flex-wrap: wrap;
  }

  .tab-pill {
    appearance: none;
    border: 0;
    background: #232323;
    color: #ffffff;
    font-size: 13px;
    font-weight: 600;
    padding: 7px 14px;
    border-radius: 9999px;
    cursor: pointer;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .tab-pill:hover {
    background: #2e2e2e;
  }

  .tab-pill.active {
    background: #ffffff;
    color: #000000;
  }

  .tab-count {
    font-size: 11px;
    font-weight: 700;
    opacity: 0.72;
  }

  .tab-count.active-badge {
    background: #1ed760;
    color: #000000;
    opacity: 1;
    padding: 1px 6px;
    border-radius: 9999px;
  }

  .dl-body {
    padding: 12px 24px 32px;
  }

  .dl-section {
    margin-bottom: 24px;
  }

  h2 {
    margin: 0 0 12px;
    font-size: 18px;
    font-weight: 700;
  }

  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    flex-wrap: wrap;
    margin-bottom: 14px;
  }

  .search-input,
  .sort-select,
  .add-input {
    background: #242424;
    border: 1px solid rgba(255, 255, 255, 0.08);
    color: #ffffff;
    border-radius: 9999px;
    font-size: 13px;
    padding: 9px 14px;
    outline: none;
  }

  .search-input:focus,
  .add-input:focus {
    border-color: #ffffff;
    background: #2a2a2a;
  }

  .search-input {
    flex: 1;
    min-width: 180px;
    max-width: 340px;
  }

  .sort-select {
    cursor: pointer;
  }

  .add-form {
    display: flex;
    gap: 10px;
    margin-bottom: 16px;
    flex-wrap: wrap;
  }

  .add-input {
    flex: 1;
    min-width: 220px;
    padding: 11px 16px;
    font-size: 14px;
  }

  .card-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(146px, 1fr));
    gap: 14px;
  }

  .collection-card {
    background: #181818;
    border: 0;
    border-radius: 8px;
    padding: 12px;
    text-align: left;
    color: #fff;
    transition: background-color 140ms ease;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .collection-card:hover {
    background: #282828;
  }

  .collection-card.clickable {
    cursor: pointer;
  }

  .card-art {
    position: relative;
    aspect-ratio: 1;
    width: 100%;
    border-radius: 6px;
    overflow: hidden;
    background: #2a2a2a;
  }

  .card-art img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }

  .art-fallback {
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: #777;
  }

  .card-play {
    position: absolute;
    right: 8px;
    bottom: 8px;
    width: 38px;
    height: 38px;
    border: 0;
    border-radius: 9999px;
    background: #1ed760;
    color: #000;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    box-shadow: 0 6px 16px rgba(0, 0, 0, 0.5);
    opacity: 0;
    transform: translateY(4px);
    transition: opacity 120ms ease, transform 120ms ease;
  }

  .collection-card:hover .card-play {
    opacity: 1;
    transform: translateY(0);
  }

  .card-play svg {
    width: 18px;
    height: 18px;
    margin-left: 2px;
  }

  .card-title {
    font-size: 13px;
    font-weight: 700;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card-sub {
    font-size: 12px;
    color: #b3b3b3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card-remove {
    align-self: flex-start;
    margin-top: 2px;
    background: transparent;
    border: 0;
    color: #b3b3b3;
    font-size: 11px;
    padding: 0;
    cursor: pointer;
  }

  .card-remove:hover {
    color: #ff6b6b;
  }

  .track-header,
  .track-row {
    display: grid;
    grid-template-columns: 32px minmax(180px, 2.2fr) minmax(100px, 1.1fr) 116px 56px 68px;
    gap: 12px;
    align-items: center;
    padding: 6px 10px;
  }

  .track-header {
    font-size: 12px;
    color: #b3b3b3;
    border-bottom: 1px solid rgba(255, 255, 255, 0.08);
    margin-bottom: 4px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .track-row {
    border-radius: 6px;
    cursor: default;
  }

  .track-row:hover {
    background: rgba(255, 255, 255, 0.08);
  }

  .track-row.current .row-title {
    color: #1ed760;
  }

  .row-play {
    appearance: none;
    border: 0;
    background: transparent;
    color: #b3b3b3;
    width: 28px;
    height: 28px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
  }

  .row-play svg {
    width: 14px;
    height: 14px;
  }

  .row-play-icon {
    display: none;
  }

  .track-row:hover .row-num {
    display: none;
  }

  .track-row:hover .row-play-icon {
    display: block;
    color: #fff;
  }

  .track-row.current .row-play {
    color: #1ed760;
  }

  .row-main {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .row-thumb {
    width: 40px;
    height: 40px;
    border-radius: 4px;
    object-fit: cover;
    flex-shrink: 0;
    background: #282828;
  }

  .row-thumb.fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    color: #777;
    font-size: 16px;
  }

  .row-text {
    min-width: 0;
    flex: 1;
  }

  .row-title {
    font-size: 14px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .row-sub {
    font-size: 12px;
    color: #b3b3b3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .muted {
    font-size: 12px;
    color: #b3b3b3;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .col-format {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .fmt-badge {
    font-size: 10px;
    font-weight: 700;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.1);
    color: #e5e5e5;
  }

  .row-actions {
    display: inline-flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
  }

  .icon-btn {
    appearance: none;
    border: 0;
    background: transparent;
    color: #b3b3b3;
    width: 30px;
    height: 30px;
    border-radius: 9999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    padding: 0;
  }

  .icon-btn:hover {
    color: #ffffff;
    background: rgba(255, 255, 255, 0.12);
  }

  .icon-btn.danger:hover {
    color: #ff6b6b;
  }

  .icon-btn svg {
    width: 15px;
    height: 15px;
  }

  .queue-summary {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .queue-btns {
    display: flex;
    gap: 8px;
  }

  .status-pill {
    font-size: 12px;
    font-weight: 600;
    padding: 5px 10px;
    border-radius: 9999px;
    background: #232323;
    color: #d4d4d4;
  }

  .status-pill.error {
    background: rgba(235, 87, 87, 0.18);
    color: #ff7b7b;
  }

  .status-pill.matching {
    background: rgba(30, 215, 96, 0.16);
    color: #1ed760;
  }

  .queue-list,
  .search-list,
  .preview-tracks {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .queue-row,
  .search-row,
  .preview-row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 10px;
    border-radius: 6px;
    background: #181818;
  }

  .queue-row:hover,
  .search-row:hover,
  .preview-row:hover {
    background: #232323;
  }

  .queue-main {
    flex: 1;
    min-width: 0;
  }

  .queue-top {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .progress-track {
    margin-top: 7px;
    height: 4px;
    border-radius: 9999px;
    background: rgba(255, 255, 255, 0.14);
    overflow: hidden;
  }

  .progress-fill {
    height: 100%;
    background: #1ed760;
    transition: width 180ms ease;
  }

  .queue-meta {
    margin-top: 4px;
    font-size: 11px;
    color: #b3b3b3;
  }

  .queue-error {
    margin-top: 4px;
    font-size: 12px;
    color: #ff7b7b;
  }

  .state-chip {
    font-size: 11px;
    font-weight: 700;
    text-transform: capitalize;
    padding: 3px 8px;
    border-radius: 9999px;
    background: #2a2a2a;
    color: #d4d4d4;
  }

  .state-chip.downloading {
    background: rgba(30, 215, 96, 0.18);
    color: #1ed760;
  }

  .state-chip.done {
    background: rgba(30, 215, 96, 0.18);
    color: #1ed760;
  }

  .state-chip.failed {
    background: rgba(235, 87, 87, 0.2);
    color: #ff7b7b;
  }

  .preview-card {
    background: #181818;
    border-radius: 8px;
    padding: 16px;
    margin-bottom: 20px;
    border: 1px solid rgba(255, 255, 255, 0.08);
  }

  .preview-head {
    display: flex;
    gap: 16px;
    align-items: center;
    margin-bottom: 14px;
    flex-wrap: wrap;
  }

  .preview-art {
    width: 88px;
    height: 88px;
    border-radius: 6px;
    object-fit: cover;
    background: #282828;
    flex-shrink: 0;
  }

  .preview-art.fallback {
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 28px;
    color: #777;
  }

  .preview-copy {
    flex: 1;
    min-width: 180px;
  }

  .preview-copy h3 {
    margin: 6px 0 4px;
    font-size: 20px;
  }

  .preview-copy p {
    margin: 0 0 10px;
  }

  .preview-btns {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .source-badge {
    display: inline-block;
    font-size: 11px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 9999px;
    background: rgba(255, 255, 255, 0.12);
    color: #fff;
  }

  .source-badge.spotify {
    background: rgba(30, 215, 96, 0.2);
    color: #1ed760;
  }

  .banner {
    padding: 10px 14px;
    border-radius: 6px;
    font-size: 13px;
    margin-bottom: 14px;
  }

  .banner.error {
    background: rgba(235, 87, 87, 0.16);
    color: #ff8c8c;
  }

  .empty-state {
    text-align: center;
    padding: 48px 20px;
    color: #b3b3b3;
  }

  .empty-title {
    font-size: 18px;
    font-weight: 700;
    color: #fff;
    margin-bottom: 6px;
  }

  .dl-toast {
    position: absolute;
    left: 50%;
    bottom: 84px;
    transform: translateX(-50%);
    padding: 9px 16px;
    border-radius: 9999px;
    font-size: 13px;
    font-weight: 600;
    background: #282828;
    color: #ffffff;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.5);
    z-index: 20;
    white-space: nowrap;
    max-width: 90%;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .dl-toast.ok {
    background: #1ed760;
    color: #000000;
  }

  .dl-toast.warn {
    background: #f59e0b;
    color: #000000;
  }

  .dl-toast.error {
    background: #e5484d;
    color: #ffffff;
  }

  .mini-player {
    flex-shrink: 0;
    display: grid;
    grid-template-columns: minmax(140px, 1fr) minmax(180px, 1.5fr) minmax(100px, 0.7fr);
    gap: 12px;
    align-items: center;
    padding: 10px 16px;
    background: #181818;
    border-top: 1px solid rgba(255, 255, 255, 0.08);
  }

  .mp-track {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }

  .mp-center {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
  }

  .mp-controls {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .mp-play {
    appearance: none;
    border: 0;
    width: 32px;
    height: 32px;
    border-radius: 9999px;
    background: #ffffff;
    color: #000000;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
  }

  .mp-play svg {
    width: 14px;
    height: 14px;
  }

  .mp-seek {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: #b3b3b3;
  }

  .mp-seek input,
  .vol-slider {
    accent-color: #1ed760;
    cursor: pointer;
  }

  .mp-seek input {
    flex: 1;
    min-width: 60px;
  }

  .mp-right {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }

  .vol-slider {
    width: 78px;
  }

  @media (max-width: 720px) {
    .dl-hero {
      padding: 16px 14px 12px;
    }

    .dl-art {
      width: 72px;
      height: 72px;
    }

    .dl-art svg {
      width: 34px;
      height: 34px;
    }

    .dl-body {
      padding: 10px 14px 28px;
    }

    .track-header,
    .track-row {
      grid-template-columns: 28px minmax(0, 1fr) 52px 60px;
      gap: 8px;
    }

    .col-album,
    .col-format {
      display: none;
    }

    .mini-player {
      grid-template-columns: minmax(0, 1fr) auto;
    }

    .mp-center {
      grid-column: 1 / -1;
      order: 3;
    }

    .vol-slider {
      display: none;
    }
  }
</style>
