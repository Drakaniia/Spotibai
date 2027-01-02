const HIDDEN_DOWNLOAD_LABELS = new Set([
  "download app",
  "install app",
  "download spotify",
  "download the free app",
  "get the app",
  "get app",
  "get the free app",
  "open app",
  "open in app",
  "open in desktop app",
  "use app",
  "use the app",
  "continue in app",
  "listen in app",
  "switch to app",
]);

const SIGNUP_LABELS = new Set([
  "sign up",
  "sign up free",
  "sign up for free",
  "get spotify free",
  "create account",
  "join for free",
]);

const SPOTIBAI_UI_GUARD =
  "#spotibai-downloads-host, #spotibai-update-host, #spotibai-navigation, #spotibai-library-host, #spotibai-fullscreen-host, #spotibai-profile-tooltip";

const CORE_PROFILE_MENU_LABELS = new Set([
  "profile",
  "recents",
  "settings",
  "log out",
  "logout",
]);

const SETTINGS_CONTROL_SELECTOR =
  'input, select, [role="switch"], [role="combobox"]';

const normalizeLabel = (text: string) =>
  text.replace(/\s+/g, " ").trim().toLowerCase();

const hideEl = (target: HTMLElement) => {
  target.dataset.spotibaiHidden = "1";
  target.style.setProperty("display", "none", "important");
  target.setAttribute("aria-hidden", "true");
  target.setAttribute("hidden", "");
  target.setAttribute("tabindex", "-1");
};

