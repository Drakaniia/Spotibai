import { updater } from "../updater/updater.svelte";
import { MENU_ITEM_ATTR, UPDATE_MENU_ATTR } from "./menuStyles";
import { formatUpdateMenuLabel, isProfileMenu } from "./profileMenu";

export const PROFILE_TOOLTIP_ID = "spotibai-profile-tooltip";
export const FLOATING_TOOLTIP_ATTR = "data-spotibai-floating-tooltip";
export const TOOLTIP_BACKDROP_ATTR = "data-spotibai-tooltip-backdrop";
export const DRAWER_PROXY_ATTR = "data-spotibai-drawer-proxy";

const SPOTIBAI_GUARD =
  "#spotibai-navigation, #spotibai-downloads-host, #spotibai-update-host, #spotibai-library-host, #spotibai-fullscreen-host, #spotibai-profile-tooltip";

const MEDIA_ACTION_KEYWORDS = [
  "add to queue",
  "add to playlist",
  "go to song radio",
  "go to radio",
  "go to album",
  "go to artist",
  "view credits",
  "remove from liked songs",
  "save to your liked songs",
  "like",
  "share",
  "copy link",
];

const UPSELL_MENU_LABELS = new Set([
  "open app",
  "open in app",
  "get app",
  "get the app",
  "download app",
  "download spotify",
  "install app",
  "sign up",
  "sign up free",
  "premium",
]);

interface AnchorPoint {
  left: number;
  right: number;
  top: number;
  bottom: number;
  cx: number;
  cy: number;
  capturedAt: number;
}

export interface MobileTooltipCallbacks {
  activeCount: () => number;
  openDownloads: () => void;
  onUpdateClick: () => void;
  isProfileMenu?: (m: Element) => boolean;
}

let lastMoreAnchor: AnchorPoint | null = null;
let lastHamburgerBtn: HTMLElement | null = null;
let tooltipEl: HTMLDivElement | null = null;
let tooltipOpen = false;
let proxyMode: "profile" | "logout" | "settings" | null = null;
let proxyTimer: number | null = null;
let activeCallbacks: MobileTooltipCallbacks | null = null;

function isMobileWebActive(): boolean {
  return (
    document.documentElement.hasAttribute("data-spotibai-mobile-web") ||
    (!document.getElementById("main-view") &&
      !document.getElementById("Desktop_LeftSidebar_Id") &&
      window.innerWidth < 800)
  );
}

function norm(raw: string | null | undefined): string {
  return (raw || "").replace(/\s+/g, " ").trim().toLowerCase();
}

function captureAnchor(el: Element): AnchorPoint {
  const r = el.getBoundingClientRect();
  return {
    left: r.left,
    right: r.right,
    top: r.top,
    bottom: r.bottom,
    cx: r.left + r.width / 2,
    cy: r.top + r.height / 2,
    capturedAt: Date.now(),
  };
}

function isTopRightHamburgerButton(target: Element): HTMLElement | null {
  const btn = target.closest<HTMLElement>('button, [role="button"], a');
  if (!btn || btn.closest(SPOTIBAI_GUARD)) return null;
  if (btn.closest('[role="menu"], [role="dialog"], main [data-testid="tracklist-row"]')) {
    return null;
  }

  const r = btn.getBoundingClientRect();
  if (r.width === 0 || r.height === 0) return null;
  if (r.top > 96 || r.right < window.innerWidth - 110) return null;

  const testId = (btn.getAttribute("data-testid") || "").toLowerCase();
  const aria = norm(btn.getAttribute("aria-label"));
  const text = norm(btn.textContent);

  if (
    testId === "login-button" ||
    testId === "signup-button" ||
    testId === "search-button" ||
    testId === "more-button" ||
    testId.startsWith("control-button-") ||
    testId.includes("open-app") ||
    testId.includes("back") ||
    aria.includes("search") ||
    aria.includes("back") ||
    aria.includes("close") ||
    aria.includes("open app") ||
    aria.includes("log in") ||
    aria.includes("sign up") ||
    text === "log in" ||
    text === "open app" ||
    text === "sign up"
  ) {
    return null;
  }

  if (
    testId === "mobile-menu-button" ||
    testId === "menu-button" ||
    testId === "hamburger-menu" ||
    testId === "open-settings-button" ||
    testId === "settings-button" ||
    testId === "user-widget-link" ||
    /^(?:open\s+)?(?:menu|navigation|settings|profile|account)(?:\s+menu)?$/i.test(
      aria,
    )
  ) {
    return btn;
  }

  if (
    text === "" &&
    r.right >= window.innerWidth - 88 &&
    r.width >= 28 &&
    r.width <= 68 &&
    r.height >= 28 &&
    r.height <= 68 &&
    Boolean(btn.querySelector("svg, img"))
  ) {
    return btn;
  }

  return null;
}

