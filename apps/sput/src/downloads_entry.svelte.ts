import { mount } from "svelte";
import DownloadsPage from "./DownloadsPage.svelte";
import {
  callBackend,
  initBridgeReceiver,
  onSnapshot,
  onToast,
  type DownloadsSnapshot,
  type ToastLevel,
} from "./downloads_bridge";

const IS_SPOTIFY = window.location.hostname === "open.spotify.com";
const HOST_ID = "sput-downloads-host";
const STYLE_ID = "sput-downloads-menu-css";
const MENU_ITEM_ATTR = "data-sput-downloads-item";

const MENU_CSS = `
  #${HOST_ID} {
    position: fixed;
    z-index: 9000;
    pointer-events: auto;
    display: none;
  }

  #${HOST_ID}[data-open="true"] {
    display: block;
  }

  button[${MENU_ITEM_ATTR}] {
    width: 100%;
    border: 0;
    background: transparent;
    color: hsla(0, 0%, 100%, 0.9);
    font-family: inherit;
    font-size: 14px;
    font-weight: 400;
    line-height: 20px;
    padding: 12px 8px 12px 12px;
    border-radius: 2px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: default;
    text-align: left;
    box-sizing: border-box;
    transition: background-color 80ms ease;
  }

  button[${MENU_ITEM_ATTR}]:hover,
  button[${MENU_ITEM_ATTR}]:focus-visible {
    background: rgba(255, 255, 255, 0.1);
    color: #ffffff;
    outline: none;
  }

  .sput-dl-menu-badge {
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    padding: 3px 7px;
    border-radius: 9999px;
    background: #1ed760;
    color: #000000;
  }
`;

const ui = $state({
  open: false,
  snapshot: null as DownloadsSnapshot | null,
  toast: null as { message: string; level: ToastLevel } | null,
});

let toastTimer: number | null = null;
let mounted = false;
let hostEl: HTMLElement | null = null;

function notify(message: string, level: ToastLevel = "ok"): void {
  ui.toast = { message, level };
  if (toastTimer !== null) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    ui.toast = null;
  }, 3200);
}

function injectStyle(): void {
  const root = document.head || document.documentElement;
  if (!root || document.getElementById(STYLE_ID)) return;
  const style = document.createElement("style");
  style.id = STYLE_ID;
  style.textContent = MENU_CSS;
  root.appendChild(style);
}

function activeDownloadCount(): number {
  if (!ui.snapshot) return 0;
  return (
    ui.snapshot.entries.filter((e) => e.state === "downloading" || e.state === "queued").length +
    (ui.snapshot.matchingCount ?? 0)
  );
}

function updateMenuBadges(): void {
  const count = activeDownloadCount();
  for (const btn of document.querySelectorAll<HTMLButtonElement>(`button[${MENU_ITEM_ATTR}]`)) {
    let badge = btn.querySelector<HTMLSpanElement>(".sput-dl-menu-badge");
    if (count > 0) {
      if (!badge) {
        badge = document.createElement("span");
        badge.className = "sput-dl-menu-badge";
        btn.appendChild(badge);
      }
      badge.textContent = String(count);
    } else if (badge) {
      badge.remove();
    }
  }
}

function positionHost(): void {
  if (!hostEl) return;
  const mainView =
    document.querySelector<HTMLElement>(".Root__main-view") ||
    document.getElementById("main-view") ||
    document.querySelector<HTMLElement>("main");

  if (mainView) {
    const r = mainView.getBoundingClientRect();
    if (r.width >= 260 && r.height >= 260) {
      hostEl.style.left = `${Math.round(r.left)}px`;
      hostEl.style.top = `${Math.round(r.top)}px`;
      hostEl.style.width = `${Math.round(r.width)}px`;
      hostEl.style.height = `${Math.round(r.height)}px`;
      return;
    }
  }
  hostEl.style.left = "0px";
  hostEl.style.top = "0px";
  hostEl.style.width = "100vw";
  hostEl.style.height = "100vh";
}

function closeSpotifyMenu(): void {
  document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
}