const isSpotifyDownloadEl = (el: Element): boolean => {
  if (
    el.closest(SPOTIBAI_UI_GUARD) ||
    el.hasAttribute("data-spotibai-context-dl") ||
    el.hasAttribute("data-spotibai-downloads-item") ||
    el.hasAttribute("data-spotibai-update-item") ||
    el.hasAttribute("data-spotibai-playlist-dl")
  ) {
    return false;
  }
  const href = el.getAttribute("href") || "";
  const aria = el.getAttribute("aria-label") || "";
  const testId = (el.getAttribute("data-testid") || "").toLowerCase();
  return (
    /^\/download(?:[/?#]|$)/i.test(href) ||
    /spotify\.com\/download/i.test(href) ||
    /^spotify:/i.test(href) ||
    /spotify\.(?:app\.)?link/i.test(href) ||
    /play\.google\.com\/store|apps\.apple\.com/i.test(href) ||
    testId.includes("open-app") ||
    testId.includes("open-in-app") ||
    testId.includes("get-app") ||
    testId.includes("install-app") ||
    testId.includes("download-app") ||
    HIDDEN_DOWNLOAD_LABELS.has(normalizeLabel(aria)) ||
    HIDDEN_DOWNLOAD_LABELS.has(normalizeLabel(el.textContent || ""))
  );
};

const isSignupEl = (el: Element): boolean => {
  if (el.closest(SPOTIBAI_UI_GUARD)) return false;
  const label = normalizeLabel(el.textContent || "");
  const aria = normalizeLabel(el.getAttribute("aria-label") || "");
  const href = el.getAttribute("href") || "";
  const testId = (el.getAttribute("data-testid") || "").toLowerCase();
  return (
    SIGNUP_LABELS.has(label) ||
    SIGNUP_LABELS.has(aria) ||
    testId === "signup-button" ||
    testId === "signup-link" ||
    testId === "sign-up-link" ||
    /\/signup(?:[/?#]|$)/i.test(href) ||
    /\/get-started(?:[/?#]|$)/i.test(href)
  );
};

const isProfileMenuRoot = (el: Element): boolean =>
  Array.from(el.querySelectorAll('[role="menuitem"]')).some((item) =>
    CORE_PROFILE_MENU_LABELS.has(
      normalizeLabel(item.textContent || "")
        .replace(/\d+$/, "")
        .trim(),
    ),
  );

const hasProtectedMenuItem = (el: Element): boolean =>
  el.matches(
    "[data-spotibai-downloads-item], [data-spotibai-update-item], [data-spotibai-session-item], [data-spotibai-context-dl]",
  ) ||
  Boolean(
    el.querySelector(
      "[data-spotibai-downloads-item], [data-spotibai-update-item], [data-spotibai-session-item], [data-spotibai-context-dl]",
    ),
  ) ||
  isProfileMenuRoot(el);

const isMenuSeparator = (el: HTMLElement): boolean =>
  el.getAttribute("role") === "separator" ||
  el.tagName === "HR" ||
  (!normalizeLabel(el.textContent || "") &&
    !el.querySelector("a, button, [role='menuitem']") &&
    (el.tagName === "LI" ||
      (() => {
        const h = el.getBoundingClientRect().height;
        return h > 0 && h <= 4;
      })()));

function hideYourUpdates(): void {
  const roots = new Set<HTMLElement>();
  for (const menu of document.querySelectorAll<HTMLElement>(
    '[role="menu"], [data-testid="user-widget-menu"]',
  )) {
    if (!isProfileMenuRoot(menu)) continue;
    const widget = menu.closest<HTMLElement>(
      '[data-testid="user-widget-menu"], [data-tippy-root]',
    );
    if (widget) {
      roots.add(widget);
    } else if (
      menu.parentElement &&
      menu.parentElement !== document.body &&
      menu.parentElement !== document.documentElement &&
      menu.parentElement.childElementCount <= 4
    ) {
      roots.add(menu.parentElement);
    } else {
      roots.add(menu);
    }
  }
  for (const root of roots) {
    for (const el of root.querySelectorAll<HTMLElement>("*")) {
      if (
        el.dataset.spotibaiHidden === "1" ||
        el.closest('[data-spotibai-hidden="1"]') ||
        el.closest("#spotibai-downloads-host") ||
        el.closest("#spotibai-update-host")
      ) {
        continue;
      }
      const label = normalizeLabel(el.textContent || "");
      const aria = normalizeLabel(el.getAttribute("aria-label") || "");
      if (label !== "your updates" && aria !== "your updates") continue;
      let target: HTMLElement = el;
      while (
        target.parentElement &&
        target.parentElement !== root &&
        target.parentElement !== document.body &&
        target.parentElement !== document.documentElement &&
        !target.parentElement.matches('[role="menu"], ul') &&
        !hasProtectedMenuItem(target.parentElement)
      ) {
        target = target.parentElement;
      }
      if (hasProtectedMenuItem(target)) continue;
      const prev = target.previousElementSibling;
      const hadSeparator = prev instanceof HTMLElement && isMenuSeparator(prev);
      if (hadSeparator) hideEl(prev);
      hideEl(target);
      if (target.tagName === "LI" || hadSeparator) {
        let sib = target.nextElementSibling;
        while (sib instanceof HTMLElement) {
          if (isMenuSeparator(sib) || hasProtectedMenuItem(sib)) break;
          hideEl(sib);
          sib = sib.nextElementSibling;
        }
      }
    }
  }
}

function hideSettingsPlaybackUpsell(): void {
  if (
    !/^\/(?:intl-[^/]+\/)?preferences(?:\/|$)/i.test(window.location.pathname)
  ) {
    return;
  }
  for (const el of document.querySelectorAll<HTMLElement>(
    "h1, h2, h3, h4, p, div, span",
  )) {
    if (
      el.dataset.spotibaiHidden === "1" ||
      el.closest('[data-spotibai-hidden="1"]')
    ) {
      continue;
    }
    const text = normalizeLabel(el.textContent || "");
    if (text.length === 0 || text.length > 160) continue;
    if (text === "listening activity and insights") {
      if (
        Array.from(el.children).some(
          (child) =>
            normalizeLabel(child.textContent || "") ===
            "listening activity and insights",
        )
      ) {
        continue;
      }
      const parent = el.parentElement;
      if (
        parent &&
        parent !== document.body &&
        parent !== document.documentElement &&
        !parent.matches('main, [role="main"]') &&
        parent.querySelectorAll(SETTINGS_CONTROL_SELECTOR).length <= 1 &&
        normalizeLabel(parent.textContent || "").length <= 450
      ) {
        hideEl(parent);
      } else {
        const next = el.nextElementSibling;
        if (
          next instanceof HTMLElement &&
          next.dataset.spotibaiHidden !== "1" &&
          next.querySelectorAll(SETTINGS_CONTROL_SELECTOR).length <= 1 &&
          normalizeLabel(next.textContent || "").length <= 450 &&
          normalizeLabel(next.textContent || "").includes("listening activity")
        ) {
          hideEl(next);
        }
        hideEl(el);
      }
      continue;
    }
    if (!text.includes("fine-tune your sound")) continue;
    if (
      Array.from(el.children).some((child) =>
        normalizeLabel(child.textContent || "").includes(
          "fine-tune your sound",
        ),
      )
    ) {
      continue;
    }
    let target: HTMLElement = el;
    while (
      target.parentElement &&
      target.parentElement !== document.body &&
      target.parentElement !== document.documentElement &&
      !target.parentElement.matches('main, [role="main"]') &&
      !target.parentElement.querySelector(SETTINGS_CONTROL_SELECTOR)
    ) {
      const parentText = normalizeLabel(target.parentElement.textContent || "");
      if (
        parentText.length > 900 ||
        parentText.includes("listening activity")
      ) {
        break;
      }
      target = target.parentElement;
    }
    if (target.querySelector(SETTINGS_CONTROL_SELECTOR)) continue;
    let prev = target.previousElementSibling;
    while (
      prev instanceof HTMLElement &&
      prev.dataset.spotibaiHidden !== "1" &&
      !prev.querySelector(SETTINGS_CONTROL_SELECTOR)
    ) {
      const prevLabel = normalizeLabel(prev.textContent || "");
      if (prevLabel !== "equalizer" && prevLabel !== "playback") break;
      hideEl(prev);
      prev = prev.previousElementSibling;
    }
    hideEl(target);
  }
}

function hideMobileWebFooterAndBanners(): void {
  for (const footer of document.querySelectorAll<HTMLElement>("footer")) {
    if (
      footer.dataset.spotibaiHidden === "1" ||
      footer.closest(SPOTIBAI_UI_GUARD) ||
      footer.matches(
        '[data-testid="now-playing-bar"], .mini-player, .spotibai-fs-bottom',
      )
    ) {
      continue;
    }
    hideEl(footer);
  }

  for (const el of document.querySelectorAll<HTMLElement>(
    'section, nav, div[role="contentinfo"], div',
  )) {
    if (
      el.dataset.spotibaiHidden === "1" ||
      el.closest('[data-spotibai-hidden="1"]') ||
      el.closest(SPOTIBAI_UI_GUARD) ||
      el.matches("main, #main, #main-view, body, html")
    ) {
      continue;
    }
    const text = normalizeLabel(el.textContent || "");
    if (text.length < 30 || text.length > 900) continue;

    const isLegalFooter =
      /©\s*\d{4}\s*spotify/.test(text) &&
      text.includes("legal") &&
      text.includes("privacy");
    const isSignupPromo =
      (text.includes("preview of spotify") &&
        text.includes("sign up to get unlimited")) ||
      (text.includes("sign up free") &&
        text.includes("unlimited songs and podcasts"));

    if (!isLegalFooter && !isSignupPromo) continue;
    const hasMatchingChild = Array.from(el.children).some((child) => {
      const ct = normalizeLabel(child.textContent || "");
      return (
        (isLegalFooter &&
          /©\s*\d{4}\s*spotify/.test(ct) &&
          ct.includes("legal") &&
          ct.includes("privacy")) ||
        (isSignupPromo &&
          ct.includes("sign up") &&
          (ct.includes("preview of spotify") || ct.includes("unlimited songs")))
      );
    });
    if (hasMatchingChild) continue;
    hideEl(el);
  }
}

function hideMobileWebUpsells(): void {
  for (const el of document.querySelectorAll<HTMLElement>(
    '[role="dialog"], [role="alertdialog"], [role="tooltip"], [data-tippy-root], div',
  )) {
    if (
      el.dataset.spotibaiHidden === "1" ||
      el.closest('[data-spotibai-hidden="1"]') ||
      el.closest(
        "#spotibai-downloads-host, #spotibai-update-host, #spotibai-navigation, #spotibai-library-host, #spotibai-fullscreen-host",
      )
    ) {
      continue;
    }
    const text = normalizeLabel(el.textContent || "");
    if (text.length < 24 || text.length > 420) continue;

    const isLibraryGetApp =
      (text.includes("enjoy your library") && text.includes("get app")) ||
      (text.includes("in the spotify app") &&
        text.includes("get app") &&
        text.includes("not now"));
    const isPremiumCard =
      (text.includes("get premium individual") ||
        (text.includes("get more out of your music") &&
          text.includes("premium"))) &&
      (text.includes("view all plans") || text.includes("terms apply"));

    if (!isLibraryGetApp && !isPremiumCard) continue;
    const hasMatchingChild = Array.from(el.children).some((child) => {
      const ct = normalizeLabel(child.textContent || "");
      return (
        (isLibraryGetApp &&
          ct.includes("get app") &&
          (ct.includes("enjoy your library") || ct.includes("not now"))) ||
        (isPremiumCard &&
          ct.includes("premium") &&
          (ct.includes("view all plans") || ct.includes("terms apply")))
      );
    });
    if (hasMatchingChild || el.matches("main, #main, body, html")) continue;
    hideEl(el);
  }

  for (const menu of document.querySelectorAll<HTMLElement>('[role="menu"]')) {
    if (menu.id === "spotibai-profile-tooltip") continue;
    if (!isProfileMenuRoot(menu)) continue;
    for (const item of menu.querySelectorAll<HTMLElement>(
      '[role="menuitem"], a, button',
    )) {
      if (item.dataset.spotibaiHidden === "1" || hasProtectedMenuItem(item)) {
        continue;
      }
      const label = normalizeLabel(item.textContent || "");
      const href = (item.getAttribute("href") || "").toLowerCase();
      if (
        label === "download" ||
        label === "premium" ||
        href.includes("/premium") ||
        href.includes("/download")
      ) {
        hideEl(item.closest<HTMLElement>("li") ?? item);
      }
    }
  }
}

function cleanupSpotifyUi(): void {
  for (const el of document.querySelectorAll(
    '#onetrust-consent-sdk, #onetrust-banner-sdk, .onetrust-pc-dark-filter, [data-testid="cookie-banner"]',
  )) {
    el.remove();
  }
  for (const el of document.querySelectorAll(
    '[role="region"], [role="dialog"], [role="alertdialog"]',
  )) {
    const text = el.textContent || "";
    if (
      text.length > 0 &&
      text.length < 700 &&
      text.includes("use cookies to personalize your experience") &&
      text.includes("Cookie Policy")
    ) {
      el.remove();
    }
  }
  if (window.location.hostname !== "open.spotify.com") return;

  const rightPanel = document.getElementById("Desktop_PanelContainer_Id");
  if (rightPanel) {
    const rightCol =
      rightPanel.closest<HTMLElement>(".Root > div > div") ?? rightPanel;
    const text = normalizeLabel(rightPanel.textContent || "");
    const isDownloadPanel =
      text.length > 0 &&
      text.length < 400 &&
      text.includes("download spotify") &&
      (text.includes("download the free app") ||
        text.includes("offline playback"));
    if (isDownloadPanel) {
      if (rightCol.dataset.spotibaiHidden !== "1") {
        rightCol.dataset.spotibaiHidden = "1";
        rightCol.style.setProperty("display", "none", "important");
        rightCol.setAttribute("aria-hidden", "true");
      }
    } else if (rightCol.dataset.spotibaiHidden === "1") {
      delete rightCol.dataset.spotibaiHidden;
      rightCol.style.removeProperty("display");
      rightCol.removeAttribute("aria-hidden");
    }
  }

  for (const el of document.querySelectorAll<HTMLElement>(
    'a, button, [role="button"], [role="menuitem"]',
  )) {
    if (el.dataset.spotibaiHidden === "1") continue;
    if (el.closest(SPOTIBAI_UI_GUARD)) {
      continue;
    }
    if (isSpotifyDownloadEl(el) || isSignupEl(el)) {
      hideEl(el.closest<HTMLElement>('[role="menu"] li') ?? el);
    }
  }

  hideYourUpdates();
  hideSettingsPlaybackUpsell();
  hideMobileWebUpsells();
  hideMobileWebFooterAndBanners();
}

export function installSpotifyUiCleanup(): void {
  const observer = new MutationObserver(cleanupSpotifyUi);
  observer.observe(document, { childList: true, subtree: true });
  if (document.body) cleanupSpotifyUi();
  else {
    document.addEventListener("DOMContentLoaded", cleanupSpotifyUi, {
      once: true,
    });
  }
}