function isSignedOut(): boolean {
  if (document.querySelector('[data-testid="user-widget-link"]')) return false;
  if (
    document.querySelector('[data-testid="login-button"], a[href*="/login"]')
  ) {
    return true;
  }
  for (const el of document.querySelectorAll<HTMLElement>("a, button")) {
    if (el.closest(SPOTIBAI_GUARD)) continue;
    if (norm(el.textContent) === "log in") return true;
  }
  return false;
}

function triggerLogin(): void {
  closeProfileTooltip();
  const btn = document.querySelector<HTMLElement>(
    '[data-testid="login-button"], a[href*="/login"]',
  );
  if (btn) {
    btn.click();
    return;
  }
  for (const el of document.querySelectorAll<HTMLElement>("a, button")) {
    if (el.closest(SPOTIBAI_GUARD)) continue;
    if (norm(el.textContent) === "log in") {
      el.click();
      return;
    }
  }
  location.assign("https://accounts.spotify.com/login?continue=https%3A%2F%2Fopen.spotify.com%2F");
}

function finishProxyDrawer(): void {
  if (proxyTimer !== null) {
    window.clearTimeout(proxyTimer);
    proxyTimer = null;
  }
  proxyMode = null;
  for (const el of document.querySelectorAll(`[${DRAWER_PROXY_ATTR}]`)) {
    el.removeAttribute(DRAWER_PROXY_ATTR);
  }
}

function runNativeDrawerAction(mode: "profile" | "logout" | "settings"): void {
  const trigger = lastHamburgerBtn;
  if (!trigger || !trigger.isConnected) {
    if (mode === "settings") location.assign("/preferences");
    return;
  }
  proxyMode = mode;
  if (proxyTimer !== null) window.clearTimeout(proxyTimer);
  proxyTimer = window.setTimeout(() => {
    document.dispatchEvent(
      new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
    );
    finishProxyDrawer();
    if (mode === "settings") location.assign("/preferences");
  }, 900);
  trigger.dataset.spotibaiBypassTooltip = "1";
  trigger.click();
  delete trigger.dataset.spotibaiBypassTooltip;
}

async function openProfile(): Promise<void> {
  closeProfileTooltip();
  const direct = document.querySelector<HTMLAnchorElement>(
    'a[href^="/user/"], a[href*="open.spotify.com/user/"]',
  );
  if (direct?.getAttribute("href")) {
    location.assign(direct.getAttribute("href")!);
    return;
  }
  const s = window.__spotibaiSpotifySession;
  if (s?.auth) {
    try {
      const headers: Record<string, string> = {
        authorization: s.auth,
        accept: "application/json",
      };
      if (s.clientToken) headers["client-token"] = s.clientToken;
      const resp = await fetch("https://api.spotify.com/v1/me", { headers });
      if (resp.ok) {
        const data = (await resp.json()) as { id?: string };
        if (data.id) {
          location.assign(`/user/${encodeURIComponent(data.id)}`);
          return;
        }
      }
    } catch {
      // Fall through to Spotify's native drawer action.
    }
  }
  runNativeDrawerAction("profile");
}

function iconSvg(pathD: string): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "16");
  svg.setAttribute("height", "16");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.9");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");
  const p = document.createElementNS("http://www.w3.org/2000/svg", "path");
  p.setAttribute("d", pathD);
  svg.appendChild(p);
  return svg;
}

