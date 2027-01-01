import { mount } from "svelte";
import { createShell, installTheme } from "./shell.svelte";
import DownloadsPage from "./DownloadsPage.svelte";
import FullscreenPlayer from "../player/FullscreenPlayer.svelte";
import UpdateModal from "../updater/UpdateModal.svelte";
import { startUpdater, updater } from "../updater/updater.svelte";
import {
  CONTEXT_DL_ITEM_ATTR,
  downloadContextTarget,
  injectContextMenuDownloadItem,
  installContextTargetCapture,
  type SpotifyContextTarget,
} from "./contextMenu";
import {
  PLAYLIST_DL_BTN_ATTR,
  REPLACED_DL_ATTR,
  interceptNativePlaylistDownloadClick,
  syncPlaylistDownloadButton,
} from "./playlistDownloadButton";
import {
  callBackend,
  initBridgeReceiver,
  onSnapshot,
  onToast,
  type DownloadsSnapshot,
  type ToastLevel,
} from "./downloadsBridge";

const IS_SPOTIFY = window.location.hostname === "open.spotify.com";
const HOST_ID = "spotibai-downloads-host";
const FS_HOST_ID = "spotibai-fullscreen-host";
const UPDATE_HOST_ID = "spotibai-update-host";
const STYLE_ID = "spotibai-downloads-menu-css";
const MENU_ITEM_ATTR = "data-spotibai-downloads-item";
const UPDATE_MENU_ATTR = "data-spotibai-update-item";
const SESSION_MENU_ATTR = "data-spotibai-session-item";
const INJECTED_MENU_SELECTOR = `button[${MENU_ITEM_ATTR}], button[${UPDATE_MENU_ATTR}], button[${SESSION_MENU_ATTR}], button[${CONTEXT_DL_ITEM_ATTR}]`;

