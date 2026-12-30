<script lang="ts">
  import { House, Search, Library, ArrowDownToLine, Compass } from "@lucide/svelte";

  interface Props {
    mobile: boolean;
    library: boolean;
    downloads: boolean;
    count: number;
    path: string;
    toggleLibrary: () => void;
    toggleDownloads: () => void;
    dismiss: () => void;
  }

  let { mobile, library, downloads, count, path, toggleLibrary, toggleDownloads, dismiss }: Props = $props();
  const browsing = $derived(!downloads && !library);
  const searching = $derived(path.startsWith("/search"));
  const activeTab = $derived(downloads ? 2 : library ? 1 : searching ? -1 : 0);

  function home() {
    dismiss();
    const target = document.querySelector<HTMLElement>('#global-nav-bar [data-testid="home-button"], #global-nav-bar a[href="/"]');
    if (target) target.click();
    else if (path !== "/") location.assign("/");
  }

  function discover() {
    dismiss();
    const input = document.querySelector<HTMLInputElement>('#global-nav-bar [data-testid="search-input"]');
    const browse = document.querySelector<HTMLElement>('#global-nav-bar [data-testid="browse-button"]');
    if (!mobile && browse) browse.click();
    else if (input) input.focus();
    else location.assign("/search");
  }
</script>

{#if mobile}
  <!-- Mobile split dock matching apps/ytm: 3-tab glass pill + separate circular Search button -->
  <div class="ot-spotibai-dock" style:--tab-i={activeTab < 0 ? 0 : activeTab}>
    <nav class="ot-dock-pill-bar" aria-label="Spotibai">
      <span
        class="ot-dock-active"
        data-hidden={activeTab < 0 || undefined}
        aria-hidden="true"
      ></span>
      <button type="button" aria-label="Home" aria-current={browsing && path === "/" ? "page" : undefined} onclick={home}>
        <House /><span>Home</span>
      </button>
      <button type="button" aria-label="Library" aria-expanded={library} aria-current={library ? "page" : undefined} onclick={toggleLibrary}>
        <Library /><span>Library</span>
      </button>
      <button type="button" aria-label="Downloads" aria-controls="spotibai-downloads-host" aria-expanded={downloads} aria-current={downloads ? "page" : undefined} onclick={toggleDownloads}>
        <ArrowDownToLine /><span>Downloads</span>
        {#if count > 0}<small>{count}</small>{/if}
      </button>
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

  /* ---- Mobile Split Dock (apps/ytm style: 3-tab glass pill + circular Search button) ---- */
  .ot-spotibai-dock {
    --dock-h: 60px;
    --dock-gap: 10px;
    --dock-inset: 5px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--dock-h);
    align-items: center;
    gap: var(--dock-gap);
  }
  .ot-dock-pill-bar,
  .ot-dock-search-btn {
    height: var(--dock-h);
    border-radius: 999px;
    border: 1px solid var(--spotibai-line-strong);
    background: var(--spotibai-glass);
    box-shadow: 0 10px 28px rgb(0 0 0 / 0.45), inset 0 1px 0 rgb(255 255 255 / 0.08);
    -webkit-backdrop-filter: saturate(190%) blur(32px);
    backdrop-filter: saturate(190%) blur(32px);
  }
  .ot-dock-pill-bar {
    position: relative;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    padding: var(--dock-inset);
    overflow: hidden;
  }
  .ot-dock-active {
    position: absolute;
    top: var(--dock-inset);
    bottom: var(--dock-inset);
    left: var(--dock-inset);
    width: calc((100% - 2 * var(--dock-inset)) / 3);
    border-radius: 999px;
    background: var(--spotibai-quaternary);
    transform: translateX(calc(var(--tab-i, 0) * 100%));
    transition: transform 240ms var(--spotibai-ease), opacity 180ms var(--spotibai-ease);
    pointer-events: none;
  }
  .ot-dock-active[data-hidden="true"] {
    opacity: 0;
  }
  .ot-dock-pill-bar button {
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
    transition: color 160ms var(--spotibai-ease), transform 120ms var(--spotibai-ease);
  }
  .ot-dock-pill-bar button:active {
    transform: scale(0.95);
  }
  .ot-dock-pill-bar button :global(svg) {
    width: 20px;
    height: 20px;
    stroke-width: 1.9;
  }
  .ot-dock-pill-bar button:is([aria-current], [aria-expanded="true"]) {
    color: var(--spotibai-green);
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
  }
  .ot-dock-search-btn {
    width: var(--dock-h);
    display: grid;
    place-items: center;
    padding: 0;
    color: var(--spotibai-secondary);
    cursor: pointer;
    transition: color 160ms var(--spotibai-ease), background-color 160ms var(--spotibai-ease), transform 140ms var(--spotibai-ease);
  }
  .ot-dock-search-btn :global(svg) {
    width: 22px;
    height: 22px;
    stroke-width: 1.9;
  }
  .ot-dock-search-btn:active {
    transform: scale(0.95);
  }
  .ot-dock-search-btn[aria-current] {
    color: var(--spotibai-green);
    background: rgb(42 38 35 / 0.9);
  }
  @media (max-width: 360px) {
    .ot-spotibai-dock {
      --dock-h: 56px;
      --dock-gap: 8px;
      --dock-inset: 4px;
    }
    .ot-dock-pill-bar button {
      font-size: 10px;
    }
    .ot-dock-pill-bar button :global(svg) {
      width: 19px;
      height: 19px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ot-dock-active,
    .ot-dock-pill-bar button,
    .ot-dock-search-btn,
    .spotibai-nav button,
    .spotibai-brand {
      transition: none !important;
    }
  }
</style>
