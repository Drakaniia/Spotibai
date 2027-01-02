import { mount } from "svelte";
import { createShell, installTheme } from "./shell.svelte";
import DownloadsPage from "./DownloadsPage.svelte";
import FullscreenPlayer from "../player/FullscreenPlayer.svelte";
import UpdateModal from "../updater/UpdateModal.svelte";
import { startUpdater, updater } from "../updater/updater.svelte";
import {
  downloadContextTarget,
  injectContextMenuDownloadItem,
  installContextTargetCapture,
  type SpotifyContextTarget,
} from "./contextMenu";
import {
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
import {
  FS_HOST_ID,
  HOST_ID,
  INJECTED_MENU_SELECTOR,
  MENU_CSS,
  MENU_ITEM_ATTR,
  STYLE_ID,
  UPDATE_HOST_ID,
} from "./menuStyles";
import {
  injectProfileMenuItem,
  isProfileMenu,
  updateMenuBadges,
  updateMenuButtons,
} from "./profileMenu";
import {
  closeProfileTooltip,
  installMobileTooltips,
  syncMobileFloatingTooltips,
} from "./mobileTooltips";

const IS_SPOTIFY = window.location.hostname === "open.spotify.com";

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

let mainPanel: HTMLElement | null = null;
const panelResize = new ResizeObserver(positionHost);

function positionHost(): void {
  if (!hostEl) return;
  if (document.documentElement.hasAttribute("data-spotibai-mobile-web")) {
    hostEl.style.left = "0px";
    hostEl.style.top = "0px";
    hostEl.style.width = "100vw";
    hostEl.style.height = "100dvh";
    return;
  }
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
      updateMenuBadges(activeDownloadCount());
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
        updateMenuBadges(activeDownloadCount());
      },
    },
  });
  mounted = true;
  positionHost();
}

function handleContextDownload(target: SpotifyContextTarget): Promise<void> {
  closeSpotifyMenu();
  ensureMounted();
  return downloadContextTarget(target, notify);
}

const menuCallbacks = {
  activeCount: activeDownloadCount,
  openDownloads,
  onUpdateClick: handleUpdateMenuClick,
  closeSpotifyMenu,
};

let syncShell: (() => void) | undefined;
let scheduled = false;
function scheduleSync(): void {
  if (scheduled) return;
  scheduled = true;
  requestAnimationFrame(() => {
    scheduled = false;
    injectProfileMenuItem(menuCallbacks);
    injectContextMenuDownloadItem(isProfileMenu, handleContextDownload);
    syncMobileFloatingTooltips();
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
    updateMenuBadges(activeDownloadCount());
  });

  onToast((msg, level) => notify(msg, level));
  window.__spotibaiSessionCopied = (ok, msg) =>
    notify(msg, ok ? "ok" : "error");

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
    installMobileTooltips(menuCallbacks);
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
    injectProfileMenuItem(menuCallbacks);
    injectContextMenuDownloadItem(isProfileMenu, handleContextDownload);
    syncMobileFloatingTooltips();
    syncPlaylistDownloadButton(handleContextDownload);
    callBackend<DownloadsSnapshot>("snapshot")
      .then((snap) => {
        ui.snapshot = snap;
        updateMenuBadges(activeDownloadCount());
      })
      .catch(() => {});
    const observer = new MutationObserver(scheduleSync);
    observer.observe(document.documentElement, {
      childList: true,
      subtree: true,
    });
    window.addEventListener("resize", scheduleSync, { passive: true });
    document.addEventListener(
      "pointerenter",
      (e) => {
        if (!(e.target instanceof HTMLButtonElement)) return;
        if (!e.target.matches(INJECTED_MENU_SELECTOR) || e.target.disabled)
          return;
        if (document.activeElement !== e.target) {
          e.target.focus({ preventScroll: true });
        }
      },
      { capture: true },
    );
    window.addEventListener("popstate", () => closeProfileTooltip());
  };

  if (document.body) {
    boot();
  } else {
    injectStyle();
    document.addEventListener("DOMContentLoaded", boot, { once: true });
  }
}
