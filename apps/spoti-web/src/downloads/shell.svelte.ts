import { mount } from "svelte";
import { createPlayerBarIconSync } from "../player/playerBarIcons";
import Navigation from "./Navigation.svelte";
import baseCss from "./styles/base.css?inline";
import downloadsBaseCss from "./styles/downloadsBase.css?inline";
import downloadsPlayerCss from "./styles/downloadsPlayer.css?inline";
import downloadsViewsCss from "./styles/downloadsViews.css?inline";
import layoutCss from "./styles/layout.css?inline";
import mobileCss from "./styles/mobile.css?inline";
import topbarCss from "./styles/topbar.css?inline";

const theme = [
  baseCss,
  topbarCss,
  layoutCss,
  mobileCss,
  downloadsBaseCss,
  downloadsViewsCss,
  downloadsPlayerCss,
].join("\n");

export function installTheme() {
  if (!document.documentElement || document.getElementById("spotibai-theme"))
    return;
  const style = document.createElement("style");
  style.id = "spotibai-theme";
  style.textContent = theme;
  (document.head ?? document.documentElement).append(style);
}

export function createShell(
  downloadsOpen: () => boolean,
  activeCount: () => number,
  openDownloads: () => void,
  closeDownloads: () => void,
  toggleFullscreen: () => void,
) {
  const narrow = matchMedia("(max-width: 799px)");
  let mobile = $state(narrow.matches);
  let collapsed = $state(false);
  let library = $state(false);
  let path = $state(location.pathname);
  const host = document.createElement("div");
  host.id = "spotibai-navigation";

  const DOCK_SCROLL_THRESHOLD = 44;
  const lastScrollTop = new WeakMap<EventTarget, number>();
  let scrollRun = 0;

  function expandDock() {
    collapsed = false;
    scrollRun = 0;
  }

  function setLibrary(open: boolean) {
    library = open;
    document.documentElement.toggleAttribute("data-spotibai-library", open);
    if (open) expandDock();
  }

  function closeRightPanel() {
    if (!mobile) return;
    const panelEl = document.getElementById("Desktop_PanelContainer_Id");
    if (!panelEl) return;
    const right = panelEl.closest<HTMLElement>(".Root > div > div");
    if (right?.hasAttribute("data-spotibai-rail")) return;
    const closeBtn = panelEl.querySelector<HTMLButtonElement>(
      '[data-testid="panel-close-button"], [data-testid*="close" i], button[aria-label*="Close" i], button[aria-label*="Hide" i]',
    );
    if (closeBtn) {
      closeBtn.click();
      return;
    }
    const activeToggle = document.querySelector<HTMLButtonElement>(
      '[data-testid="now-playing-bar"] :is([data-testid="control-button-queue"], [data-testid="control-button-npv"], [data-testid="lyrics-button"]):is([data-active="true"], [aria-pressed="true"])',
    );
    activeToggle?.click();
  }

  function hasOpenRightPanel(): boolean {
    if (!mobile) return false;
    const panelEl = document.getElementById("Desktop_PanelContainer_Id");
    if (!panelEl) return false;
    const right = panelEl.closest<HTMLElement>(".Root > div > div");
    return Boolean(right && !right.hasAttribute("data-spotibai-rail"));
  }

  function handleBack(): boolean {
    if (downloadsOpen() || library || hasOpenRightPanel()) {
      dismiss();
      return true;
    }
    return false;
  }

  window.__spotibaiHandleBack = handleBack;

  function dismiss() {
    setLibrary(false);
    closeRightPanel();
    if (downloadsOpen()) closeDownloads();
  }

  mount(Navigation, {
    target: host,
    props: {
      get path() {
        return path;
      },
      get mobile() {
        return mobile;
      },
      get collapsed() {
        return collapsed;
      },
      get library() {
        return library;
      },
      get downloads() {
        return downloadsOpen();
      },
      get count() {
        return activeCount();
      },
      dismiss,
      expandDock,
      openFullscreen: toggleFullscreen,
      toggleDownloads() {
        setLibrary(false);
        closeRightPanel();
        if (downloadsOpen()) closeDownloads();
        else openDownloads();
      },
      toggleLibrary() {
        if (downloadsOpen()) closeDownloads();
        if (!library) closeRightPanel();
        setLibrary(!library);
      },
    },
  });

  let artwork = "";
  function syncArtwork() {
    // Paint a blurred copy of the displayed cover. No canvas reads or extra API requests.
    const cover =
      document.querySelector<HTMLImageElement>(
        "#spotibai-downloads-host .mini-player img",
      ) ??
      document.querySelector<HTMLImageElement>(
        '[data-testid="now-playing-bar"] img',
      ) ??
      document.querySelector<HTMLImageElement>(
        '#main-view [data-testid="entity-image"] img, #main-view img[data-testid="card-image"]',
      );
    const src = cover?.currentSrc || cover?.src || "";
    if (artwork === src) return;
    artwork = src;
    document.documentElement.style.setProperty(
      "--spotibai-art",
      src.startsWith("https://") ? `url(${JSON.stringify(src)})` : "none",
    );
  }

  let panel: HTMLElement | undefined;

  function isRightPanelRail(right: HTMLElement): boolean {
    const panelEl = right.querySelector<HTMLElement>("#Desktop_PanelContainer_Id");
    if (!panelEl || panelEl.childElementCount === 0 || !panelEl.textContent?.trim()) {
      return true;
    }
    // Check Spotify's own panel-width vars / inline widths before our mobile full-width override
    let maxDeclaredWidth = -1;
    for (const el of [right, panelEl]) {
      const cs = getComputedStyle(el);
      for (const prop of ["--panel-width", "--right-sidebar-width"]) {
        const raw = cs.getPropertyValue(prop).trim();
        if (raw) {
          const px = Number.parseFloat(raw);
          if (Number.isFinite(px)) maxDeclaredWidth = Math.max(maxDeclaredWidth, px);
        }
      }
      if (el.style.width.endsWith("px")) {
        const px = Number.parseFloat(el.style.width);
        if (Number.isFinite(px) && px <= 60) return true;
      }
    }
    if (maxDeclaredWidth >= 0 && maxDeclaredWidth <= 60) return true;
    if (!mobile || right.hasAttribute("data-spotibai-rail")) {
      const w = Math.max(
        right.getBoundingClientRect().width,
        panelEl.getBoundingClientRect().width,
      );
      if (w <= 60) return true;
    }
    if (mobile) {
      const body = panelEl.querySelector<HTMLElement>(
        'aside, [data-testid="queue-page"], [data-testid="NPV_Panel_OpenDiv"], [role="list"], h1, h2, h3',
      );
      if (!body || body.getAttribute("aria-hidden") === "true" || getComputedStyle(body).display === "none") {
        return true;
      }
    }
    return false;
  }

  function syncRightPanel(right: HTMLElement | undefined) {
    if (!right) return;
    right.toggleAttribute("data-spotibai-rail", isRightPanelRail(right));
  }

  const panelSize = new ResizeObserver(([entry]) => {
    if (entry.target instanceof HTMLElement) {
      syncRightPanel(entry.target);
    }
  });

  function syncHistoryNav() {
    const navBar = document.getElementById("global-nav-bar");
    if (!navBar || mobile) {
      document.getElementById("spotibai-history-nav")?.remove();
      return;
    }
    if (document.getElementById("spotibai-history-nav")) return;
    const wrap = document.createElement("div");
    wrap.id = "spotibai-history-nav";
    const back = document.createElement("button");
    back.type = "button";
    back.setAttribute("aria-label", "Back");
    back.title = "Back (Alt+Left)";
    back.innerHTML =
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 18-6-6 6-6"/></svg>';
    back.addEventListener("click", () => {
      if (!handleBack()) history.back();
    });
    const fwd = document.createElement("button");
    fwd.type = "button";
    fwd.setAttribute("aria-label", "Forward");
    fwd.title = "Forward (Alt+Right)";
    fwd.innerHTML =
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></svg>';
    fwd.addEventListener("click", () => history.forward());
    wrap.append(back, fwd);
    navBar.prepend(wrap);
  }

  function syncFullscreenButton() {
    const bar = document.querySelector<HTMLElement>('[data-testid="now-playing-bar"]');
    if (!bar) return;
    const container =
      bar.querySelector<HTMLElement>('[data-testid="fullscreen-mode-button"]')?.parentElement ??
      bar.querySelector<HTMLElement>('[data-testid="volume-bar"]')?.parentElement ??
      bar.querySelector<HTMLElement>('[data-testid="control-button-queue"]')?.parentElement ??
      bar.querySelector<HTMLElement>("[data-npb-layer] > div:last-child");
    if (!container) return;
    const existing = document.getElementById("spotibai-fullscreen-btn");
    if (existing && existing.parentElement === container) return;
    existing?.remove();

    const btn = document.createElement("button");
    btn.id = "spotibai-fullscreen-btn";
    btn.type = "button";
    btn.setAttribute("data-spotibai-fullscreen-btn", "true");
    btn.setAttribute("aria-label", "Full screen player");
    btn.title = "Full screen";
    btn.innerHTML =
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" y1="3" x2="14" y2="10"/><line x1="3" y1="21" x2="10" y2="14"/></svg>';
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      toggleFullscreen();
    });
    container.append(btn);
  }

  const syncPlayerBarIcons = createPlayerBarIconSync();

  function sync() {
    syncHistoryNav();
    syncFullscreenButton();
    syncPlayerBarIcons();
    const input = document.querySelector<HTMLInputElement>(
      '#global-nav-bar [data-testid="search-input"]',
    );
    if (input?.placeholder === "What do you want to play?")
      input.placeholder = "Search";
    const right =
      document
        .querySelector("#Desktop_PanelContainer_Id")
        ?.closest<HTMLElement>(".Root > div > div") ?? undefined;
    if (right !== panel) {
      panelSize.disconnect();
      panel = right;
      if (panel) panelSize.observe(panel);
    }
    syncRightPanel(panel);
    const sidebar = document.querySelector(
      "#Desktop_LeftSidebar_Id > nav, .Root__nav-bar > nav",
    );
    const target =
      mobile && document.getElementById("main-view") ? document.body : sidebar;
    if (target && host.parentNode !== target) target.prepend(host);
    else if (!target) host.remove();
    if (location.pathname !== path) {
      path = location.pathname;
      expandDock();
      dismiss();
    }
    syncArtwork();
  }

  narrow.addEventListener("change", () => {
    mobile = narrow.matches;
    expandDock();
    setLibrary(false);
    sync();
  });

  document.addEventListener(
    "scroll",
    (e) => {
      if (!mobile) return;
      const target = e.target;
      if (!(target instanceof HTMLElement)) return;
      if (target.scrollHeight <= target.clientHeight + 48) return;
      if (
        target.closest(
          '[data-testid="carousel-scroller"], [role="menu"], #spotibai-fullscreen-host',
        )
      ) {
        return;
      }
      const maxTop = Math.max(0, target.scrollHeight - target.clientHeight);
      const top = Math.min(maxTop, Math.max(0, target.scrollTop));
      const prev = lastScrollTop.get(target) ?? top;
      lastScrollTop.set(target, top);
      const delta = top - prev;
      if (top <= 8) {
        expandDock();
        return;
      }
      if (delta === 0) return;
      if (Math.sign(delta) !== Math.sign(scrollRun)) scrollRun = 0;
      scrollRun += delta;
      if (scrollRun >= DOCK_SCROLL_THRESHOLD) collapsed = true;
      else if (scrollRun <= -DOCK_SCROLL_THRESHOLD) expandDock();
    },
    { capture: true, passive: true },
  );
  document.addEventListener("focusin", (e) => {
    if (
      e.target instanceof Element &&
      e.target.matches('#global-nav-bar [data-testid="search-input"]')
    )
      dismiss();
  });
  document.addEventListener(
    "load",
    (e) => {
      if (
        e.target instanceof HTMLImageElement &&
        e.target.closest(
          '[data-testid="now-playing-bar"], .mini-player, #main-view',
        )
      ) {
        syncArtwork();
      }
    },
    true,
  );
  document.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof Element) || host.contains(e.target)) return;
      if (
        e.target.closest("#global-nav-bar, a[href], [data-spotibai-downloads-item]")
      )
        setLibrary(false);
    },
    true,
  );
  window.addEventListener(
    "keydown",
    (e) => {
      if (e.key === "Escape" && library) setLibrary(false);
      if (
        (e.ctrlKey || e.metaKey) &&
        e.key.toLowerCase() === "k" &&
        !e.altKey &&
        !e.shiftKey
      ) {
        const search = document.querySelector<HTMLInputElement>(
          '#global-nav-bar [data-testid="search-input"]',
        );
        if (!search) return;
        e.preventDefault();
        e.stopPropagation();
        dismiss();
        search.focus();
        search.select();
      }
    },
    true,
  );
  return sync;
}
