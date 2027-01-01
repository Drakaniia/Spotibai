<script lang="ts">
  import { Pause, Play } from "@lucide/svelte";
  import { formatArtists, formatBytes, type DownloadEntry } from "./downloadsBridge";

  interface Props {
    entries: DownloadEntry[];
    queueEntries: DownloadEntry[];
    failedCount: number;
    doneCount: number;
    matchingCount: number;
    paused: boolean;
    onTogglePaused: () => void;
    onRetryFailed: () => void;
    onClearFailed: () => void;
    onCancelAll: () => void;
    onClearCompleted: () => void;
    onRetryEntry: (videoId: string) => void;
    onRetryMany: (videoIds: string[]) => void;
    onRemoveEntry: (entry: DownloadEntry) => void;
    onRemoveMany: (videoIds: string[]) => void;
    onGoToAdd: () => void;
    progressPct: (entry: DownloadEntry) => number;
  }

  let {
    entries,
    queueEntries,
    failedCount,
    doneCount,
    matchingCount,
    paused,
    onTogglePaused,
    onRetryFailed,
    onClearFailed,
    onCancelAll,
    onClearCompleted,
    onRetryEntry,
    onRetryMany,
    onRemoveEntry,
    onRemoveMany,
    onGoToAdd,
    progressPct,
  }: Props = $props();

  let selectMode = $state(false);
  let selectedIds = $state<Set<string>>(new Set());

  const downloadingCount = $derived(entries.filter((e) => e.state === "downloading").length);
  const queuedCount = $derived(entries.filter((e) => e.state === "queued").length);
  const activeCount = $derived(downloadingCount + queuedCount);
  const allSelected = $derived(
    queueEntries.length > 0 && queueEntries.every((e) => selectedIds.has(e.videoId)),
  );
  const selectedFailedIds = $derived(
    queueEntries
      .filter((e) => selectedIds.has(e.videoId) && e.state === "failed")
      .map((e) => e.videoId),
  );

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

  function toggleAll(): void {
    selectedIds = allSelected ? new Set() : new Set(queueEntries.map((e) => e.videoId));
  }

  export function clearSelection(): void {
    selectedIds = new Set();
    selectMode = false;
  }
</script>

<div class="toolbar">
  <div class="queue-summary">
    {#if paused}
      <span class="status-pill paused">Paused</span>
    {/if}
    <span class="status-pill">{downloadingCount} downloading</span>
    <span class="status-pill">{queuedCount} queued</span>
    {#if failedCount > 0}
      <span class="status-pill error">{failedCount} failed</span>
    {/if}
    {#if matchingCount > 0}
      <span class="status-pill matching">Matching {matchingCount} from Spotify…</span>
    {/if}
  </div>
  <div class="queue-btns">
    {#if activeCount > 0 || paused}
      <button type="button" class="pill-btn small" onclick={onTogglePaused}>
        {#if paused}
          <Play size={13} fill="currentColor" /> Resume all
        {:else}
          <Pause size={13} fill="currentColor" /> Pause all
        {/if}
      </button>
    {/if}
    {#if failedCount > 0}
      <button type="button" class="pill-btn small" onclick={onRetryFailed}>Retry failed</button>
      <button type="button" class="pill-btn small" onclick={onClearFailed}>Clear failed</button>
    {/if}
    {#if activeCount > 0}
      <button type="button" class="pill-btn small danger" onclick={onCancelAll}>Cancel all</button>
    {/if}
    {#if doneCount > 0}
      <button type="button" class="pill-btn small" onclick={onClearCompleted}>Clear completed</button>
    {/if}
    {#if queueEntries.length > 0}
      <button type="button" class="pill-btn small" onclick={toggleSelectMode}>
        {selectMode ? "Done" : "Select"}
      </button>
      {#if selectMode}
        <button type="button" class="pill-btn small" onclick={toggleAll}>
          {allSelected ? "Unselect all" : "Select all"}
        </button>
      {/if}
    {/if}
  </div>
</div>

{#if queueEntries.length === 0 && matchingCount === 0}
  <div class="empty-state">
    <div class="empty-title">{paused ? "Queue is paused" : "Queue is empty"}</div>
    <p>Active, queued, and failed downloads appear here with live progress.</p>
    <button type="button" class="pill-btn primary" onclick={onGoToAdd}>
      Add songs or links
    </button>
  </div>
{:else}
  <div class="queue-list">
    {#each queueEntries as entry (entry.videoId)}
      {@const pct = progressPct(entry)}
      {@const checked = selectedIds.has(entry.videoId)}
      <div
        class="queue-row"
        class:selected={selectMode && checked}
        onclick={(e) => {
          if (!selectMode || (e.target as Element | null)?.closest("button, input")) return;
          toggleRow(entry.videoId);
        }}
        role="presentation"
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
        {/if}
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
              {entry.state === "downloading" && pct > 0
                ? `${pct}%`
                : entry.state === "queued" && paused
                  ? "paused"
                  : entry.state}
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
            <button type="button" class="pill-btn small" onclick={() => onRetryEntry(entry.videoId)}>
              Retry
            </button>
          {/if}
          <button
            type="button"
            class="icon-btn danger"
            aria-label={entry.state === "failed" ? "Remove" : "Cancel"}
            title={entry.state === "failed" ? "Remove" : "Cancel"}
            onclick={() => onRemoveEntry(entry)}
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

{#if selectMode && selectedIds.size > 0}
  <div class="bulk-bar" role="region" aria-label="Selected queue actions">
    <span class="bulk-count">{selectedIds.size} selected</span>
    <div class="bulk-actions">
      {#if selectedFailedIds.length > 0}
        <button
          type="button"
          class="pill-btn small primary"
          onclick={() => onRetryMany(selectedFailedIds)}
        >
          Retry ({selectedFailedIds.length})
        </button>
      {/if}
      <button
        type="button"
        class="pill-btn small danger"
        onclick={() => onRemoveMany(Array.from(selectedIds))}
      >
        Remove
      </button>
      <button type="button" class="pill-btn small" onclick={clearSelection}>
        Cancel
      </button>
    </div>
  </div>
{/if}
