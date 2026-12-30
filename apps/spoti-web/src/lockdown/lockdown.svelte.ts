import { installAdSkipper } from "./adSkipper";
import { BASE_CSS, injectStyle, isAllowedUrl, isEditable } from "./lockdownPolicy";

if (!window.__spotibaiLockdown) {
  window.__spotibaiLockdown = true;

  // Block browser context menu (Back / Forward / Inspect / Open in new tab)
  window.addEventListener(
    "contextmenu",
    (e) => {
      e.preventDefault();
    },
    { capture: true },
  );

  // Block mouse Back/Forward side buttons
  for (const evt of ["mousedown", "mouseup", "auxclick"] as const) {
    window.addEventListener(
      evt,
      (e) => {
        if (e.button === 3 || e.button === 4) {
          e.preventDefault();
          e.stopPropagation();
        }
      },
      { capture: true },
    );
  }

  // Block browser navigation / reload / devtools shortcuts while keeping Spotify shortcuts & text editing intact
  window.addEventListener(
    "keydown",
    (e) => {
      const key = e.key;
      const lower = key.toLowerCase();
      const ctrlOrMeta = e.ctrlKey || e.metaKey;

      if (
        key === "BrowserBack" ||
        key === "BrowserForward" ||
        key === "F5" ||
        key === "F12" ||
        (e.altKey &&
          (key === "ArrowLeft" || key === "ArrowRight" || key === "Home")) ||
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

  // Prevent popups escaping the allowlist; bounce allowed OAuth popups in-place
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

  // Also remove OneTrust / custom cookie consent banners if injected dynamically.
  const removeCookieBanners = () => {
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
  };
  const cookieObserver = new MutationObserver(removeCookieBanners);
  cookieObserver.observe(document, { childList: true, subtree: true });
  if (document.body) removeCookieBanners();
  else
    document.addEventListener("DOMContentLoaded", removeCookieBanners, {
      once: true,
    });
}
