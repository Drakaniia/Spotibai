import { installAdSkipper } from "./adSkipper";
import {
  BASE_CSS,
  injectStyle,
  isAllowedUrl,
  isEditable,
  shouldRunLockdown,
} from "./lockdownPolicy";

// Only run JS/DOM lockdown in the top-level Spotify player frame so login pages,
// reCAPTCHA iframes, and third-party OAuth hosts never see modified globals or DOM mutations.
if (
  !window.__spotibaiLockdown &&
  shouldRunLockdown(window.location.hostname, window.top === window)
) {
  window.__spotibaiLockdown = true;

  // Block browser context menu (Back / Forward / Inspect / Open in new tab)
  window.addEventListener(
    "contextmenu",
    (e) => {
      e.preventDefault();
    },
    { capture: true },
  );

  // Block browser reload / devtools / popup shortcuts while keeping Back/Forward, Spotify shortcuts & text editing intact
  window.addEventListener(
    "keydown",
    (e) => {
      const key = e.key;
      const lower = key.toLowerCase();
      const ctrlOrMeta = e.ctrlKey || e.metaKey;

      if (
        key === "F5" ||
        key === "F12" ||
        (e.altKey && key === "Home") ||
        (key === "Backspace" && !isEditable(e.target)) ||
        (ctrlOrMeta &&
          !e.altKey &&
          (lower === "l" ||
            lower === "r" ||
            lower === "p" ||
            lower === "s" ||
            lower === "u" ||
            lower === "n" ||
            lower === "t" ||
            lower === "o")) ||
        (ctrlOrMeta &&
          e.shiftKey &&
          (lower === "i" || lower === "j" || lower === "c"))
      ) {
        e.preventDefault();
        e.stopPropagation();
      }
    },
    { capture: true },
  );

  // Block external links and spotify:// protocol handoffs
  window.addEventListener(
    "click",
    (e) => {
      const anchor =
        e.target instanceof Element ? e.target.closest("a[href]") : null;
      if (!anchor) return;
      const href = anchor.getAttribute("href");
      if (!href || href.startsWith("#")) return;
      if (!isAllowedUrl(href)) {
        e.preventDefault();
        e.stopPropagation();
      }
    },
    { capture: true },
  );

  // Prevent popups escaping the allowlist; bounce allowed URLs in-place on open.spotify.com.
  window.open = function (url?: string | URL): Window | null {
    const raw = typeof url === "string" ? url : url?.toString();
    if (typeof raw === "string" && isAllowedUrl(raw)) {
      window.location.assign(raw);
    }
    return null;
  };

  if (window.location.hostname === "open.spotify.com") {
    installAdSkipper();

    // Capture Spotify's active session headers & color-lyrics responses so Spotibai's fullscreen player
    // can fetch Spotify's own synced lyrics directly without ever opening Spotify's lyrics page/sidebar.
    const session = (window.__spotibaiSpotifySession ??= {
      auth: null,
      clientToken: null,
      appVersion: null,
      currentTrackId: null,
      lyricsCache: new Map<string, unknown>(),
    });

    const captureHeader = (name: string, value: string | null | undefined) => {
      if (!value) return;
      const lower = name.toLowerCase();
      if (lower === "authorization" && value.startsWith("Bearer ")) {
        session.auth = value;
      } else if (lower === "client-token") {
        session.clientToken = value;
      } else if (lower === "spotify-app-version") {
        session.appVersion = value;
      }
    };

    const readHeaders = (headers: HeadersInit | undefined) => {
      if (!headers) return;
      if (headers instanceof Headers) {
        headers.forEach((v, k) => captureHeader(k, v));
      } else if (Array.isArray(headers)) {
        for (const [k, v] of headers) captureHeader(k, v);
      } else {
        for (const [k, v] of Object.entries(headers)) captureHeader(k, v);
      }
    };

    const origSessionFetch = window.fetch;
    if (typeof origSessionFetch === "function") {
      window.fetch = function (
        input: RequestInfo | URL,
        init?: RequestInit,
      ): Promise<Response> {
        const reqUrl =
          typeof input === "string"
            ? input
            : input instanceof URL
              ? input.href
              : input?.url || "";
        if (/(?:^https:\/\/[^/]*spotify\.com\/|spclient)/i.test(reqUrl)) {
          try {
            if (input instanceof Request) readHeaders(input.headers);
            readHeaders(init?.headers);
          } catch {}
        }
        const promise = Reflect.apply(origSessionFetch, this, [input, init]);
        const lyricsMatch = reqUrl.match(
          /\/color-lyrics\/v2\/track\/([A-Za-z0-9]{22})\b/,
        );
        if (lyricsMatch) {
          const trackId = lyricsMatch[1]!;
          promise
            .then((resp) => {
              if (!resp || !resp.ok) return;
              return resp
                .clone()
                .json()
                .then((data) => {
                  session.lyricsCache.set(trackId, data);
                })
                .catch(() => {});
            })
            .catch(() => {});
        }
        return promise;
      };
    }

    // Disable Document Picture-in-Picture / Miniplayer feature completely.
    const rejectPip = () =>
      Promise.reject(new DOMException("Miniplayer is disabled", "NotAllowedError"));
    try {
      const docPip = (
        window as Window & {
          documentPictureInPicture?: { requestWindow?: () => Promise<Window> };
        }
      ).documentPictureInPicture;
      if (docPip && typeof docPip === "object") {
        Object.defineProperty(docPip, "requestWindow", {
          value: rejectPip,
          writable: false,
          configurable: false,
        });
      }
      const docPipProto = (
        window as unknown as {
          DocumentPictureInPicture?: { prototype?: object };
        }
      ).DocumentPictureInPicture?.prototype;
      if (docPipProto) {
        Object.defineProperty(docPipProto, "requestWindow", {
          value: rejectPip,
          writable: false,
          configurable: false,
        });
      }
    } catch {}
    try {
      Object.defineProperty(Document.prototype, "pictureInPictureEnabled", {
        get: () => false,
        configurable: false,
      });
    } catch {}
    try {
      Object.defineProperty(
        HTMLVideoElement.prototype,
        "requestPictureInPicture",
        {
          value: rejectPip,
          writable: false,
          configurable: false,
        },
      );
    } catch {}
    window.addEventListener(
      "click",
      (e) => {
        const target = e.target instanceof Element ? e.target : null;
        if (!target) return;
        if (
          target.closest(
            'button[data-testid="lyrics-button"], button[data-testid="pip-toggle-button"], button[data-testid="miniplayer-button"], button[data-testid="fullscreen-mode-button"], [data-testid="now-playing-bar"] button[aria-label*="Lyrics" i], [data-testid="now-playing-bar"] button[aria-label*="Miniplayer" i], [data-testid="now-playing-bar"] button[aria-label*="Mini player" i], [data-testid="now-playing-bar"] button[aria-label*="Picture-in-Picture" i], [data-testid="now-playing-bar"] button[aria-label*="full screen" i]:not([data-spotibai-fullscreen-btn])',
          )
        ) {
          e.preventDefault();
          e.stopPropagation();
          e.stopImmediatePropagation();
        }
      },
      { capture: true },
    );
  }

  window.__spotibaiInjectCss = (css: string) =>
    injectStyle("spotibai-cosmetic-css", css);

  if (document.documentElement) {
    injectStyle("spotibai-base-css", BASE_CSS);
  } else {
    document.addEventListener(
      "DOMContentLoaded",
      () => injectStyle("spotibai-base-css", BASE_CSS),
      { once: true },
    );
  }

  // Also remove OneTrust / custom cookie consent banners and hide Spotify's "Download app" & "Sign up" prompts.
  const HIDDEN_DOWNLOAD_LABELS = new Set([
    "download app",
    "install app",
    "download spotify",
    "download the free app",
    "get the app",
    "open in desktop app",
  ]);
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
      el.closest("#spotibai-downloads-host") ||
      el.closest("#spotibai-update-host") ||
      el.hasAttribute("data-spotibai-context-dl") ||
      el.hasAttribute("data-spotibai-downloads-item") ||
      el.hasAttribute("data-spotibai-update-item")
    ) {
      return false;
    }
    const href = el.getAttribute("href") || "";
    const aria = el.getAttribute("aria-label") || "";
    return (
      /^\/download(?:[/?#]|$)/i.test(href) ||
      /spotify\.com\/download/i.test(href) ||
      HIDDEN_DOWNLOAD_LABELS.has(normalizeLabel(aria)) ||
      HIDDEN_DOWNLOAD_LABELS.has(normalizeLabel(el.textContent || ""))
    );
  };
  const CORE_PROFILE_MENU_LABELS = new Set([
    "profile",
    "recents",
    "settings",
    "log out",
    "logout",
  ]);
  const isProfileMenuRoot = (el: Element): boolean =>
    Array.from(el.querySelectorAll('[role="menuitem"]')).some((item) =>
      CORE_PROFILE_MENU_LABELS.has(
        normalizeLabel(item.textContent || "").replace(/\d+$/, "").trim(),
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
  const hideYourUpdates = () => {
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
        const hadSeparator =
          prev instanceof HTMLElement && isMenuSeparator(prev);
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
  };
  const SETTINGS_CONTROL_SELECTOR =
    'input, select, [role="switch"], [role="combobox"]';
  const hideSettingsPlaybackUpsell = () => {
    if (
      !/^\/(?:intl-[^/]+\/)?preferences(?:\/|$)/i.test(
        window.location.pathname,
      )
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
      if (!text.includes("fine-tune your sound")) {
        continue;
      }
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
        const parentText = normalizeLabel(
          target.parentElement.textContent || "",
        );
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
  };
  const cleanupSpotifyUi = () => {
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
    const host = window.location.hostname;
    if (host === "open.spotify.com") {
      // Hide Spotify's right-panel "Download Spotify for ..." upsell card and restore the column
      // automatically if the panel switches to real content (e.g. Queue or Now Playing View).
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
        if (
          el.closest("#spotibai-downloads-host") ||
          el.closest("#spotibai-update-host")
        ) {
          continue;
        }
        const label = normalizeLabel(el.textContent || "");
        const aria = normalizeLabel(el.getAttribute("aria-label") || "");
        const isSignup =
          label === "sign up" ||
          label === "sign up free" ||
          aria === "sign up" ||
          aria === "sign up free" ||
          el.getAttribute("data-testid") === "signup-button";
        if (isSpotifyDownloadEl(el) || isSignup) {
          // Hide instead of removing so React can unmount modals cleanly.
          hideEl(el.closest<HTMLElement>('[role="menu"] li') ?? el);
        }
      }
      hideYourUpdates();
      hideSettingsPlaybackUpsell();
    }
  };
  const cookieObserver = new MutationObserver(cleanupSpotifyUi);
  cookieObserver.observe(document, { childList: true, subtree: true });
  if (document.body) cleanupSpotifyUi();
  else
    document.addEventListener("DOMContentLoaded", cleanupSpotifyUi, {
      once: true,
    });
}
