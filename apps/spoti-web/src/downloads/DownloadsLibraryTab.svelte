<script lang="ts">
  import { ArrowLeft, Disc3 } from "@lucide/svelte";
  import {
    formatArtists,
    formatBytes,
    formatDuration,
    formatExtension,
    type DownloadEntry,
    type DownloadedList,
    type Track,
  } from "./downloadsBridge";

  type SortKey = "recent" | "title" | "artist" | "size" | "duration";

  interface Props {
    lists: DownloadedList[];
    doneEntries: DownloadEntry[];
    filteredLibrary: DownloadEntry[];
    entryById: Map<string, DownloadEntry>;
    playingEntry: DownloadEntry | null;
    isPlaying: boolean;
    platform: string | undefined;
    libraryQuery: string;
    sortBy: SortKey;
    onPlayEntry: (entry: DownloadEntry) => void;
    onPlayEntries: (entries: DownloadEntry[]) => void;
    onPlayList: (tracks: Track[]) => void;
    onRemoveList: (list: DownloadedList) => void;
    onRemoveEntry: (entry: DownloadEntry) => void;
    onRemoveMany: (videoIds: string[]) => void;
    onOpenFolder: (videoId?: string) => void;
    onFindMusic: () => void;
  }

  let {
    lists,
    doneEntries,
    filteredLibrary,
    entryById,
    playingEntry,
    isPlaying,
    platform,
    libraryQuery = $bindable(),
    sortBy = $bindable(),
    onPlayEntry,
    onPlayEntries,
    onPlayList,
    onRemoveList,
    onRemoveEntry,
    onRemoveMany,
    onOpenFolder,
    onFindMusic,
  }: Props = $props();

  let activeListId = $state<string | null>(null);
  let selectMode = $state(false);
  let selectedIds = $state<Set<string>>(new Set());

  const activeList = $derived(activeListId ? lists.find((l) => l.id === activeListId) ?? null : null);
  const visibleEntries = $derived.by(() => {
    if (!activeList) return filteredLibrary;
    const out: DownloadEntry[] = [];
    for (const t of activeList.tracks) {
      const e = entryById.get(t.videoId);
      if (e?.state === "done") out.push(e);
    }
    return out;
  });

  const allVisibleSelected = $derived(
    visibleEntries.length > 0 && visibleEntries.every((e) => selectedIds.has(e.videoId)),
  );
  const selectedCount = $derived(selectedIds.size);

  function toggleSelectMode(): void {
    selectMode = !selectMode;
    if (!selectMode) selectedIds = new Set();
  }

  function toggleRow(videoId: string): void {
    const next = new Set(selectedIds);
    if (next.has(videoId)) next.delete(videoId);
    else next.add(videoId);
    selectedIds = next;
  }

  function toggleAllVisible(): void {
    selectedIds = allVisibleSelected
      ? new Set()
      : new Set(visibleEntries.map((e) => e.videoId));
  }

  function handlePlaySelected(): void {
    const chosen = visibleEntries.filter((e) => selectedIds.has(e.videoId));
    if (chosen.length > 0) onPlayEntries(chosen);
  }

  function handleDeleteSelected(): void {
    if (selectedIds.size === 0) return;
    onRemoveMany(Array.from(selectedIds));
  }

  export function clearSelection(): void {
    selectedIds = new Set();
    selectMode = false;
  }
</script>

