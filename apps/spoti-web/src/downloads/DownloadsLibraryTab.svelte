<script lang="ts">
  import { Disc3 } from "@lucide/svelte";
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
    playingEntry: DownloadEntry | null;
    isPlaying: boolean;
    platform: string | undefined;
    libraryQuery: string;
    sortBy: SortKey;
    onPlayEntry: (entry: DownloadEntry) => void;
    onPlayList: (tracks: Track[]) => void;
    onRemoveList: (id: string) => void;
    onRemoveEntry: (videoId: string) => void;
    onOpenFolder: (videoId?: string) => void;
    onFindMusic: () => void;
  }

  let {
    lists,
    doneEntries,
    filteredLibrary,
    playingEntry,
    isPlaying,
    platform,
    libraryQuery = $bindable(),
    sortBy = $bindable(),
    onPlayEntry,
    onPlayList,
    onRemoveList,
    onRemoveEntry,
    onOpenFolder,
    onFindMusic,
  }: Props = $props();
</script>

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
              onclick={() => onPlayList(list.tracks)}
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
            onclick={() => onRemoveList(list.id)}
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
    <input
      type="search"
      class="search-input"
      placeholder="Filter songs"
      aria-label="Filter downloaded songs"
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
{/if}

{#if filteredLibrary.length === 0}
  <div class="empty-state">
    <div class="empty-art"><Disc3 size={44} strokeWidth={1.45} /></div>
    <div class="empty-title">
      {doneEntries.length === 0 ? "No downloads yet" : "No matching downloads"}
    </div>
    <p>
      {doneEntries.length === 0
        ? "Search for a song or paste a link to save music for offline listening."
        : "Try a different filter term."}
    </p>
    {#if doneEntries.length === 0}
      <button type="button" class="pill-btn primary" onclick={onFindMusic}>
        Find music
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
        onclick={(e) => {
          if (
            (e.target as Element | null)?.closest("button") ||
            !window.matchMedia("(max-width: 799px), (pointer: coarse)").matches
          ) {
            return;
          }
          onPlayEntry(entry);
        }}
        ondblclick={() => onPlayEntry(entry)}
        onkeydown={(e) => {
          if (e.target === e.currentTarget && (e.key === "Enter" || e.key === " ")) {
            e.preventDefault();
            onPlayEntry(entry);
          }
        }}
      >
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
            onclick={() => onRemoveEntry(entry.videoId)}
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