const MENU_CSS = `
  #${HOST_ID} {
    position: fixed;
    z-index: 9000;
    pointer-events: auto;
  }

  #${HOST_ID}[data-open="false"] {
    pointer-events: none;
  }

  #${HOST_ID}[data-open="false"] .dl-scroll {
    display: none;
  }

  #${HOST_ID}[data-open="true"] .dl-scroll {
    animation: spotibai-panel-in 200ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes spotibai-panel-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  #${HOST_ID}[data-open="false"] .dl-toast {
    position: fixed;
    left: 50%;
    bottom: 92px;
    transform: translateX(-50%);
    z-index: 9500;
    pointer-events: auto;
  }

  @media (max-width: 799px) {
    #${HOST_ID}[data-open="false"] .dl-toast {
      top: calc(var(--spotibai-header, 50px) + 10px);
      bottom: auto;
      max-width: calc(100vw - 24px);
      white-space: normal;
      text-align: center;
    }
  }

  #${HOST_ID}[data-open="false"] .dl-shell {
    display: contents;
  }

  #${HOST_ID} .mini-player {
    pointer-events: auto;
  }

  button[${MENU_ITEM_ATTR}],
  button[${UPDATE_MENU_ATTR}],
  button[${SESSION_MENU_ATTR}] {
    width: 100%;
    border: 0;
    background: transparent;
    color: #f6ede9;
    font-family: inherit;
    font-size: 14px;
    font-weight: 450;
    line-height: 20px;
    padding: 10px 8px 10px 12px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: default;
    text-align: left;
    box-sizing: border-box;
    transition: background-color 100ms ease;
  }

  button[${MENU_ITEM_ATTR}]:hover,
  button[${MENU_ITEM_ATTR}]:focus-visible,
  button[${UPDATE_MENU_ATTR}]:hover,
  button[${UPDATE_MENU_ATTR}]:focus-visible,
  button[${SESSION_MENU_ATTR}]:hover,
  button[${SESSION_MENU_ATTR}]:focus-visible,
  button[${CONTEXT_DL_ITEM_ATTR}]:hover,
  button[${CONTEXT_DL_ITEM_ATTR}]:focus-visible {
    background: rgb(246 237 233 / 0.11);
    color: #f6ede9;
    outline: none;
  }

  button[${UPDATE_MENU_ATTR}][data-ready="true"] {
    color: #1ed760;
    font-weight: 600;
  }

  button[${UPDATE_MENU_ATTR}]:disabled {
    opacity: 0.65;
  }

  .spotibai-upd-ver {
    font-size: 11px;
    opacity: 0.6;
    font-variant-numeric: tabular-nums;
  }

  button[${CONTEXT_DL_ITEM_ATTR}] {
    width: 100%;
    border: 0;
    background: transparent;
    color: #f6ede9;
    font-family: inherit;
    font-size: 14px;
    font-weight: 450;
    line-height: 20px;
    padding: 10px 8px 10px 12px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: default;
    text-align: left;
    box-sizing: border-box;
    transition: background-color 100ms ease;
  }

  .spotibai-ctx-dl-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .spotibai-dl-menu-badge {
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    padding: 3px 7px;
    border-radius: 9999px;
    background: #1ed760;
    color: #07190e;
  }

  [${REPLACED_DL_ATTR}="true"] {
    display: none !important;
  }

  button[${PLAYLIST_DL_BTN_ATTR}] {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    margin: 0;
    border: 0;
    border-radius: 9999px;
    background: transparent;
    color: rgb(255 255 255 / 0.7);
    cursor: pointer;
    flex-shrink: 0;
    transition: color 120ms ease, transform 120ms ease, opacity 120ms ease;
  }

  button[${PLAYLIST_DL_BTN_ATTR}]:hover,
  button[${PLAYLIST_DL_BTN_ATTR}]:focus-visible {
    color: #ffffff;
    transform: scale(1.04);
    outline: none;
  }

  button[${PLAYLIST_DL_BTN_ATTR}][data-state="busy"] {
    color: #1ed760;
    opacity: 0.75;
    cursor: progress;
  }

  button[${PLAYLIST_DL_BTN_ATTR}][data-state="done"] {
    color: #1ed760;
  }
`;

const ui = $state({
  open: false,
  fullscreen: false,
  snapshot: null as DownloadsSnapshot | null,
  toast: null as { message: string; level: ToastLevel } | null,
});

let toastTimer: number | null = null;
let mounted = false;
let fsMounted = false;
let updateMounted = false;
let hostEl: HTMLElement | null = null;

function ensureUpdateMounted(): void {
  if (updateMounted || !document.body) return;
  let updHost = document.getElementById(UPDATE_HOST_ID);
  if (!updHost) {
    updHost = document.createElement("div");
    updHost.id = UPDATE_HOST_ID;
    document.body.appendChild(updHost);
  }
  mount(UpdateModal, { target: updHost });
  updateMounted = true;
}

function formatUpdateMenuLabel(): string {
  switch (updater.status) {
    case "checking":
      return "Checking…";
    case "up-to-date":
      return "Up to date";
    case "available":
    case "ready":
      return `Update to v${updater.availableVersion}`;
    case "downloading":
      return `Downloading…${updater.progress !== null ? ` ${updater.progress}%` : ""}`;
    case "installing":
      return "Installing…";
    case "error":
      return "Update failed · Retry";
    default:
      return "Check for updates";
  }
}

function updateMenuButtons(): void {
  const busy =
    updater.status === "checking" ||
    updater.status === "downloading" ||
    updater.status === "installing";
  const ready = updater.status === "available" || updater.status === "ready";
  const text = formatUpdateMenuLabel();
  const ver = updater.currentVersion ? `v${updater.currentVersion}` : "";
  for (const btn of document.querySelectorAll<HTMLButtonElement>(
    `button[${UPDATE_MENU_ATTR}]`,
  )) {
    btn.disabled = busy;
    btn.dataset.ready = ready ? "true" : "false";
    const labelEl = btn.querySelector<HTMLSpanElement>(".spotibai-upd-label");
    if (labelEl && labelEl.textContent !== text) labelEl.textContent = text;
    const verEl = btn.querySelector<HTMLSpanElement>(".spotibai-upd-ver");
    if (verEl && verEl.textContent !== ver) verEl.textContent = ver;
  }
}