function buildTooltipButton(
  label: string,
  iconPath: string,
  onClick: () => void,
  extraAttrs?: Record<string, string>,
): HTMLButtonElement {
  const btn = document.createElement("button");
  btn.type = "button";
  btn.setAttribute("role", "menuitem");
  btn.className = "spotibai-tip-item";
  if (extraAttrs) {
    for (const [k, v] of Object.entries(extraAttrs)) {
      btn.setAttribute(k, v);
    }
  }
  const left = document.createElement("span");
  left.className = "spotibai-tip-left";
  left.appendChild(iconSvg(iconPath));
  const text = document.createElement("span");
  text.textContent = label;
  if (extraAttrs && UPDATE_MENU_ATTR in extraAttrs) {
    text.className = "spotibai-upd-label";
  }
  left.appendChild(text);
  btn.appendChild(left);
  if (extraAttrs && UPDATE_MENU_ATTR in extraAttrs) {
    const ver = document.createElement("span");
    ver.className = "spotibai-upd-ver";
    ver.textContent = updater.currentVersion ? `v${updater.currentVersion}` : "";
    btn.appendChild(ver);
  }
  btn.addEventListener("click", (e) => {
    e.preventDefault();
    e.stopPropagation();
    onClick();
  });
  return btn;
}

function renderProfileTooltip(): void {
  const cb = activeCallbacks;
  if (!cb || !document.body) return;

  if (!tooltipEl) {
    tooltipEl = document.createElement("div");
    tooltipEl.id = PROFILE_TOOLTIP_ID;
    tooltipEl.setAttribute("role", "menu");
    tooltipEl.setAttribute("aria-label", "Menu");
    document.body.appendChild(tooltipEl);
  }

  tooltipEl.replaceChildren();
  const signedOut = isSignedOut();

  if (signedOut) {
    tooltipEl.appendChild(
      buildTooltipButton(
        "Log in",
        "M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4M10 17l5-5-5-5M15 12H3",
        triggerLogin,
      ),
    );
  } else {
    tooltipEl.appendChild(
      buildTooltipButton(
        "Profile",
        "M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2M12 11a4 4 0 1 0 0-8 4 4 0 0 0 0 8z",
        () => void openProfile(),
      ),
    );
  }

  tooltipEl.appendChild(
    buildTooltipButton(
      "Downloads",
      "M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4M7 10l5 5 5-5M12 15V3",
      () => {
        closeProfileTooltip();
        cb.openDownloads();
      },
      { [MENU_ITEM_ATTR]: "true" },
    ),
  );

  tooltipEl.appendChild(
    buildTooltipButton(
      formatUpdateMenuLabel(),
      "M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16M3 21v-5h5M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8M21 3v5h-5",
      () => {
        closeProfileTooltip();
        cb.onUpdateClick();
      },
      { [UPDATE_MENU_ATTR]: "true" },
    ),
  );

  if (!signedOut) {
    const sep = document.createElement("div");
    sep.className = "spotibai-tip-sep";
    sep.setAttribute("role", "separator");
    tooltipEl.appendChild(sep);

    tooltipEl.appendChild(
      buildTooltipButton(
        "Settings",
        "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.604.852.997 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z",
        () => {
          closeProfileTooltip();
          location.assign("/preferences");
        },
      ),
    );

    tooltipEl.appendChild(
      buildTooltipButton(
        "Log out",
        "M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9",
        () => {
          closeProfileTooltip();
          runNativeDrawerAction("logout");
        },
      ),
    );
  }

  const count = cb.activeCount();
  if (count > 0) {
    const dlBtn = tooltipEl.querySelector(`button[${MENU_ITEM_ATTR}]`);
    if (dlBtn) {
      const badge = document.createElement("span");
      badge.className = "spotibai-dl-menu-badge";
      badge.textContent = String(count);
      dlBtn.appendChild(badge);
    }
  }
}

export function isProfileTooltipOpen(): boolean {
  return tooltipOpen;
}

export function closeProfileTooltip(): boolean {
  if (!tooltipOpen) return false;
  tooltipOpen = false;
  if (tooltipEl) {
    tooltipEl.removeAttribute("data-open");
  }
  return true;
}

