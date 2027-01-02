<script lang="ts">
  import { House, ArrowDownToLine, Compass } from "@lucide/svelte";
  import MobileDock from "./MobileDock.svelte";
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

  let track = $state<SpotifyTrackState>(readSpotifyState());
  let displaySec = $state(0);
  let prevSnapshot: SpotifyTrackState | undefined;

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
      const bar =
        document.querySelector('[data-testid="now-playing-bar"]') ??
        document.querySelector('[data-spotibai-native-mini="true"]');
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
    const target = document.querySelector<HTMLElement>(
      '#global-nav-bar [data-testid="home-button"], #global-nav-bar a[href="/"], [data-spotibai-native-nav="true"] a[href="/"], [data-spotibai-native-nav="true"] button[aria-label="Home" i]',
    );
    if (target) target.click();
    else if (path !== "/") location.assign("/");
  }

  function discover() {
    expandDock();
    dismiss();
    const input = document.querySelector<HTMLInputElement>('#global-nav-bar [data-testid="search-input"]');
    const browse = document.querySelector<HTMLElement>('#global-nav-bar [data-testid="browse-button"]');
    const mobileSearch = document.querySelector<HTMLElement>(
      '[data-spotibai-native-nav="true"] a[href="/search"], [data-spotibai-native-nav="true"] button[aria-label="Search" i]',
    );
    if (!mobile && browse) browse.click();
    else if (input) input.focus();
    else if (mobileSearch) mobileSearch.click();
    else location.assign("/search");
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

  function onOpenConnect(event: MouseEvent) {
    event.stopPropagation();
    if (downloads) toggleDownloads();
    if (library) toggleLibrary();
    spotifyControls.openConnect();
  }
</script>

{#if mobile}
  <MobileDock
    {collapsed}
    {library}
    {downloads}
    {count}
    {path}
    {browsing}
    {searching}
    {tab}
    {activeTab}
    {track}
    {progress}
    onHome={home}
    onDiscover={discover}
    {toggleLibrary}
    {toggleDownloads}
    {expandDock}
    {openFullscreen}
    {onOpenConnect}
    {onTogglePlay}
    {onNext}
  />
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
  @media (prefers-reduced-motion: reduce) {
    .spotibai-nav button,
    .spotibai-brand {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
