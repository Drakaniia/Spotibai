import { mount } from "svelte";
import WindowControls from "./WindowControls.svelte";

const HOST_ID = "spotibai-win-controls-host";
const CONTROLS_ID = "spotibai-win-controls";
const STYLE_ID = "spotibai-desktop-chrome-css";
const INTERACTIVE_SEL =
  'button, a, input, textarea, select, [role="button"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [contenteditable="true"], #' +
  CONTROLS_ID;

const IS_SPOTIFY = window.location.hostname === "open.spotify.com";

const chromeState = $state({
  maximized: false,
  hasNav: false,
  barHeight: 44,
});

function post(cmd: string): void {
  try {
    window.chrome?.webview?.postMessage(cmd);
  } catch {}
}

const SPOTIFY_CSS = `
  :root {
    --spotibai-controls-w: 126px;
  }

  @media (max-width: 480px) {
    :root {
      --spotibai-controls-w: 112px;
    }
  }

  #global-nav-bar {
    user-select: none;
    -webkit-user-select: none;
  }
  #global-nav-bar input, #global-nav-bar [contenteditable="true"] {
    user-select: text;
    -webkit-user-select: text;
  }

  /* Hide notification bell and listening/friend activity icons */
  #global-nav-bar button[data-testid="whats-new-feed-button"],
  #global-nav-bar button[data-testid="friend-activity-button"],
  #global-nav-bar button[data-testid="friends-activity-button"],
  #global-nav-bar button[aria-label="What's New"],
  #global-nav-bar button[aria-label="Notifications"],
  #global-nav-bar button[aria-label="Friend Activity"],
  #global-nav-bar button[aria-label="Listening Activity"],
  #global-nav-bar button[aria-label*="What's New" i],
  #global-nav-bar button[aria-label*="Listening Activity" i],
  #global-nav-bar button[aria-label*="Friend Activity" i] {
    display: none !important;
  }

  /* Hide Spotify page marketing/legal footer (never the playback now-playing-bar) */
  [data-testid="footer-div"],
  [data-testid="footer"],
  main footer:not([data-testid="now-playing-bar"]),
  .main-view-container footer:not([data-testid="now-playing-bar"]),
  #main-view footer:not([data-testid="now-playing-bar"]) {
    display: none !important;
  }

  /* Hide "Connect to a device" button in the playback bar */
  [data-testid="now-playing-bar"] button[aria-label="Connect to a device"],
  [data-testid="now-playing-bar"] button[aria-label*="Connect to a device" i],
  [data-testid="now-playing-bar"] [data-testid="device-picker-wrapper"],
  [data-testid="now-playing-bar"] button[data-testid="control-button-connect"] {
    display: none !important;
  }

  /* Hide external account-menu links blocked by spotibai */
  [role="menu"] li:has(> a[href*="spotify.com/account"]),
  [role="menu"] li:has(> a[href*="spotify.com/premium"]),
  [role="menu"] li:has(> a[href*="support.spotify.com"]),
  [role="menu"] li:has(> a[href*="spotify.com/download"]),
  [role="menu"] li:has(> a[href^="/download"]),
  [role="menu"] li:has(> a[href^="/premium"]),
  [role="menu"] li:has(> a[href^="spotify:"]) {
    display: none !important;
  }

`;

function injectStyle(): void {
  if (!IS_SPOTIFY) return;
  const root = document.head || document.documentElement;
  if (!root || document.getElementById(STYLE_ID)) return;
  const style = document.createElement("style");
  style.id = STYLE_ID;
  style.textContent = SPOTIFY_CSS;
  root.appendChild(style);
}

let mounted = false;
function mountControls(): void {
  if (mounted || !document.body) return;
  let host = document.getElementById(HOST_ID);
  if (!host) {
    host = document.createElement("div");
    host.id = HOST_ID;
    document.body.appendChild(host);
  }
  mount(WindowControls, {
    target: host,
    props: {
      get maximized() {
        return chromeState.maximized;
      },
      get hasNav() {
        return chromeState.hasNav;
      },
      get barHeight() {
        return chromeState.barHeight;
      },
      onAction: (action: "min" | "max" | "close") => post(`spotibai:${action}`),
    },
  });
  mounted = true;
  post("spotibai:query-max");
}

const HIDDEN_MENU_ITEMS = new Set([
  "account",
  "upgrade to premium",
  "support",
  "download",
  "open in desktop app",
]);

function hideAccountMenuItems(): void {
  if (!IS_SPOTIFY) return;
  for (const item of document.querySelectorAll<HTMLElement>(
    '[role="menu"] [role="menuitem"]',
  )) {
    // Keep Spotibai's injected Downloads / Download / Update menu items visible.
    if (
      item.hasAttribute("data-spotibai-context-dl") ||
      item.hasAttribute("data-spotibai-downloads-item") ||
      item.hasAttribute("data-spotibai-update-item")
    ) {
      continue;
    }
    const label = (item.textContent || "").trim().toLowerCase();
    if (HIDDEN_MENU_ITEMS.has(label)) {
      const row = item.closest("li") ?? item;
      row.style.setProperty("display", "none", "important");
      if (label === "open in desktop app") {
        const prev = row.previousElementSibling;
        if (
          prev instanceof HTMLElement &&
          (prev.getAttribute("role") === "separator" || prev.tagName === "HR")
        ) {
          prev.style.setProperty("display", "none", "important");
        }
      }
    }
  }
}

let syncScheduled = false;
function syncNavState(): void {
  syncScheduled = false;
  const nav = IS_SPOTIFY ? document.getElementById("global-nav-bar") : null;
  if (nav) {
    chromeState.hasNav = true;
    const h = Math.round(nav.getBoundingClientRect().height);
    chromeState.barHeight = h >= 32 && h <= 80 ? h : 44;
  } else {
    chromeState.hasNav = false;
    chromeState.barHeight = 32;
  }
  hideAccountMenuItems();
  mountControls();
}

function scheduleSync(): void {
  if (syncScheduled) return;
  syncScheduled = true;
  requestAnimationFrame(syncNavState);
}

function isDragRegion(target: EventTarget | null, clientY: number): boolean {
  if (!(target instanceof Element)) return false;
  if (target.closest(INTERACTIVE_SEL)) return false;
  if (IS_SPOTIFY) {
    if (target.closest("#global-nav-bar")) return true;
    return !document.getElementById("global-nav-bar")
      ? clientY <= 32
      : clientY <= 4;
  }
  return clientY <= 32;
}

if (window.top === window && !window.__spotibaiDesktopChrome) {
  window.__spotibaiDesktopChrome = true;

  window.__spotibaiSetMaximized = (maximized: boolean) => {
    chromeState.maximized = Boolean(maximized);
    document.documentElement.dataset.spotibaiMaximized = chromeState.maximized
      ? "true"
      : "false";
  };

  window.addEventListener(
    "mousedown",
    (e) => {
      if (e.button !== 0 || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey)
        return;
      if (!isDragRegion(e.target, e.clientY)) return;
      if (e.detail === 2) {
        e.preventDefault();
        post("spotibai:max");
      } else if (e.detail === 1) {
        post("spotibai:drag");
      }
    },
    { capture: true },
  );

  const boot = () => {
    injectStyle();
    syncNavState();
    const observer = new MutationObserver(scheduleSync);
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
    window.addEventListener("resize", scheduleSync, { passive: true });
  };

  if (document.body) {
    boot();
  } else {
    injectStyle();
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  }
}