function handleUpdateMenuClick(): void {
  const busy =
    updater.status === "checking" ||
    updater.status === "downloading" ||
    updater.status === "installing";
  if (busy) return;
  closeSpotifyMenu();
  if (updater.status === "available" || updater.status === "ready") {
    updater.openPrompt();
    void updater.install();
    return;
  }
  void updater.check(false).then((found) => {
    if (found) {
      updater.openPrompt();
    } else if (updater.status === "up-to-date") {
      notify(
        updater.currentVersion
          ? `You're up to date (v${updater.currentVersion})`
          : "You're up to date",
        "ok",
      );
    } else if (updater.status === "error" && updater.error) {
      notify(updater.error, "error");
    }
  });
}

function ensureFullscreenMounted(): void {
  if (fsMounted || !document.body) return;
  let fsHost = document.getElementById(FS_HOST_ID);
  if (!fsHost) {
    fsHost = document.createElement("div");
    fsHost.id = FS_HOST_ID;
    document.body.appendChild(fsHost);
  }
  mount(FullscreenPlayer, {
    target: fsHost,
    props: {
      get open() {
        return ui.fullscreen;
      },
      onClose: closeFullscreen,
    },
  });
  fsMounted = true;
}

function openFullscreen(): void {
  closeSpotifyMenu();
  if (ui.open) closeDownloads();
  ensureFullscreenMounted();
  ui.fullscreen = true;
  document.documentElement.setAttribute("data-spotibai-fullscreen", "true");
}

function closeFullscreen(): void {
  if (!ui.fullscreen) return;
  ui.fullscreen = false;
  document.documentElement.removeAttribute("data-spotibai-fullscreen");
}

function notify(message: string, level: ToastLevel = "ok"): void {
  ui.toast = { message, level };
  if (toastTimer !== null) window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => {
    ui.toast = null;
  }, 3200);
}

function injectStyle(): void {
  installTheme();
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
    ui.snapshot.entries.filter(
      (e) => e.state === "downloading" || e.state === "queued",
    ).length + (ui.snapshot.matchingCount ?? 0)
  );
}

function updateMenuBadges(): void {
  const count = activeDownloadCount();
  for (const btn of document.querySelectorAll<HTMLButtonElement>(
    `button[${MENU_ITEM_ATTR}]`,
  )) {
    let badge = btn.querySelector<HTMLSpanElement>(".spotibai-dl-menu-badge");
    if (count > 0) {
      if (!badge) {
        badge = document.createElement("span");
        badge.className = "spotibai-dl-menu-badge";
        btn.appendChild(badge);
      }
      if (badge.textContent !== String(count))
        badge.textContent = String(count);
    } else if (badge) {
      badge.remove();
    }
  }
}

let mainPanel: HTMLElement | null = null;
const panelResize = new ResizeObserver(positionHost);

function positionHost(): void {
  if (!hostEl) return;
  const mainView =
    document.querySelector<HTMLElement>(".Root__main-view") ||
    document.getElementById("main-view") ||
    document.querySelector<HTMLElement>("main");

  if (mainView !== mainPanel) {
    panelResize.disconnect();
    mainPanel = mainView;
    if (mainPanel) panelResize.observe(mainPanel);
  }
  if (mainView) {
    const r = mainView.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) {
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
  document.dispatchEvent(
    new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
  );
}

function openDownloads(): void {
  closeSpotifyMenu();
  ensureMounted();
  ui.open = true;
  if (hostEl) {
    hostEl.dataset.open = "true";
    positionHost();
    hostEl
      .querySelector<HTMLElement>('[role="dialog"]')
      ?.focus({ preventScroll: true });
  }
  callBackend<DownloadsSnapshot>("snapshot")
    .then((snap) => {
      ui.snapshot = snap;
      updateMenuBadges();
    })
    .catch((err) =>
      notify(
        err instanceof Error ? err.message : "Unable to load downloads",
        "error",
      ),
    );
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
    items.map((el) =>
      (el.textContent || "").replace(/\d+$/, "").trim().toLowerCase(),
    ),
  );
  return (
    labels.has("profile") ||
    labels.has("settings") ||
    labels.has("log out") ||
    labels.has("recents")
  );
}

