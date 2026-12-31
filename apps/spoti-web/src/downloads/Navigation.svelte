<script lang="ts">
  import {
    House,
    Search,
    Library,
    ArrowDownToLine,
    Compass,
    Play,
    Pause,
    SkipForward,
  } from "@lucide/svelte";
  import { tick } from "svelte";
  import {
    readSpotifyState,
    spotifyControls,
    type SpotifyTrackState,
  } from "../player/spotifyState";

  interface Props {
    mobile: boolean;
    collapsed: boolean;
    library: boolean;
    downloads: boolean;
    count: number;
    path: string;
    toggleLibrary: () => void;
    toggleDownloads: () => void;
    dismiss: () => void;
    expandDock: () => void;
    openFullscreen: () => void;
  }

  let {
    mobile,
    collapsed,
    library,
    downloads,
    count,
    path,
    toggleLibrary,
    toggleDownloads,
    dismiss,
    expandDock,
    openFullscreen,
  }: Props = $props();

  const browsing = $derived(!downloads && !library);
  const searching = $derived(path.startsWith("/search"));
  const tab = $derived(downloads ? 2 : library ? 1 : searching ? -1 : 0);
  let lastTab = $state(0);
  const activeTab = $derived(tab < 0 ? lastTab : tab);

  let tabList = $state<HTMLDivElement | undefined>();
  let track = $state<SpotifyTrackState>(readSpotifyState());
  let displaySec = $state(0);
  let prevSnapshot: SpotifyTrackState | undefined;
  let startY = 0;

  const progress = $derived(
    track.hasTrack && track.durationSec > 0
      ? Math.min(1, Math.max(0, displaySec / track.durationSec))
      : 0,
  );

  $effect(() => {
    if (tab >= 0) lastTab = tab;
  });

  function syncTrack(): void {
    const next = readSpotifyState(prevSnapshot);
    prevSnapshot = next;
    const dur = Math.max(0, next.durationSec);
    const since =
      next.playing && Number.isFinite(next.sampledAtMs)
        ? Math.min(1.5, Math.max(0, (performance.now() - next.sampledAtMs) / 1000))
        : 0;
    const smooth = next.positionSec + since;
    displaySec = dur > 0 ? Math.min(dur, smooth) : smooth;

    if (
      track.hasTrack !== next.hasTrack ||
      track.key !== next.key ||
      track.playing !== next.playing ||
      track.positionSec !== next.positionSec ||
      track.durationSec !== next.durationSec ||
      track.artistText !== next.artistText
    ) {
      track = next;
    }
  }

  $effect(() => {
    if (!mobile) return;
    syncTrack();
    let observedBar: Element | null = null;
    const observer = new MutationObserver(syncTrack);
    const attach = () => {
      const bar = document.querySelector('[data-testid="now-playing-bar"]');
      if (bar && bar !== observedBar) {
        observer.disconnect();
        observedBar = bar;
        observer.observe(bar, {
          childList: true,
          subtree: true,
          attributes: true,
          attributeFilter: ["aria-label", "aria-checked", "aria-pressed", "src", "value"],
        });
      }
    };
    attach();
    const timer = window.setInterval(() => {
      attach();
      syncTrack();
    }, 300);
    return () => {
      observer.disconnect();
      window.clearInterval(timer);
    };
  });

  function home() {
    expandDock();
    dismiss();
    const target = document.querySelector<HTMLElement>('#global-nav-bar [data-testid="home-button"], #global-nav-bar a[href="/"]');
    if (target) target.click();
    else if (path !== "/") location.assign("/");
  }

  function discover() {
    expandDock();
    dismiss();
    const input = document.querySelector<HTMLInputElement>('#global-nav-bar [data-testid="search-input"]');
    const browse = document.querySelector<HTMLElement>('#global-nav-bar [data-testid="browse-button"]');
    if (!mobile && browse) browse.click();
    else if (input) input.focus();
    else location.assign("/search");
  }

  async function onExpandDock(event: MouseEvent) {
    expandDock();
    if (event.detail === 0) {
      await tick();
      tabList?.querySelectorAll("button")[activeTab]?.focus();
    }
  }

  function onTogglePlay(event: MouseEvent) {
    event.stopPropagation();
    track = { ...track, playing: !track.playing, sampledAtMs: performance.now() };
    spotifyControls.togglePlay();
    window.setTimeout(syncTrack, 120);
    window.setTimeout(syncTrack, 350);
  }

  function onNext(event: MouseEvent) {
    event.stopPropagation();
    spotifyControls.skip(1);
    window.setTimeout(syncTrack, 150);
    window.setTimeout(syncTrack, 450);
  }