function openDownloads(): void {
  closeSpotifyMenu();
  ensureMounted();
  ui.open = true;
  if (hostEl) {
    hostEl.dataset.open = "true";
    positionHost();
  }
  callBackend<DownloadsSnapshot>("snapshot")
    .then((snap) => {
      ui.snapshot = snap;
      updateMenuBadges();
    })
    .catch((err) => notify(err instanceof Error ? err.message : "Unable to load downloads", "error"));
}

function closeDownloads(): void {
  ui.open = false;
  if (hostEl) hostEl.dataset.open = "false";
}

function ensureMounted(): void {
  if (mounted || !document.body) return;
  hostEl = document.getElementById(HOST_ID);
  if (!hostEl) {
    hostEl = document.createElement("div");
    hostEl.id = HOST_ID;
    hostEl.dataset.open = ui.open ? "true" : "false";
    document.body.appendChild(hostEl);
  }
  mount(DownloadsPage, {
    target: hostEl,
    props: {
      get snapshot() {
        return ui.snapshot;
      },
      get toast() {
        return ui.toast;
      },
      onClose: closeDownloads,
      onNotify: notify,
      onSnapshotUpdate: (snap: DownloadsSnapshot) => {
        ui.snapshot = snap;
        updateMenuBadges();
      },
    },
  });
  mounted = true;
  positionHost();
}

function isProfileMenu(menu: Element): boolean {
  const items = Array.from(menu.querySelectorAll('[role="menuitem"]'));
  if (items.length === 0) return false;
  const labels = new Set(
    items.map((el) => (el.textContent || "").replace(/\d+$/, "").trim().toLowerCase()),
  );
  return labels.has("profile") || labels.has("settings") || labels.has("log out") || labels.has("recents");
}

function injectProfileMenuItem(): void {
  for (const menu of document.querySelectorAll<HTMLElement>('[role="menu"]')) {
    if (!isProfileMenu(menu)) continue;
    if (menu.querySelector(`[${MENU_ITEM_ATTR}]`)) continue;

    const list = menu.querySelector("ul") ?? menu;
    const li = document.createElement("li");
    li.setAttribute("role", "presentation");
    li.setAttribute("data-sput-downloads-row", "true");

    const btn = document.createElement("button");
    btn.type = "button";
    btn.setAttribute("role", "menuitem");
    btn.setAttribute(MENU_ITEM_ATTR, "true");
    const label = document.createElement("span");
    label.textContent = "Downloads";
    btn.appendChild(label);

    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      openDownloads();
    });

    li.appendChild(btn);

    // Place right after "Recents" or before "Settings" to mirror the profile dropdown layout.
    const rows = Array.from(list.children);
    const settingsRow = rows.find((r) => (r.textContent || "").trim().toLowerCase() === "settings");
    const recentsRow = rows.find((r) => (r.textContent || "").trim().toLowerCase() === "recents");
    if (settingsRow) {
      list.insertBefore(li, settingsRow);
    } else if (recentsRow && recentsRow.nextSibling) {
      list.insertBefore(li, recentsRow.nextSibling);
    } else {
      list.insertBefore(li, list.firstChild);
    }
  }
  updateMenuBadges();
}

let scheduled = false;
function scheduleSync(): void {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame(() => {
    scheduled = false;
    injectProfileMenuItem();
    if (ui.open) positionHost();
  });
}

if (IS_SPOTIFY && !window.__sputDownloads) {
  window.__sputDownloads = true;
  initBridgeReceiver();

  onSnapshot((snap) => {
    ui.snapshot = snap;
    updateMenuBadges();
  });

  onToast((msg, level) => notify(msg, level));

  // Close overlay when the user navigates via Spotify's own sidebar/nav links.
  window.addEventListener(
    "click",
    (e) => {
      if (!ui.open || !(e.target instanceof Element)) return;
      if (hostEl?.contains(e.target)) return;
      if (e.target.closest(`[${MENU_ITEM_ATTR}]`)) return;
      if (e.target.closest('a[href], [data-testid="home-button"], [data-testid="global-nav-bar"]')) {
        closeDownloads();
      }
    },
    { capture: true },
  );

  const boot = () => {
    injectStyle();
    ensureMounted();
    injectProfileMenuItem();
    callBackend<DownloadsSnapshot>("snapshot")
      .then((snap) => {
        ui.snapshot = snap;
        updateMenuBadges();
      })
      .catch(() => {});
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
