<script lang="ts">
  import { House, Search, Library, ArrowDownToLine } from "@lucide/svelte";
  import { tick } from "svelte";
  import MobileMiniPlayer from "./MobileMiniPlayer.svelte";
  import type { SpotifyTrackState } from "../player/spotifyState";

  interface Props {
    collapsed: boolean;
    library: boolean;
    downloads: boolean;
    count: number;
    path: string;
    browsing: boolean;
    searching: boolean;
    tab: number;
    activeTab: number;
    track: SpotifyTrackState;
    progress: number;
    onHome: () => void;
    onDiscover: () => void;
    toggleLibrary: () => void;
    toggleDownloads: () => void;
    expandDock: () => void;
    openFullscreen: () => void;
    onOpenConnect: (event: MouseEvent) => void;
    onTogglePlay: (event: MouseEvent) => void;
    onNext: (event: MouseEvent) => void;
  }

  let {
    collapsed,
    library,
    downloads,
    count,
    path,
    browsing,
    searching,
    tab,
    activeTab,
    track,
    progress,
    onHome,
    onDiscover,
    toggleLibrary,
    toggleDownloads,
    expandDock,
    openFullscreen,
    onOpenConnect,
    onTogglePlay,
    onNext,
  }: Props = $props();

  let tabList = $state<HTMLDivElement | undefined>();

  async function onExpandDock(event: MouseEvent) {
    expandDock();
    if (event.detail === 0) {
      await tick();
      tabList?.querySelectorAll("button")[activeTab]?.focus();
    }
  }
</script>

<div class="ot-spotibai-dock" data-collapsed={collapsed} style:--tab-i={activeTab}>
  {#if track.hasTrack}
    <MobileMiniPlayer
      {track}
      {progress}
      onOpenFullscreen={openFullscreen}
      {onOpenConnect}
      {onTogglePlay}
      {onNext}
    />
  {/if}

  <nav class="ot-dock-pill-bar" aria-label="Spotibai">
    <div class="ot-dock-tabs" id="spotibai-dock-tabs" bind:this={tabList} inert={collapsed}>
      <span class="ot-dock-active" data-hidden={tab < 0 || undefined} aria-hidden="true"></span>
      <button
        type="button"
        data-active={activeTab === 0 || undefined}
        aria-label="Home"
        aria-current={browsing && path === "/" ? "page" : undefined}
        onclick={onHome}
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
    onclick={onDiscover}
  >
    <Search />
  </button>
</div>

<style>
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
  .ot-spotibai-dock > :global(*) {
    pointer-events: auto;
  }
  .ot-spotibai-dock button {
    -webkit-tap-highlight-color: transparent;
    touch-action: manipulation;
  }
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
  .ot-spotibai-dock[data-collapsed="true"] > :is(.ot-dock-pill-bar, .ot-dock-search-btn) {
    height: var(--compact-size);
  }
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
  .ot-dock-search-btn:focus-visible {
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
    .ot-dock-pill-bar,
    .ot-dock-pill-bar *,
    .ot-dock-search-btn {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
