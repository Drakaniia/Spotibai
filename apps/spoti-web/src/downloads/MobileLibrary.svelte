<script lang="ts">
  import { Heart, Music2, RefreshCw, Search, Disc3, UserRound, ListMusic } from "@lucide/svelte";
  import {
    fetchLibraryData,
    fetchLikedTracks,
    fetchMoreLiked,
    playLikedTrackViaApi,
    type LibraryItem,
    type LikedTrack,
  } from "./mobileLibraryApi";

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  type FilterTab = "all" | "playlists" | "albums" | "artists" | "liked";

  let filter = $state<FilterTab>("all");
  let query = $state("");
  let loading = $state(false);
  let loaded = $state(false);
  let attempted = false;
  let error = $state<string | null>(null);
  let warning = $state<string | null>(null);
  let items = $state<LibraryItem[]>([]);
  let likedTotal = $state<number | null>(null);
  let likedTracks = $state<LikedTrack[]>([]);
  let likedNextUrl = $state<string | null>(null);
  let likedLoaded = $state(false);
  let likedLoading = $state(false);
  let likedError = $state<string | null>(null);
  let loadingMoreLiked = $state(false);

  async function loadLibrary(force = false): Promise<void> {
    if (loading || (loaded && !force)) return;
    loading = true;
    error = null;
    warning = null;
    try {
      const result = await fetchLibraryData(force);
      if (!result.ok) {
        error = result.error;
        return;
      }
      items = result.items;
      if (result.likedTotal !== null) likedTotal = result.likedTotal;
      warning = result.warning ?? null;
      loaded = true;
    } finally {
      loading = false;
    }
  }

  async function loadLiked(force = false): Promise<void> {
    if (likedLoading || (likedLoaded && !force)) return;
    likedLoading = true;
    likedError = null;
    try {
      const result = await fetchLikedTracks();
      if (!result.ok) {
        likedError = result.error;
        return;
      }
      likedTracks = result.tracks;
      likedTotal = result.total;
      likedNextUrl = result.nextUrl;
      likedLoaded = true;
    } finally {
      likedLoading = false;
    }
  }

  async function loadMoreLiked(): Promise<void> {
    if (!likedNextUrl || loadingMoreLiked) return;
    loadingMoreLiked = true;
    try {
      const res = await fetchMoreLiked(likedNextUrl);
      if (!res) return;
      likedTracks = [...likedTracks, ...res.tracks];
      likedNextUrl = res.nextUrl;
    } finally {
      loadingMoreLiked = false;
    }
  }

  $effect(() => {
    if (open && !loaded && !attempted) {
      attempted = true;
      void loadLibrary();
    }
  });

  $effect(() => {
    if (open && filter === "liked" && !likedLoaded && !likedLoading && !likedError) {
      void loadLiked();
    }
  });

  function navigateSpotify(href: string): void {
    onClose();
    const existing = document.querySelector<HTMLAnchorElement>(
      `a[href="${CSS.escape(href)}"]`,
    );
    if (existing && !existing.closest("#spotibai-library-host")) {
      existing.click();
      return;
    }
    try {
      history.pushState({}, "", href);
      window.dispatchEvent(new PopStateEvent("popstate"));
    } catch {
      location.assign(href);
    }
  }

  async function openLikedTrack(track: LikedTrack): Promise<void> {
    if (!(await playLikedTrackViaApi(likedTracks, track))) {
      navigateSpotify(track.href);
    }
  }

  const normalizedQuery = $derived(query.trim().toLowerCase());

  const filteredItems = $derived.by(() =>
    items.filter((item) => {
      if (filter === "playlists" && item.kind !== "playlist") return false;
      if (filter === "albums" && item.kind !== "album") return false;
      if (filter === "artists" && item.kind !== "artist") return false;
      if (filter === "liked") return false;
      if (!normalizedQuery) return true;
      return (
        item.title.toLowerCase().includes(normalizedQuery) ||
        item.subtitle.toLowerCase().includes(normalizedQuery)
      );
    }),
  );

  const filteredLiked = $derived.by(() => {
    if (!normalizedQuery) return likedTracks;
    return likedTracks.filter(
      (t) =>
        t.title.toLowerCase().includes(normalizedQuery) ||
        t.artist.toLowerCase().includes(normalizedQuery),
    );
  });
</script>