function injectProfileMenuItem(): void {
  for (const menu of document.querySelectorAll<HTMLElement>('[role="menu"]')) {
    if (!isProfileMenu(menu)) continue;
    const list = menu.querySelector("ul") ?? menu;

    if (!menu.querySelector(`[${MENU_ITEM_ATTR}]`)) {
      const li = document.createElement("li");
      li.setAttribute("role", "presentation");
      li.setAttribute("data-spotibai-downloads-row", "true");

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
      const settingsRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "settings",
      );
      const recentsRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "recents",
      );
      if (settingsRow) {
        list.insertBefore(li, settingsRow);
      } else if (recentsRow && recentsRow.nextSibling) {
        list.insertBefore(li, recentsRow.nextSibling);
      } else {
        list.insertBefore(li, list.firstChild);
      }
    }

    // Replace Spotify's hidden "Download" / "Open in Desktop App" slot with Spotibai's updater item.
    if (!menu.querySelector(`[${UPDATE_MENU_ATTR}]`)) {
      const updLi = document.createElement("li");
      updLi.setAttribute("role", "presentation");
      updLi.setAttribute("data-spotibai-update-row", "true");

      const updBtn = document.createElement("button");
      updBtn.type = "button";
      updBtn.setAttribute("role", "menuitem");
      updBtn.setAttribute(UPDATE_MENU_ATTR, "true");

      const labelEl = document.createElement("span");
      labelEl.className = "spotibai-upd-label";
      labelEl.textContent = formatUpdateMenuLabel();

      const verEl = document.createElement("span");
      verEl.className = "spotibai-upd-ver";
      verEl.textContent = updater.currentVersion ? `v${updater.currentVersion}` : "";

      updBtn.append(labelEl, verEl);
      updBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        handleUpdateMenuClick();
      });

      updLi.appendChild(updBtn);

      const rows = Array.from(list.children);
      const dlRow = rows.find((r) => r.hasAttribute("data-spotibai-downloads-row"));
      const settingsRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "settings",
      );
      const logoutRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "log out",
      );
      if (dlRow && dlRow.nextSibling) {
        list.insertBefore(updLi, dlRow.nextSibling);
      } else if (settingsRow && settingsRow.nextSibling) {
        list.insertBefore(updLi, settingsRow.nextSibling);
      } else if (logoutRow) {
        list.insertBefore(updLi, logoutRow);
      } else {
        list.appendChild(updLi);
      }
    }

    // Desktop WebView2 only: copy the HttpOnly Spotify session cookie natively to clipboard for mobile import.
    if (
      typeof window.chrome?.webview?.postMessage === "function" &&
      !menu.querySelector(`[${SESSION_MENU_ATTR}]`)
    ) {
      const sesLi = document.createElement("li");
      sesLi.setAttribute("role", "presentation");
      sesLi.setAttribute("data-spotibai-session-row", "true");

      const sesBtn = document.createElement("button");
      sesBtn.type = "button";
      sesBtn.setAttribute("role", "menuitem");
      sesBtn.setAttribute(SESSION_MENU_ATTR, "true");
      const sesLabel = document.createElement("span");
      sesLabel.textContent = "Copy mobile login";
      sesBtn.appendChild(sesLabel);

      sesBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        closeSpotifyMenu();
        window.chrome?.webview?.postMessage("spotibai:copy-session");
      });

      sesLi.appendChild(sesBtn);
      const rows = Array.from(list.children);
      const updRow = rows.find((r) => r.hasAttribute("data-spotibai-update-row"));
      const logoutRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "log out",
      );
      if (updRow && updRow.nextSibling) {
        list.insertBefore(sesLi, updRow.nextSibling);
      } else if (logoutRow) {
        list.insertBefore(sesLi, logoutRow);
      } else {
        list.appendChild(sesLi);
      }
    }
  }
  updateMenuBadges();
  updateMenuButtons();
}

