import { updater } from "../updater/updater.svelte";
import {
  MENU_ITEM_ATTR,
  SESSION_MENU_ATTR,
  UPDATE_MENU_ATTR,
} from "./menuStyles";

export function formatUpdateMenuLabel(): string {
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

export function updateMenuButtons(): void {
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

export function updateMenuBadges(count: number): void {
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

export function isProfileMenu(menu: Element): boolean {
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

export interface ProfileMenuCallbacks {
  activeCount: () => number;
  openDownloads: () => void;
  onUpdateClick: () => void;
  closeSpotifyMenu: () => void;
}

export function injectProfileMenuItem(cb: ProfileMenuCallbacks): void {
  for (const menu of document.querySelectorAll<HTMLElement>('[role="menu"]')) {
    if (menu.id === "spotibai-profile-tooltip") continue;
    if (!isProfileMenu(menu)) continue;
    const isMobileDrawer =
      document.documentElement.hasAttribute("data-spotibai-mobile-web") ||
      menu.getBoundingClientRect().height > window.innerHeight * 0.5;
    if (isMobileDrawer) {
      menu.setAttribute("data-spotibai-mobile-drawer", "true");
    }

    const menuItems = Array.from(
      menu.querySelectorAll<HTMLElement>('[role="menuitem"], a, button'),
    );
    const findDrawerItem = (label: string) =>
      menuItems.find(
        (el) => (el.textContent || "").trim().toLowerCase() === label,
      );
    const drawerRow =
      findDrawerItem("profile")?.parentElement ??
      findDrawerItem("log out")?.parentElement ??
      null;
    const list: Element =
      menu.querySelector("ul") ??
      (isMobileDrawer &&
      drawerRow?.parentElement &&
      drawerRow.parentElement !== menu
        ? drawerRow.parentElement
        : menu);
    const rowTag = list.tagName === "UL" ? "li" : "div";

    if (!menu.querySelector(`[${MENU_ITEM_ATTR}]`)) {
      const li = document.createElement(rowTag);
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
        cb.openDownloads();
      });
      li.appendChild(btn);

      const rows = Array.from(list.children);
      const findRow = (name: string) =>
        rows.find((r) => (r.textContent || "").trim().toLowerCase() === name);
      const profileRow = findRow("profile");
      const logoutRow = findRow("log out");
      const settingsRow = findRow("settings");
      const recentsRow = findRow("recents");

      if (isMobileDrawer && profileRow?.nextSibling) {
        list.insertBefore(li, profileRow.nextSibling);
      } else if (isMobileDrawer && logoutRow) {
        list.insertBefore(li, logoutRow);
      } else if (settingsRow) {
        list.insertBefore(li, settingsRow);
      } else if (recentsRow?.nextSibling) {
        list.insertBefore(li, recentsRow.nextSibling);
      } else {
        list.insertBefore(li, list.firstChild);
      }
    }

    if (!menu.querySelector(`[${UPDATE_MENU_ATTR}]`)) {
      const updLi = document.createElement(rowTag);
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
      verEl.textContent = updater.currentVersion
        ? `v${updater.currentVersion}`
        : "";

      updBtn.append(labelEl, verEl);
      updBtn.addEventListener("click", (e) => {
        e.preventDefault();
        e.stopPropagation();
        cb.onUpdateClick();
      });
      updLi.appendChild(updBtn);

      const rows = Array.from(list.children);
      const dlRow = rows.find((r) =>
        r.hasAttribute("data-spotibai-downloads-row"),
      );
      const settingsRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "settings",
      );
      const logoutRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "log out",
      );
      if (dlRow?.nextSibling) {
        list.insertBefore(updLi, dlRow.nextSibling);
      } else if (settingsRow?.nextSibling) {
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
        cb.closeSpotifyMenu();
        window.chrome?.webview?.postMessage("spotibai:copy-session");
      });
      sesLi.appendChild(sesBtn);

      const rows = Array.from(list.children);
      const updRow = rows.find((r) =>
        r.hasAttribute("data-spotibai-update-row"),
      );
      const logoutRow = rows.find(
        (r) => (r.textContent || "").trim().toLowerCase() === "log out",
      );
      if (updRow?.nextSibling) {
        list.insertBefore(sesLi, updRow.nextSibling);
      } else if (logoutRow) {
        list.insertBefore(sesLi, logoutRow);
      } else {
        list.appendChild(sesLi);
      }
    }
  }
  updateMenuBadges(cb.activeCount());
  updateMenuButtons();
}
