import { mount } from "svelte";
import WindowControls from "./WindowControls.svelte";

const HOST_ID = "sput-win-controls-host";
const CONTROLS_ID = "sput-win-controls";
const STYLE_ID = "sput-desktop-chrome-css";
const INTERACTIVE_SEL =
  'button, a, input, textarea, select, [role="button"], [role="slider"], [role="menuitem"], [role="option"], [role="tab"], [contenteditable="true"], #' +
  CONTROLS_ID;

const IS_SPOTIFY = window.location.hostname === "open.spotify.com";

const chromeState = $state({
  maximized: false,
  hasNav: false,
  barHeight: 32,
});

function post(cmd: string): void {
  try {
    window.chrome?.webview?.postMessage(cmd);
  } catch {}
}

const SPOTIFY_CSS = `
  :root {
    --sput-controls-w: 120px;
  }

  /* Compact Spotify layout & merged top-bar spacing */
  :root,
  #main,
  .Root__top-container {
    --panel-gap: 4px !important;
    --global-nav-bar-height: 44px !important;
  }

  .Root__top-container {
    padding: 4px !important;
    gap: 4px !important;
  }

  #global-nav-bar {
    height: 44px !important;
    min-height: 44px !important;
    max-height: 44px !important;
    padding: 4px calc(var(--sput-controls-w) + 12px) 4px 8px !important;
    box-sizing: border-box !important;
    user-select: none;
    -webkit-user-select: none;
  }

  #global-nav-bar input,
  #global-nav-bar [contenteditable="true"] {
    user-select: text;
    -webkit-user-select: text;
  }

  /* Replace Spotify logo with Spotibai mark */
  #global-nav-bar [data-testid="spotify-logo"],
  #global-nav-bar a[aria-label="Spotify"],
  #global-nav-bar a:has(> svg[aria-label="Spotify"]) {
    width: 30px !important;
    min-width: 30px !important;
    height: 30px !important;
    min-height: 30px !important;
    padding: 0 !important;
    background: transparent !important;
    color: #ffffff !important;
    display: inline-flex !important;
    align-items: center !important;
    justify-content: center !important;
    text-decoration: none !important;
  }

  #global-nav-bar [data-testid="spotify-logo"] > *,
  #global-nav-bar a[aria-label="Spotify"] > *,
  #global-nav-bar a:has(> svg[aria-label="Spotify"]) > * {
    display: none !important;
  }

  #global-nav-bar [data-testid="spotify-logo"]::after,
  #global-nav-bar a[aria-label="Spotify"]::after,
  #global-nav-bar a:has(> svg[aria-label="Spotify"])::after {
    content: "";
    width: 24px;
    height: 24px;
    display: block;
    background-color: currentColor;
    -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='17 17 74 74' fill='black'%3E%3Cpath d='M24,41a4.5,4.5 0 0 1 4.5,4.5v17a4.5,4.5 0 0 1 -9,0v-17a4.5,4.5 0 0 1 4.5,-4.5zM39,30a4.5,4.5 0 0 1 4.5,4.5v39a4.5,4.5 0 0 1 -9,0v-39a4.5,4.5 0 0 1 4.5,-4.5zM54,22a4.5,4.5 0 0 1 4.5,4.5v55a4.5,4.5 0 0 1 -9,0v-55a4.5,4.5 0 0 1 4.5,-4.5zM69,32a4.5,4.5 0 0 1 4.5,4.5v35a4.5,4.5 0 0 1 -9,0v-35a4.5,4.5 0 0 1 4.5,-4.5zM84,39a4.5,4.5 0 0 1 4.5,4.5v21a4.5,4.5 0 0 1 -9,0v-21a4.5,4.5 0 0 1 4.5,-4.5z'/%3E%3C/svg%3E") center / contain no-repeat;
    mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='17 17 74 74' fill='black'%3E%3Cpath d='M24,41a4.5,4.5 0 0 1 4.5,4.5v17a4.5,4.5 0 0 1 -9,0v-17a4.5,4.5 0 0 1 4.5,-4.5zM39,30a4.5,4.5 0 0 1 4.5,4.5v39a4.5,4.5 0 0 1 -9,0v-39a4.5,4.5 0 0 1 4.5,-4.5zM54,22a4.5,4.5 0 0 1 4.5,4.5v55a4.5,4.5 0 0 1 -9,0v-55a4.5,4.5 0 0 1 4.5,-4.5zM69,32a4.5,4.5 0 0 1 4.5,4.5v35a4.5,4.5 0 0 1 -9,0v-35a4.5,4.5 0 0 1 4.5,-4.5zM84,39a4.5,4.5 0 0 1 4.5,4.5v21a4.5,4.5 0 0 1 -9,0v-21a4.5,4.5 0 0 1 4.5,-4.5z'/%3E%3C/svg%3E") center / contain no-repeat;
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

  /* Hide external account-menu links blocked by sput */
  [role="menu"] li:has(> a[href*="spotify.com/account"]),
  [role="menu"] li:has(> a[href*="spotify.com/premium"]),
  [role="menu"] li:has(> a[href*="support.spotify.com"]),
  [role="menu"] li:has(> a[href*="spotify.com/download"]),
  [role="menu"] li:has(> a[href^="/download"]),
  [role="menu"] li:has(> a[href^="/premium"]) {
    display: none !important;
  }

  /* Replace prominent circular profile avatar with a compact menu trigger;
     keeps Spotify's native Account/Profile/Settings/Logout menu anchored in place. */
  #global-nav-bar [data-testid="user-widget-link"] {
    width: 32px !important;
    min-width: 32px !important;
    height: 32px !important;
    min-height: 32px !important;
    padding: 0 !important;
    border-radius: 9999px !important;
    background: transparent !important;
    color: rgba(255, 255, 255, 0.72) !important;
    display: inline-flex !important;
    align-items: center !important;
    justify-content: center !important;
    transform: none !important;
    box-shadow: none !important;
    transition: background-color 110ms ease, color 110ms ease;
  }

  #global-nav-bar [data-testid="user-widget-link"]:hover {
    background: rgba(255, 255, 255, 0.1) !important;
    color: #ffffff !important;
  }

  #global-nav-bar [data-testid="user-widget-link"] > * {
    display: none !important;
  }

  #global-nav-bar [data-testid="user-widget-link"]::after {
    content: "";
    width: 16px;
    height: 16px;
    display: block;
    background-color: currentColor;
    -webkit-mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='black'%3E%3Ccircle cx='8' cy='3' r='1.35'/%3E%3Ccircle cx='8' cy='8' r='1.35'/%3E%3Ccircle cx='8' cy='13' r='1.35'/%3E%3C/svg%3E") center / contain no-repeat;
    mask: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' fill='black'%3E%3Ccircle cx='8' cy='3' r='1.35'/%3E%3Ccircle cx='8' cy='8' r='1.35'/%3E%3Ccircle cx='8' cy='13' r='1.35'/%3E%3C/svg%3E") center / contain no-repeat;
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
      onAction: (action: "min" | "max" | "close") => post(`sput:${action}`),
    },
  });
  mounted = true;
  post("sput:query-max");
}

const HIDDEN_MENU_ITEMS = new Set(["account", "upgrade to premium", "support", "download"]);

function hideAccountMenuItems(): void {
  if (!IS_SPOTIFY) return;
  for (const item of document.querySelectorAll<HTMLElement>('[role="menu"] [role="menuitem"]')) {
    const label = (item.textContent || "").trim().toLowerCase();
    if (HIDDEN_MENU_ITEMS.has(label)) {
      const row = item.closest("li") ?? item;
      row.style.setProperty("display", "none", "important");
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
    return !document.getElementById("global-nav-bar") ? clientY <= 32 : clientY <= 4;
  }
  return clientY <= 32;
}

if (!window.__sputDesktopChrome) {
  window.__sputDesktopChrome = true;

  window.__sputSetMaximized = (maximized: boolean) => {
    chromeState.maximized = Boolean(maximized);
    document.documentElement.dataset.sputMaximized = chromeState.maximized ? "true" : "false";
  };

  window.addEventListener(
    "mousedown",
    (e) => {
      if (e.button !== 0 || e.ctrlKey || e.metaKey || e.altKey || e.shiftKey) return;
      if (!isDragRegion(e.target, e.clientY)) return;
      if (e.detail === 2) {
        e.preventDefault();
        post("sput:max");
      } else if (e.detail === 1) {
        post("sput:drag");
      }
    },
    { capture: true },
  );

  const boot = () => {
    injectStyle();
    syncNavState();
    const observer = new MutationObserver(scheduleSync);
    observer.observe(document.documentElement, { childList: true, subtree: true });
    window.addEventListener("resize", scheduleSync, { passive: true });
  };

  if (document.body) {
    boot();
  } else {
    injectStyle();
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  }
}