{#if activeList}
  <section class="dl-section">
    <div class="collection-detail-head">
      <button
        type="button"
        class="pill-btn small"
        onclick={() => {
          activeListId = null;
          clearSelection();
        }}
      >
        <ArrowLeft size={14} /> Back
      </button>
      <div class="collection-detail-info">
        {#if activeList.thumbnail}
          <img class="preview-art small" src={activeList.thumbnail} alt="" />
        {:else}
          <div class="preview-art small fallback">♪</div>
        {/if}
        <div class="row-text">
          <h2>{activeList.title}</h2>
          <p class="muted">
            {activeList.subtitle || activeList.meta} · {visibleEntries.length} saved
          </p>
        </div>
      </div>
      <div class="collection-detail-actions">
        <button
          type="button"
          class="pill-btn primary small"
          disabled={visibleEntries.length === 0}
          onclick={() => onPlayList(activeList.tracks)}
        >
          Play all
        </button>
        <button
          type="button"
          class="pill-btn small"
          onclick={() => onRemoveList(activeList)}
        >
          Remove
        </button>
      </div>
    </div>
  </section>
{:else if lists.length > 0}
  <section class="dl-section">
    <h2>Saved collections</h2>
    <div class="card-grid">
      {#each lists as list (list.id)}
        <div class="collection-card">
          <div
            class="card-art clickable"
            role="button"
            tabindex="0"
            aria-label={`Open ${list.title}`}
            onclick={() => {
              activeListId = list.id;
              clearSelection();
            }}
            onkeydown={(e) => {
              if (e.key === "Enter" || e.key === " ") {
                e.preventDefault();
                activeListId = list.id;
                clearSelection();
              }
            }}
          >
            {#if list.thumbnail}
              <img src={list.thumbnail} alt="" loading="lazy" />
            {:else}
              <div class="art-fallback">♪</div>
            {/if}
            <button
              type="button"
              class="card-play"
              aria-label={`Play ${list.title}`}
              onclick={(e) => {
                e.stopPropagation();
                onPlayList(list.tracks);
              }}
            >
              <svg viewBox="0 0 24 24" fill="currentColor"><path d="M7 5v14l11-7z" /></svg>
            </button>
          </div>
          <button
            type="button"
            class="card-title-btn"
            onclick={() => {
              activeListId = list.id;
              clearSelection();
            }}
          >
            <div class="card-title">{list.title}</div>
            <div class="card-sub">{list.subtitle || list.meta}</div>
          </button>
          <button
            type="button"
            class="card-remove"
            aria-label={`Remove ${list.title}`}
            onclick={() => onRemoveList(list)}
          >
            Remove
          </button>
        </div>
      {/each}
    </div>
  </section>
{/if}

{#if doneEntries.length}
  <div class="toolbar">
    {#if !activeList}
      <input
        type="search"
        class="search-input"
        placeholder="Filter songs"
        aria-label="Filter downloaded songs"
        bind:value={libraryQuery}
      />
    {/if}
    <div class="toolbar-right">
      {#if !activeList}
        <select class="sort-select" aria-label="Sort downloads" bind:value={sortBy}>
          <option value="recent">Recently added</option>
          <option value="title">Title</option>
          <option value="artist">Artist</option>
          <option value="size">File size</option>
          <option value="duration">Duration</option>
        </select>
      {/if}
      {#if visibleEntries.length > 0}
        <button type="button" class="pill-btn small" onclick={toggleSelectMode}>
          {selectMode ? "Done" : "Select"}
        </button>
        {#if selectMode}
          <button type="button" class="pill-btn small" onclick={toggleAllVisible}>
            {allVisibleSelected ? "Unselect all" : "Select all"}
          </button>
        {/if}
      {/if}
    </div>
  </div>
{/if}

{#if visibleEntries.length === 0}
  <div class="empty-state">
    <div class="empty-art"><Disc3 size={44} strokeWidth={1.45} /></div>
    <div class="empty-title">
      {activeList
        ? "No saved tracks in this collection"
        : doneEntries.length === 0
          ? "No downloads yet"
          : "No matching downloads"}
    </div>
    <p>
      {activeList
        ? "Downloaded tracks belonging to this collection will appear here."
        : doneEntries.length === 0
          ? "Search for a song or paste a link to save music for offline listening."
          : "Try a different filter term."}
    </p>
    {#if !activeList && doneEntries.length === 0}
      <button type="button" class="pill-btn primary" onclick={onFindMusic}>
        Find music
      </button>
    {/if}
  </div>
{:else}
  <div class="track-header" aria-hidden="true">
    <span>{selectMode ? "" : "#"}</span>
    <span>Title</span>
    <span class="col-album">Album</span>
    <span class="col-format">Size</span>
    <span class="col-dur">Time</span>
    <span></span>
  </div>
  <div class="track-list">
    {#each visibleEntries as entry, idx (entry.videoId)}
      {@const current = playingEntry?.videoId === entry.videoId}
      {@const checked = selectedIds.has(entry.videoId)}
      <div
        class="track-row"
        class:current
        class:selected={selectMode && checked}
        role="button"
        tabindex="0"
        onclick={(e) => {
          if ((e.target as Element | null)?.closest("button, input")) return;
          if (selectMode) {
            toggleRow(entry.videoId);
            return;
          }
          if (!window.matchMedia("(max-width: 799px), (pointer: coarse)").matches) {
            return;
          }
          onPlayEntry(entry);
        }}
        ondblclick={() => {
          if (!selectMode) onPlayEntry(entry);
        }}
        onkeydown={(e) => {
          if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
            e.preventDefault();
            if (selectMode) toggleRow(entry.videoId);
            else onPlayEntry(entry);
          }
        }}
      >
        {#if selectMode}
          <label class="row-check">
            <input
              type="checkbox"
              checked={checked}
              aria-label={`Select ${entry.track.title}`}
              onchange={() => toggleRow(entry.videoId)}
            />
          </label>
        {:else}
          <button
            type="button"
            class="row-play"
            aria-label={current && isPlaying ? `Pause ${entry.track.title}` : `Play ${entry.track.title}`}
            onclick={() => onPlayEntry(entry)}
          >
            {#if current && isPlaying}
              <svg viewBox="0 0 16 16" fill="currentColor"><rect x="3" y="2" width="3.5" height="12" /><rect x="9.5" y="2" width="3.5" height="12" /></svg>
            {:else}
              <span class="row-num">{idx + 1}</span>
              <svg class="row-play-icon" viewBox="0 0 16 16" fill="currentColor"><path d="M4 2.5v11l9-5.5z" /></svg>
            {/if}
          </button>
        {/if}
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
          {#if platform !== "android"}
            <button
              type="button"
              class="icon-btn"
              title="Show in folder"
              aria-label={`Show ${entry.track.title} in folder`}
              onclick={() => onOpenFolder(entry.videoId)}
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
            onclick={() => onRemoveEntry(entry)}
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

{#if selectMode && selectedCount > 0}
  <div class="bulk-bar" role="region" aria-label="Selected songs actions">
    <span class="bulk-count">{selectedCount} selected</span>
    <div class="bulk-actions">
      <button type="button" class="pill-btn small primary" onclick={handlePlaySelected}>
        Play selected
      </button>
      <button type="button" class="pill-btn small danger" onclick={handleDeleteSelected}>
        Delete
      </button>
      <button type="button" class="pill-btn small" onclick={clearSelection}>
        Cancel
      </button>
    </div>
  </div>
{/if}
