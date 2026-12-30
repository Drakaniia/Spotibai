<script lang="ts">
  import { formatArtists, formatBytes, type DownloadEntry } from "./downloadsBridge";

  interface Props {
    entries: DownloadEntry[];
    queueEntries: DownloadEntry[];
    failedCount: number;
    matchingCount: number;
    onRetryFailed: () => void;
    onRetryEntry: (videoId: string) => void;
    onRemoveEntry: (videoId: string) => void;
    onGoToAdd: () => void;
    progressPct: (entry: DownloadEntry) => number;
  }

  let {
    entries,
    queueEntries,
    failedCount,
    matchingCount,
    onRetryFailed,
    onRetryEntry,
    onRemoveEntry,
    onGoToAdd,
    progressPct,
  }: Props = $props();
</script>

<div class="toolbar">
  <div class="queue-summary">
    <span class="status-pill">{entries.filter((e) => e.state === "downloading").length} downloading</span>
    <span class="status-pill">{entries.filter((e) => e.state === "queued").length} queued</span>
    {#if failedCount > 0}
      <span class="status-pill error">{failedCount} failed</span>
    {/if}
    {#if matchingCount > 0}
      <span class="status-pill matching">Matching {matchingCount} from Spotify…</span>
    {/if}
  </div>
  <div class="queue-btns">
    {#if failedCount > 0}
      <button type="button" class="pill-btn" onclick={onRetryFailed}>Retry failed</button>
    {/if}
  </div>
</div>

{#if queueEntries.length === 0 && matchingCount === 0}
  <div class="empty-state">
    <div class="empty-title">Queue is empty</div>
    <p>Active, queued, and failed downloads appear here with live progress.</p>
    <button type="button" class="pill-btn primary" onclick={onGoToAdd}>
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
            <button type="button" class="pill-btn small" onclick={() => onRetryEntry(entry.videoId)}>
              Retry
            </button>
          {/if}
          <button
            type="button"
            class="icon-btn danger"
            aria-label={entry.state === "failed" ? "Remove" : "Cancel"}
            title={entry.state === "failed" ? "Remove" : "Cancel"}
            onclick={() => onRemoveEntry(entry.videoId)}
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