function positionProfileTooltip(anchor: HTMLElement): void {
  if (!tooltipEl) return;
  const r = anchor.getBoundingClientRect();
  const top = Math.min(window.innerHeight - 240, Math.max(10, Math.round(r.bottom + 8)));
  const right = Math.max(12, Math.round(window.innerWidth - r.right));
  tooltipEl.style.top = `${top}px`;
  tooltipEl.style.right = `${right}px`;
  tooltipEl.style.left = "auto";
}

function openProfileTooltip(anchor: HTMLElement): void {
  lastHamburgerBtn = anchor;
  renderProfileTooltip();
  if (!tooltipEl) return;
  positionProfileTooltip(anchor);
  tooltipOpen = true;
  tooltipEl.setAttribute("data-open", "true");
}

function tryHandleProxyDrawer(): boolean {
  if (!proxyMode) return false;
  const mode = proxyMode;
  for (const menu of document.querySelectorAll<HTMLElement>(
    '[role="menu"], [role="dialog"]',
  )) {
    if (menu.closest(SPOTIBAI_GUARD)) continue;
    if (!isProfileMenu(menu) && !menu.querySelector("a[href*='/user/']")) {
      continue;
    }
    menu.setAttribute(DRAWER_PROXY_ATTR, "true");
    const targetText =
      mode === "logout"
        ? "log out"
        : mode === "profile"
          ? "profile"
          : "settings";
    const items = Array.from(
      menu.querySelectorAll<HTMLElement>('[role="menuitem"], a, button'),
    );
    const hit = items.find((el) => norm(el.textContent) === targetText);
    if (hit) {
      finishProxyDrawer();
      hit.click();
      return true;
    }
  }
  return false;
}

function looksLikeMediaSheet(el: HTMLElement): boolean {
  if (el.closest(SPOTIBAI_GUARD)) return false;
  if (isProfileMenu(el)) return false;
  const items = el.querySelectorAll('[role="menuitem"], ul li button, ul li a');
  if (items.length < 2) return false;
  let hits = 0;
  for (const item of items) {
    const label = norm(item.textContent);
    if (MEDIA_ACTION_KEYWORDS.some((kw) => label.includes(kw))) {
      hits++;
      if (hits >= 1) return true;
    }
  }
  return false;
}

function hideUpsellRowsInsideMenu(menu: HTMLElement): void {
  for (const item of menu.querySelectorAll<HTMLElement>(
    '[role="menuitem"], a, button',
  )) {
    if (item.closest("[data-spotibai-context-dl-row]")) continue;
    const label = norm(item.textContent);
    const href = (item.getAttribute("href") || "").toLowerCase();
    if (
      UPSELL_MENU_LABELS.has(label) ||
      href.includes("/download") ||
      href.includes("/signup") ||
      href.startsWith("spotify:")
    ) {
      const row = item.closest<HTMLElement>("li") ?? item;
      row.style.setProperty("display", "none", "important");
      row.setAttribute("aria-hidden", "true");
    }
  }
}

function positionFloatingTooltip(menu: HTMLElement): void {
  const anchor =
    lastMoreAnchor && Date.now() - lastMoreAnchor.capturedAt < 15_000
      ? lastMoreAnchor
      : null;

  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const pad = 12;
  const maxW = Math.min(268, vw - pad * 2);
  menu.style.setProperty("width", `${maxW}px`, "important");
  menu.style.setProperty("max-width", `${maxW}px`, "important");

  const mr = menu.getBoundingClientRect();
  const mh = Math.min(mr.height || 260, Math.round(vh * 0.65));

  let left: number;
  let top: number;
  let originY = "top";
  let originX = "right";

  if (anchor) {
    left = Math.min(vw - maxW - pad, Math.max(pad, Math.round(anchor.right - maxW)));
    const spaceBelow = vh - anchor.bottom - pad;
    const spaceAbove = anchor.top - pad;
    if (spaceBelow >= mh || spaceBelow >= spaceAbove) {
      top = Math.max(pad, Math.min(vh - mh - pad, Math.round(anchor.bottom + 8)));
      originY = "top";
    } else {
      top = Math.max(pad, Math.round(anchor.top - mh - 8));
      originY = "bottom";
    }
    originX = anchor.cx < vw / 2 ? "left" : "right";
  } else {
    left = Math.round((vw - maxW) / 2);
    top = Math.max(pad, Math.round((vh - mh) / 2));
    originY = "center";
    originX = "center";
  }

  menu.style.setProperty("left", `${left}px`, "important");
  menu.style.setProperty("top", `${top}px`, "important");
  menu.style.setProperty("right", "auto", "important");
  menu.style.setProperty("bottom", "auto", "important");
  menu.style.setProperty("transform-origin", `${originY} ${originX}`, "important");
}