function handleContextDownload(target: SpotifyContextTarget): Promise<void> {
  closeSpotifyMenu();
  ensureMounted();
  return downloadContextTarget(target, notify);
}

let syncShell: (() => void) | undefined;
let scheduled = false;
function scheduleSync(): void {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame(() => {
    scheduled = false;
    injectProfileMenuItem();
    injectContextMenuDownloadItem(isProfileMenu, handleContextDownload);
    syncPlaylistDownloadButton(handleContextDownload);
    syncShell?.();
    if (ui.open || !mainPanel?.isConnected) positionHost();
  });
}

if (IS_SPOTIFY && window.top === window && !window.__spotibaiDownloads) {
  window.__spotibaiDownloads = true;
  initBridgeReceiver();

  onSnapshot((snap) => {
    ui.snapshot = snap;
    updateMenuBadges();
  });

  onToast((msg, level) => notify(msg, level));
  window.__spotibaiSessionCopied = (ok, msg) =>
    notify(msg, ok ? "ok" : "error");

  // Close overlay when the user navigates via Spotify's own sidebar/nav links.
  window.addEventListener(
    "click",
    (e) => {
      if (!ui.open || !(e.target instanceof Element)) return;
      if (hostEl?.contains(e.target)) return;
      if (e.target.closest(`[${MENU_ITEM_ATTR}]`)) return;
      if (
        e.target.closest(
          'a[href], [data-testid="home-button"], [data-testid="global-nav-bar"]',
        )
      ) {
        closeDownloads();
      }
    },
    { capture: true },
  );

  const boot = () => {
    injectStyle();
    ensureMounted();
    ensureUpdateMounted();
    $effect.root(() => {
      $effect(() => {
        void updater.status;
        void updater.progress;
        void updater.availableVersion;
        void updater.currentVersion;
        updateMenuButtons();
      });
    });
    startUpdater();
    installContextTargetCapture();
    interceptNativePlaylistDownloadClick(handleContextDownload);
    syncShell = createShell(
      () => ui.open,
      activeDownloadCount,
      openDownloads,
      closeDownloads,
      () => {
        if (ui.fullscreen) closeFullscreen();
        else openFullscreen();
      },
    );
    syncShell();
    injectProfileMenuItem();
    injectContextMenuDownloadItem(isProfileMenu, handleContextDownload);
    syncPlaylistDownloadButton(handleContextDownload);
    callBackend<DownloadsSnapshot>("snapshot")
      .then((snap) => {
        ui.snapshot = snap;
        updateMenuBadges();
      })
      .catch(() => {});
    const observer = new MutationObserver(scheduleSync);
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
    window.addEventListener("resize", scheduleSync, { passive: true });
    // Hand focus to injected menu items on hover so Spotify's menu clears focus on the previous sibling without firing an outside blur.
    document.addEventListener(
      "pointerenter",
      (e) => {
        if (!(e.target instanceof HTMLButtonElement)) return;
        if (!e.target.matches(INJECTED_MENU_SELECTOR) || e.target.disabled) return;
        if (document.activeElement !== e.target) {
          e.target.focus({ preventScroll: true });
        }
      },
      { capture: true },
    );
  };

  if (document.body) {
    boot();
  } else {
    injectStyle();
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  }
}