</script>

{#if mobile}
  <!-- Mobile collapsible dock + single-row glass mini-player matching apps/red -->
  <div
    class="ot-spotibai-dock"
    data-collapsed={collapsed}
    style:--tab-i={activeTab}
  >
    {#if track.hasTrack}
      <section
        class="ot-mini"
        aria-label="Mini player"
        onpointerdown={(e) => (startY = e.clientY)}
        onpointerup={(e) => {
          if (startY - e.clientY > 30) openFullscreen();
        }}
      >
        <button
          type="button"
          class="ot-mini-track"
          aria-label="Open player: {track.title}"
          onclick={openFullscreen}
        >
          {#if track.artworkUrl}
            <img src={track.artworkUrl} alt="" referrerpolicy="no-referrer" />
          {:else}
            <span class="ot-mini-art-fallback" aria-hidden="true">♪</span>
          {/if}
          {#key track.key}
            <span class="ot-mini-meta">
              <strong>{track.title}</strong>
              <small>{track.artistText || "Spotify"}</small>
            </span>
          {/key}
        </button>
        <button
          type="button"
          class="ot-mini-btn ot-mini-play"
          aria-label={track.playing ? "Pause" : "Play"}
          onclick={onTogglePlay}
        >
          {#if track.playing}
            <Pause size={18} fill="currentColor" strokeWidth={1.8} />
          {:else}
            <Play size={18} fill="currentColor" strokeWidth={1.8} class="ot-play-nudge" />
          {/if}
        </button>
        <button
          type="button"
          class="ot-mini-btn ot-mini-next"
          aria-label="Next"
          onclick={onNext}
        >
          <SkipForward size={18} fill="currentColor" strokeWidth={1.6} />
        </button>
        <span class="ot-mini-progress" aria-hidden="true">
          <span class="ot-mini-progress-fill" style:transform={`scaleX(${progress})`}></span>
        </span>
      </section>
    {/if}

    <nav class="ot-dock-pill-bar" aria-label="Spotibai">
      <div class="ot-dock-tabs" id="spotibai-dock-tabs" bind:this={tabList} inert={collapsed}>
        <span
          class="ot-dock-active"
          data-hidden={tab < 0 || undefined}
          aria-hidden="true"
        ></span>
        <button
          type="button"
          data-active={activeTab === 0 || undefined}
          aria-label="Home"
          aria-current={browsing && path === "/" ? "page" : undefined}
          onclick={home}
        >
          <House /><span>Home</span>
        </button>
        <button
          type="button"
          data-active={activeTab === 1 || undefined}
          aria-label="Library"
          aria-expanded={library}
          aria-current={library ? "page" : undefined}
          onclick={() => {
            expandDock();
            toggleLibrary();
          }}
        >
          <Library /><span>Library</span>
        </button>
        <button
          type="button"
          data-active={activeTab === 2 || undefined}
          aria-label="Downloads"
          aria-controls="spotibai-downloads-host"
          aria-expanded={downloads}
          aria-current={downloads ? "page" : undefined}
          onclick={() => {
            expandDock();
            toggleDownloads();
          }}
        >
          <ArrowDownToLine /><span>Downloads</span>
          {#if count > 0}<small>{count}</small>{/if}
        </button>
      </div>
      {#if collapsed}
        <button
          type="button"
          class="ot-dock-expand"
          aria-label="Show navigation"
          aria-expanded="false"
          aria-controls="spotibai-dock-tabs"
          onclick={onExpandDock}
        ></button>
      {/if}
    </nav>

    <button
      type="button"
      class="ot-dock-search-btn"
      aria-label="Search"
      aria-current={browsing && searching ? "page" : undefined}
      onclick={discover}
    >
      <Search />
    </button>
  </div>
{:else}
  <div class="spotibai-sidebar-head">
    <button type="button" class="spotibai-brand" aria-label="Spotibai Home" onclick={home}>
      <span class="spotibai-mark" aria-hidden="true">
        <svg viewBox="0 0 32 32" fill="none">
          <rect width="32" height="32" rx="8" fill="currentColor" />
          <path stroke="#07190e" stroke-linecap="round" stroke-width="2.6" d="M6.8 14v4m4.6-9v14M16 6v20m4.6-16v12m4.6-9v6" />
        </svg>
      </span>
      <span class="spotibai-wordmark">Spotibai</span>
    </button>
  </div>

  <nav class="spotibai-nav" aria-label="Spotibai">
    <button type="button" aria-label="Home" aria-current={browsing && path === "/" ? "page" : undefined} onclick={home}>
      <House /><span>Home</span>
    </button>
    <button type="button" aria-label="Browse" aria-current={browsing && searching ? "page" : undefined} onclick={discover}>
      <Compass /><span>Browse</span>
    </button>
    <button type="button" aria-label="Downloads" aria-controls="spotibai-downloads-host" aria-expanded={downloads} onclick={toggleDownloads}>
      <ArrowDownToLine /><span>Downloads</span>
      {#if count > 0}<small>{count}</small>{/if}
    </button>
  </nav>
{/if}

<style>
  /* ---- Desktop Sidebar Head & Nav (apps/ytm style + Spotify green icons) ---- */
  .spotibai-sidebar-head {
    display: flex;
    align-items: center;
    padding: 12px 12px 6px;
  }
  .spotibai-brand {
    display: inline-flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 6px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--spotibai-primary);
    font: 650 16px/1 var(--spotibai-font);
    letter-spacing: -0.025em;
    cursor: pointer;
    transition: background-color 120ms var(--spotibai-ease);
  }
  .spotibai-brand:hover {
    background: var(--spotibai-quinary);
  }
  .spotibai-brand:focus-visible {
    outline: 2px solid var(--spotibai-green);
    outline-offset: 1px;
  }
  .spotibai-mark {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    color: var(--spotibai-green);
    flex: none;
  }
  .spotibai-mark svg {
    width: 24px;
    height: 24px;
    display: block;
  }

  .spotibai-nav {
    display: grid;
    gap: 2px;
    font: 500 13.5px/1.3 var(--spotibai-font);
    margin: 4px 10px 8px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--spotibai-line);
  }
  .spotibai-nav button {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px;
    background: transparent;
    color: var(--spotibai-secondary);
    font: inherit;
    border: 0;
    border-radius: 8px;
    cursor: pointer;
    transition: background-color 120ms var(--spotibai-ease), color 120ms var(--spotibai-ease);
  }
  .spotibai-nav button :global(svg) {
    width: 17px;
    height: 17px;
    stroke-width: 1.9;
    color: var(--spotibai-green);
    flex: none;
  }
  .spotibai-nav button:hover {
    background: var(--spotibai-quinary);
    color: var(--spotibai-primary);
  }
  .spotibai-nav button:is([aria-current], [aria-expanded="true"]) {
    background: var(--spotibai-quaternary);
    color: var(--spotibai-primary);
    font-weight: 600;
  }
  .spotibai-nav button:focus-visible {
    outline: 2px solid var(--spotibai-green);
    outline-offset: 1px;
  }
  .spotibai-nav small {
    margin-left: auto;
    padding: 2px 7px;
    background: var(--spotibai-green);
    color: var(--spotibai-green-ink);
    border-radius: 999px;
    font: 700 11px/1.15 var(--spotibai-font);
    font-variant-numeric: tabular-nums;
  }

  @container (width < 175px) {
    .spotibai-sidebar-head { justify-content: center; padding-inline: 0; }
    .spotibai-wordmark { display: none; }
    .spotibai-nav { margin-inline: 6px; }
    .spotibai-nav button { justify-content: center; padding: 0; }
    .spotibai-nav span { display: none; }
    .spotibai-nav small { position: absolute; top: 1px; right: 1px; padding: 1px 5px; font-size: 10px; }
  }

  /* ---- Mobile Collapsible Dock + Single-Row Mini-Player (matching apps/red) ---- */
  .ot-spotibai-dock {
    --dock-size: 62px;
    --compact-size: 54px;
    --dock-gap: 10px;
    --dock-inset: 5px;
    --dock-shift: 280ms cubic-bezier(0.22, 1, 0.36, 1);
    position: relative;
    width: 100%;
    height: 0;
    container-type: inline-size;
    pointer-events: none;
  }
  .ot-spotibai-dock > * {
    pointer-events: auto;
  }
  .ot-spotibai-dock button {
    -webkit-tap-highlight-color: transparent;
    touch-action: manipulation;
  }
  .ot-mini,
  .ot-dock-pill-bar,
  .ot-dock-search-btn {
    position: absolute;
    height: var(--dock-size);
    border-radius: 999px;
    border: 1px solid var(--spotibai-line-strong);
    background: var(--spotibai-glass);
    box-shadow: 0 10px 28px rgb(0 0 0 / 0.45), inset 0 1px 0 rgb(255 255 255 / 0.08);
    -webkit-backdrop-filter: saturate(190%) blur(32px);
    backdrop-filter: saturate(190%) blur(32px);
    contain: layout style;
    will-change: width, height, left, bottom;
    transition:
      width var(--dock-shift),
      height var(--dock-shift),
      left var(--dock-shift),
      bottom var(--dock-shift),
      color 180ms ease,
      background-color 180ms ease;
  }
  .ot-spotibai-dock[data-collapsed="true"] > :is(.ot-mini, .ot-dock-pill-bar, .ot-dock-search-btn) {
    height: var(--compact-size);
  }

  /* Single-row glass mini-player pill */
  .ot-mini {
    bottom: calc(var(--dock-size) + var(--dock-gap));
    left: 0;
    width: 100%;
    display: flex;
    align-items: center;
    padding: 8px;
    gap: 4px;
    overflow: hidden;
    box-sizing: border-box;
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-mini {
    bottom: 0;
    left: calc(var(--compact-size) + var(--dock-gap));
    width: calc(100% - 2 * (var(--compact-size) + var(--dock-gap)));
    padding: 6px 7px;
    gap: 2px;
  }
  :global(body:has(#spotibai-downloads-host .mini-player)) .ot-mini {
    display: none;
  }
  .ot-mini-track {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--spotibai-primary);
    text-align: left;
    cursor: pointer;
    transition: opacity 140ms ease, transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .ot-mini-track:active {
    opacity: 0.82;
    transform: scale(0.985);
  }
  .ot-mini-track img,
  .ot-mini-art-fallback {
    width: 44px;
    height: 44px;
    flex-shrink: 0;
    border-radius: 14px;
    object-fit: cover;
    display: grid;
    place-items: center;
    background: var(--spotibai-quaternary);
    color: var(--spotibai-secondary);
    transition: width var(--dock-shift), height var(--dock-shift), border-radius var(--dock-shift);
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-mini-track img,
  .ot-spotibai-dock[data-collapsed="true"] .ot-mini-art-fallback {
    width: 38px;
    height: 38px;
    border-radius: 12px;
  }
  .ot-mini-meta {
    min-width: 0;
    display: block;
    animation: spotibai-mini-swap 240ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes spotibai-mini-swap {
    from {
      opacity: 0;
      transform: translateY(5px);
    }
  }
  .ot-mini-meta strong,
  .ot-mini-meta small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ot-mini-meta strong {
    font: 600 13.5px/1.25 var(--spotibai-font);
    color: var(--spotibai-primary);
  }
  .ot-mini-meta small {
    font: 500 12px/1.2 var(--spotibai-font);
    color: var(--spotibai-secondary);
    margin-top: 2px;
  }
  .ot-mini-btn {
    flex: 0 0 40px;
    height: 40px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--spotibai-primary);
    cursor: pointer;
    transition:
      background-color 140ms ease,
      transform 120ms cubic-bezier(0.22, 1, 0.36, 1),
      width var(--dock-shift),
      height var(--dock-shift),
      flex-basis var(--dock-shift);
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-mini-btn {
    flex-basis: 34px;
    height: 34px;
  }
  .ot-mini-btn:active {
    transform: scale(0.88);
    background: var(--spotibai-quaternary);
  }
  .ot-mini-play {
    box-shadow: inset 0 0 0 1.5px var(--spotibai-line-strong);
  }
  .ot-mini-play :global(.ot-play-nudge) {
    transform: translateX(1px);
  }
  .ot-mini-progress {
    position: absolute;
    inset-inline: 22px;
    bottom: 3px;
    height: 2px;
    border-radius: 999px;
    background: var(--spotibai-quaternary);
    overflow: hidden;
    pointer-events: none;
  }
  .ot-mini-progress-fill {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 999px;
    background: var(--spotibai-green);
    transform-origin: left;
    transition: transform 280ms linear;
  }

  /* Collapsible 3-tab bottom navigation pill */
  .ot-dock-pill-bar {
    --open-width: calc(100cqw - var(--dock-size) - var(--dock-gap));
    --tab-width: calc((var(--open-width) - 2 * var(--dock-inset)) / 3);
    bottom: 0;
    left: 0;
    width: var(--open-width);
    overflow: hidden;
    box-sizing: border-box;
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar {
    width: var(--compact-size);
  }
  .ot-dock-tabs {
    position: absolute;
    inset-block: var(--dock-inset);
    left: var(--dock-inset);
    width: calc(3 * var(--tab-width));
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    transition: left var(--dock-shift);
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-tabs {
    left: calc(var(--compact-size) / 2 - (var(--tab-i, 0) + 0.5) * var(--tab-width));
  }
  .ot-dock-active {
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0;
    width: calc(100% / 3);
    border-radius: 999px;
    background: var(--spotibai-quaternary);
    transform: translateX(calc(var(--tab-i, 0) * 100%));
    transition: transform var(--dock-shift), opacity 180ms ease;
    pointer-events: none;
  }
  .ot-dock-active[data-hidden="true"],
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-active {
    opacity: 0;
  }
  .ot-dock-pill-bar button:not(.ot-dock-expand) {
    position: relative;
    z-index: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 2px;
    padding: 0;
    border: 0;
    border-radius: 999px;
    background: transparent;
    color: var(--spotibai-secondary);
    font: 600 10.5px/1.15 var(--spotibai-font);
    cursor: pointer;
    transition:
      color 180ms ease,
      opacity 180ms ease,
      gap var(--dock-shift),
      transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .ot-dock-pill-bar button:not(.ot-dock-expand) span {
    max-height: 14px;
    overflow: hidden;
    transition: opacity 160ms ease, max-height var(--dock-shift);
  }
  .ot-dock-pill-bar button:not(.ot-dock-expand):active {
    transform: scale(0.94);
  }
  .ot-dock-pill-bar button:not(.ot-dock-expand) :global(svg) {
    width: 20px;
    height: 20px;
    stroke-width: 1.9;
  }
  .ot-dock-pill-bar button:not(.ot-dock-expand):is([aria-current], [aria-expanded="true"]) {
    color: var(--spotibai-green);
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar button:not(.ot-dock-expand) {
    gap: 0;
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar button:not(.ot-dock-expand):not([data-active]),
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar button:not(.ot-dock-expand) span,
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar small {
    opacity: 0;
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-pill-bar button:not(.ot-dock-expand) span {
    max-height: 0;
  }
  .ot-dock-expand {
    position: absolute;
    inset: 0;
    z-index: 2;
    border: 0;
    border-radius: inherit;
    background: transparent;
    cursor: pointer;
  }
  .ot-dock-pill-bar button:focus-visible,
  .ot-dock-search-btn:focus-visible,
  .ot-mini-track:focus-visible,
  .ot-mini-btn:focus-visible {
    outline: 2px solid var(--spotibai-green);
    outline-offset: 2px;
  }
  .ot-dock-pill-bar small {
    position: absolute;
    top: 4px;
    right: max(6px, 14%);
    padding: 1px 5px;
    border-radius: 999px;
    background: var(--spotibai-green);
    color: var(--spotibai-green-ink);
    font: 700 10px/1.2 var(--spotibai-font);
    font-variant-numeric: tabular-nums;
    pointer-events: none;
    transition: opacity 160ms ease;
  }

  /* Circular Search button */
  .ot-dock-search-btn {
    bottom: 0;
    right: 0;
    width: var(--dock-size);
    display: grid;
    place-items: center;
    padding: 0;
    color: var(--spotibai-secondary);
    cursor: pointer;
    box-sizing: border-box;
  }
  .ot-spotibai-dock[data-collapsed="true"] .ot-dock-search-btn {
    width: var(--compact-size);
  }
  .ot-dock-search-btn :global(svg) {
    width: 22px;
    height: 22px;
    stroke-width: 1.9;
  }
  .ot-dock-search-btn:active {
    transform: scale(0.92);
  }
  .ot-dock-search-btn[aria-current] {
    color: var(--spotibai-green);
    background: rgb(42 38 35 / 0.9);
  }

  @media (max-width: 380px) {
    .ot-spotibai-dock {
      --dock-size: 58px;
      --compact-size: 48px;
      --dock-gap: 8px;
      --dock-inset: 4px;
    }
    .ot-spotibai-dock[data-collapsed="true"] .ot-mini {
      padding: 5px 6px;
    }
    .ot-spotibai-dock[data-collapsed="true"] .ot-mini-track {
      gap: 6px;
    }
    .ot-spotibai-dock[data-collapsed="true"] .ot-mini-track img,
    .ot-spotibai-dock[data-collapsed="true"] .ot-mini-art-fallback {
      width: 34px;
      height: 34px;
      border-radius: 10px;
    }
    .ot-dock-pill-bar button:not(.ot-dock-expand) {
      font-size: 10px;
    }
    .ot-dock-pill-bar button:not(.ot-dock-expand) :global(svg) {
      width: 19px;
      height: 19px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ot-spotibai-dock {
      --dock-shift: 0s;
    }
    .ot-mini,
    .ot-mini *,
    .ot-dock-pill-bar,
    .ot-dock-pill-bar *,
    .ot-dock-search-btn,
    .spotibai-nav button,
    .spotibai-brand {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