function tagTooltipBackdrop(menu: HTMLElement): void {
  let parent = menu.parentElement;
  for (let depth = 0; depth < 3 && parent && parent !== document.body; depth++) {
    const cs = getComputedStyle(parent);
    const r = parent.getBoundingClientRect();
    const coversScreen =
      (cs.position === "fixed" || cs.position === "absolute") &&
      r.width >= window.innerWidth * 0.9 &&
      r.height >= window.innerHeight * 0.8;
    if (coversScreen) {
      parent.setAttribute(TOOLTIP_BACKDROP_ATTR, "true");
    }
    parent = parent.parentElement;
  }
}

export function syncMobileFloatingTooltips(): void {
  if (tryHandleProxyDrawer()) return;
  if (!isMobileWebActive()) return;

  for (const el of document.querySelectorAll<HTMLElement>(
    '[role="menu"], [role="dialog"]',
  )) {
    if (el.closest(SPOTIBAI_GUARD)) continue;
    if (el.hasAttribute(DRAWER_PROXY_ATTR)) continue;
    if (isProfileMenu(el)) continue;
    if (!looksLikeMediaSheet(el)) continue;

    hideUpsellRowsInsideMenu(el);
    if (!el.hasAttribute(FLOATING_TOOLTIP_ATTR)) {
      el.setAttribute(FLOATING_TOOLTIP_ATTR, "true");
      tagTooltipBackdrop(el);
    }
    positionFloatingTooltip(el);
  }
}

export function installMobileTooltips(cb: MobileTooltipCallbacks): void {
  activeCallbacks = cb;

  window.addEventListener(
    "pointerdown",
    (e) => {
      if (!(e.target instanceof Element)) return;
      const moreBtn = e.target.closest(
        '[data-testid="more-button"], button[aria-label*="More options" i], button[aria-label="More" i]',
      );
      if (moreBtn && !moreBtn.closest(SPOTIBAI_GUARD)) {
        lastMoreAnchor = captureAnchor(moreBtn);
      }
    },
    { capture: true },
  );

  window.addEventListener(
    "click",
    (e) => {
      if (!(e.target instanceof Element)) return;
      if (tooltipOpen && !e.target.closest(`#${PROFILE_TOOLTIP_ID}`)) {
        const hitBtn = isTopRightHamburgerButton(e.target);
        if (!hitBtn) {
          closeProfileTooltip();
        }
      }
      if (!isMobileWebActive()) return;

      const moreBtn = e.target.closest(
        '[data-testid="more-button"], button[aria-label*="More options" i], button[aria-label="More" i]',
      );
      if (moreBtn && !moreBtn.closest(SPOTIBAI_GUARD)) {
        lastMoreAnchor = captureAnchor(moreBtn);
        return;
      }

      const hamburger = isTopRightHamburgerButton(e.target);
      if (!hamburger || hamburger.dataset.spotibaiBypassTooltip === "1") return;

      e.preventDefault();
      e.stopPropagation();
      e.stopImmediatePropagation();
      if (tooltipOpen) closeProfileTooltip();
      else openProfileTooltip(hamburger);
    },
    { capture: true },
  );

  window.addEventListener(
    "keydown",
    (e) => {
      if (e.key === "Escape" && tooltipOpen) {
        e.preventDefault();
        closeProfileTooltip();
      }
    },
    { capture: true },
  );

  window.addEventListener(
    "resize",
    () => {
      if (tooltipOpen && lastHamburgerBtn?.isConnected) {
        positionProfileTooltip(lastHamburgerBtn);
      }
    },
    { passive: true },
  );
}