{#if open}
  <div class="mlib-root" role="dialog" aria-modal="false" aria-label="Your Library">
    <header class="mlib-header">
      <div class="mlib-title-row">
        <h1>Your Library</h1>
        <button
          type="button"
          class="mlib-icon-btn"
          aria-label="Refresh library"
          disabled={loading || likedLoading}
          onclick={() => {
            if (filter === "liked") void loadLiked(true);
            else void loadLibrary(true);
          }}
        >
          <RefreshCw size={18} class={loading || likedLoading ? "mlib-spin" : ""} />
        </button>
      </div>

      <div class="mlib-search">
        <Search size={15} />
        <input
          type="search"
          placeholder="Filter library"
          bind:value={query}
          aria-label="Filter library"
        />
      </div>

      <div class="mlib-chips" role="tablist" aria-label="Library filters">
        <button type="button" role="tab" aria-selected={filter === "all"} onclick={() => (filter = "all")}>All</button>
        <button type="button" role="tab" aria-selected={filter === "playlists"} onclick={() => (filter = "playlists")}>Playlists</button>
        <button type="button" role="tab" aria-selected={filter === "liked"} onclick={() => (filter = "liked")}>Liked Songs</button>
        <button type="button" role="tab" aria-selected={filter === "albums"} onclick={() => (filter = "albums")}>Albums</button>
        <button type="button" role="tab" aria-selected={filter === "artists"} onclick={() => (filter = "artists")}>Artists</button>
      </div>
    </header>

    <div class="mlib-body">
      {#if warning && filter !== "liked"}
        <p class="mlib-banner">{warning}</p>
      {/if}
      {#if loading && !loaded && filter !== "liked"}
        <p class="mlib-state">Loading your library…</p>
      {:else if error && filter !== "liked"}
        <div class="mlib-state">
          <p>{error}</p>
          <button type="button" class="mlib-retry" onclick={() => void loadLibrary(true)}>Try again</button>
        </div>
      {:else if filter === "liked"}
        {#if likedLoading && !likedLoaded}
          <p class="mlib-state">Loading liked songs…</p>
        {:else if likedError && !likedLoaded}
          <div class="mlib-state">
            <p>{likedError}</p>
            <button type="button" class="mlib-retry" onclick={() => void loadLiked(true)}>Try again</button>
          </div>
        {:else if filteredLiked.length === 0}
          <p class="mlib-state">No liked songs found.</p>
        {:else}
          <ul class="mlib-list">
            {#each filteredLiked as track (track.id)}
              <li>
                <button type="button" class="mlib-row" onclick={() => void openLikedTrack(track)}>
                  {#if track.imageUrl}
                    <img src={track.imageUrl} alt="" loading="lazy" />
                  {:else}
                    <span class="mlib-art-fallback"><Music2 size={20} /></span>
                  {/if}
                  <span class="mlib-meta">
                    <strong>{track.title}</strong>
                    <small>{track.artist || "Spotify"}</small>
                  </span>
                </button>
              </li>
            {/each}
          </ul>
          {#if likedNextUrl && !normalizedQuery}
            <button type="button" class="mlib-more" disabled={loadingMoreLiked} onclick={() => void loadMoreLiked()}>
              {loadingMoreLiked ? "Loading…" : "Load more liked songs"}
            </button>
          {/if}
        {/if}
      {:else}
        <ul class="mlib-list">
          {#if filter === "all" && (!normalizedQuery || "liked songs".includes(normalizedQuery))}
            <li>
              <button type="button" class="mlib-row" onclick={() => (filter = "liked")}>
                <span class="mlib-liked-art" aria-hidden="true">
                  <Heart size={22} fill="currentColor" />
                </span>
                <span class="mlib-meta">
                  <strong>Liked Songs</strong>
                  <small>{likedTotal !== null ? `Playlist · ${likedTotal} songs` : "Playlist · Saved tracks"}</small>
                </span>
              </button>
            </li>
          {/if}

          {#each filteredItems as item (`${item.kind}-${item.id}`)}
            <li>
              <button type="button" class="mlib-row" onclick={() => navigateSpotify(item.href)}>
                {#if item.imageUrl}
                  <img src={item.imageUrl} alt="" loading="lazy" class:mlib-round={item.kind === "artist"} />
                {:else}
                  <span class="mlib-art-fallback" class:mlib-round={item.kind === "artist"}>
                    {#if item.kind === "artist"}
                      <UserRound size={20} />
                    {:else if item.kind === "album"}
                      <Disc3 size={20} />
                    {:else}
                      <ListMusic size={20} />
                    {/if}
                  </span>
                {/if}
                <span class="mlib-meta">
                  <strong>{item.title}</strong>
                  <small>{item.subtitle}</small>
                </span>
              </button>
            </li>
          {/each}
        </ul>
        {#if filteredItems.length === 0 && filter !== "all"}
          <p class="mlib-state">Nothing here yet.</p>
        {/if}
      {/if}
    </div>
  </div>
{/if}

<style>
  .mlib-root {
    position: fixed;
    inset: 0;
    z-index: 8990;
    display: flex;
    flex-direction: column;
    background: var(--spotibai-base, #11100f);
    color: var(--spotibai-primary, #f6ede9);
    font-family: var(--spotibai-font, system-ui, sans-serif);
    padding-top: var(--spotibai-safe-top, env(safe-area-inset-top, 0px));
    animation: mlib-in 200ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes mlib-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
  }
  .mlib-header {
    flex: none;
    padding: 14px 16px 10px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-bottom: 1px solid var(--spotibai-line, rgb(246 237 233 / 0.09));
    background: var(--spotibai-base, #11100f);
  }
  .mlib-title-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .mlib-title-row h1 {
    margin: 0;
    font-size: 22px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .mlib-icon-btn {
    width: 36px;
    height: 36px;
    border: 0;
    border-radius: 999px;
    background: var(--spotibai-quinary, rgb(246 237 233 / 0.06));
    color: var(--spotibai-primary, #f6ede9);
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .mlib-icon-btn:active {
    transform: scale(0.92);
  }
  .mlib-icon-btn :global(.mlib-spin) {
    animation: mlib-spin 800ms linear infinite;
  }
  @keyframes mlib-spin {
    to {
      transform: rotate(360deg);
    }
  }
  .mlib-search {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 38px;
    padding: 0 12px;
    border-radius: 10px;
    background: var(--spotibai-panel, #191615);
    border: 1px solid var(--spotibai-line, rgb(246 237 233 / 0.09));
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .mlib-search input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--spotibai-primary, #f6ede9);
    font: 500 14px/1.2 var(--spotibai-font, system-ui, sans-serif);
    outline: none;
  }
  .mlib-chips {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    scrollbar-width: none;
    padding-bottom: 2px;
  }
  .mlib-chips::-webkit-scrollbar {
    display: none;
  }
  .mlib-chips button {
    flex: none;
    height: 32px;
    padding: 0 13px;
    border-radius: 999px;
    border: 1px solid var(--spotibai-line, rgb(246 237 233 / 0.09));
    background: var(--spotibai-quinary, rgb(246 237 233 / 0.06));
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
    font: 600 12.5px/1 var(--spotibai-font, system-ui, sans-serif);
    cursor: pointer;
  }
  .mlib-chips button[aria-selected="true"] {
    background: var(--spotibai-green, #1ed760);
    color: var(--spotibai-green-ink, #07190e);
    border-color: transparent;
  }
  .mlib-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    -webkit-overflow-scrolling: touch;
    padding: 8px 12px calc(var(--spotibai-dock, 152px) + 20px);
  }
  .mlib-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .mlib-row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 6px;
    border: 0;
    border-radius: 10px;
    background: transparent;
    color: var(--spotibai-primary, #f6ede9);
    text-align: left;
    cursor: pointer;
  }
  .mlib-row:active {
    background: var(--spotibai-quinary, rgb(246 237 233 / 0.06));
  }
  .mlib-row img,
  .mlib-art-fallback,
  .mlib-liked-art {
    width: 52px;
    height: 52px;
    flex: none;
    border-radius: 8px;
    object-fit: cover;
    display: grid;
    place-items: center;
  }
  .mlib-art-fallback {
    background: var(--spotibai-panel-elevated, #211d1b);
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .mlib-liked-art {
    background: linear-gradient(135deg, #4f35f3 0%, #8de5cf 100%);
    color: #fff;
  }
  .mlib-round {
    border-radius: 50% !important;
  }
  .mlib-meta {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .mlib-meta strong,
  .mlib-meta small {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mlib-meta strong {
    font-size: 14.5px;
    font-weight: 600;
  }
  .mlib-meta small {
    font-size: 12.5px;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .mlib-banner {
    margin: 4px 4px 8px;
    padding: 8px 12px;
    border-radius: 10px;
    border: 1px solid var(--spotibai-line, rgb(246 237 233 / 0.09));
    background: var(--spotibai-panel, #191615);
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
    font-size: 12.5px;
    line-height: 1.35;
  }
  .mlib-state {
    padding: 36px 16px;
    text-align: center;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
    font-size: 14px;
  }
  .mlib-retry,
  .mlib-more {
    margin: 12px auto 0;
    display: block;
    padding: 9px 18px;
    border-radius: 999px;
    border: 1px solid var(--spotibai-line-strong, rgb(246 237 233 / 0.16));
    background: var(--spotibai-panel-elevated, #211d1b);
    color: var(--spotibai-primary, #f6ede9);
    font: 600 13px/1 var(--spotibai-font, system-ui, sans-serif);
    cursor: pointer;
  }
</style>
