<script lang="ts">
  import {
    formatArtists,
    formatDuration,
    looksLikeUrl,
    type DownloadEntry,
    type MusicItem,
    type PreviewTrack,
    type ResolvedPreview,
    type SearchResponse,
  } from "./downloadsBridge";

  interface Props {
    addInput: string;
    isResolving: boolean;
    addError: string | null;
    preview: ResolvedPreview | null;
    selectedKeys: Set<string>;
    allPreviewSelected: boolean;
    searchResults: SearchResponse | null;
    busyIds: Set<string>;
    entryById: Map<string, DownloadEntry>;
    onSubmit: () => void;
    onClearPreview: () => void;
    onToggleAllPreview: () => void;
    onTogglePreviewKey: (key: string) => void;
    onDownloadSelectedPreview: () => void;
    onDownloadPreviewTrack: (pt: PreviewTrack) => void;
    onDownloadSearchSong: (item: MusicItem) => void;
    onOpenCollectionPreview: (item: MusicItem) => void;
    onPlayEntry: (entry: DownloadEntry) => void;
  }

  let {
    addInput = $bindable(),
    isResolving,
    addError,
    preview,
    selectedKeys,
    allPreviewSelected,
    searchResults,
    busyIds,
    entryById,
    onSubmit,
    onClearPreview,
    onToggleAllPreview,
    onTogglePreviewKey,
    onDownloadSelectedPreview,
    onDownloadPreviewTrack,
    onDownloadSearchSong,
    onOpenCollectionPreview,
    onPlayEntry,
  }: Props = $props();
</script>

<form
  class="add-form"
  onsubmit={(e) => {
    e.preventDefault();
    onSubmit();
  }}
>
  <input
    type="text"
    class="add-input"
    placeholder="Search or paste a link"
    aria-label="Search or paste a Spotify or YouTube Music link"
    bind:value={addInput}
    onpaste={() => {
      window.setTimeout(() => {
        if (looksLikeUrl(addInput)) onSubmit();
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
            onclick={onDownloadSelectedPreview}
          >
            Download {selectedKeys.size === preview.tracks.length ? "all" : `selected (${selectedKeys.size})`}
          </button>
          <button type="button" class="pill-btn" onclick={onToggleAllPreview}>
            {allPreviewSelected ? "Unselect all" : "Select all"}
          </button>
          <button type="button" class="pill-btn" onclick={onClearPreview}>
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
            onchange={() => onTogglePreviewKey(pt.key)}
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
              onclick={() => onDownloadPreviewTrack(pt)}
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
              <button type="button" class="pill-btn small" onclick={() => onPlayEntry(existing)}>
                Play
              </button>
            {:else if existing}
              <span class="state-chip queued">{existing.state}</span>
            {:else}
              <button
                type="button"
                class="pill-btn small primary"
                disabled={busyIds.has(item.id)}
                onclick={() => onDownloadSearchSong(item)}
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
            onclick={() => onOpenCollectionPreview(item)}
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
