const ALLOWED_HOSTS = new Set([
  "open.spotify.com",
  "accounts.spotify.com",
  "login5.spotify.com",
  "challenge.spotify.com",
  "accounts.google.com",
  "accounts.youtube.com",
  "appleid.apple.com",
]);

function isAllowedUrl(raw: string | null | undefined): boolean {
  if (!raw || typeof raw !== "string") return false;
  try {
    const parsed = new URL(raw, window.location.href);
    if (parsed.protocol === "about:" && parsed.href === "about:blank") return true;
    return parsed.protocol === "https:" && ALLOWED_HOSTS.has(parsed.hostname.toLowerCase());
  } catch {
    return false;
  }
}

function isEditable(el: EventTarget | null): boolean {
  if (!el || !(el instanceof Element)) return false;
  const tag = el.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    (el instanceof HTMLElement && el.isContentEditable) ||
    el.closest("[contenteditable='true']") !== null
  );
}

// Inject baseline Spotify upsell & ad-slot hiding CSS
const BASE_CSS = `
  button[data-testid="upgrade-button"],
  a[data-testid="upgrade-button"],
  button[aria-label="Upgrade to Premium"],
  a[aria-label="Install App"],
  a[href^="/download"],
  [data-testid="leaderboard-ad-slot"],
  [data-testid="ad-slot-container"],
  [data-testid="hpto-parent-container"],
  [data-testid="sponsored-playlist-banner"],
  [data-testid="signup-bar"],
  div[aria-label="Advertisement"],
  a[data-context-item-type="ad"],
  #leaderboard-ad-element,
  .ads-container,
  [href^="https://adclick.g.doubleclick.net/"],
  #onetrust-consent-sdk,
  #onetrust-banner-sdk,
  #onetrust-pc-sdk,
  .onetrust-pc-dark-filter,
  [data-testid="cookie-banner"] {
    display: none !important;
  }
`;

function injectStyle(id: string, css: string): void {
  if (!css) return;
  const root = document.head || document.documentElement;
  if (!root) return;
  let style = document.getElementById(id) as HTMLStyleElement | null;
  if (!style) {
    style = document.createElement("style");
    style.id = id;
    root.appendChild(style);
  }
  style.textContent = css;
}

if (!window.__sputLockdown) {
  window.__sputLockdown = true;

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
        (e.altKey && (key === "ArrowLeft" || key === "ArrowRight" || key === "Home")) ||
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
        (ctrlOrMeta && e.shiftKey && (lower === "i" || lower === "j" || lower === "c"))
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
      const anchor = e.target instanceof Element ? e.target.closest("a[href]") : null;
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

  // Neutralize and auto-skip Spotify audio/video ads immediately without stalling at 0:00.
  if (window.location.hostname === "open.spotify.com") {
    const NOOP_MP3_DATA_URI =
      "data:audio/mp3;base64,SUQzBAAAAAAAI1RTU0UAAAAPAAADTGF2ZjU2LjQwLjEwMQAAAAAAAAAAAAAA//tUAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAASW5mbwAAAA8AAAAGAAADAABgYGBgYGBgYGBgYGBgYGBggICAgICAgICAgICAgICAgICgoKCgoKCgoKCgoKCgoKCgwMDAwMDAwMDAwMDAwMDAwMDg4ODg4ODg4ODg4ODg4ODg4P////////////////////8AAAAATGF2YzU2LjYwAAAAAAAAAAAAAAAAJAAAAAAAAAAAAwDNZKlY//sUZAAP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAETEFNRTMuOTkuNVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZB4P8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZDwP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZFoP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZHgP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZJYP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV";

    // 1. Replace Spotify's internal spotify:ad:* audio/video URLs with a 0.15s silent MP3.
    const onResolved: ProxyHandler<(...args: unknown[]) => unknown> = {
      apply(target, thisArg, args) {
        try {
          const item = args[0] as { _uri?: unknown; _url?: unknown } | undefined;
          if (item && typeof item._uri === "string" && item._uri.startsWith("spotify:ad:") && item._url) {
            item._url = NOOP_MP3_DATA_URI;
          }
        } catch {}
        return Reflect.apply(target, thisArg, args);
      },
    };
    const onThen: ProxyHandler<Promise<unknown>["then"]> = {
      apply(target, thisArg, args) {
        try {
          const fn = typeof args[0] === "function" ? args[0].toString() : undefined;
          if (fn && fn.includes("this._getCacheKey")) {
            args[0] = new Proxy(args[0] as (...a: unknown[]) => unknown, onResolved);
          }
        } catch {}
        return Reflect.apply(target, thisArg, args);
      },
    };
    window.Promise.prototype.then = new Proxy(window.Promise.prototype.then, onThen);

    // 2. Replace unencrypted v1 storage-resolve audio ad CDN URLs (real Widevine songs use /v2/).
    const STORAGE_RESOLVE_AD_RE =
      /spclient(?:\.wg)?\.spotify\.com\/storage-resolve\/files\/audio\/interactive\b/i;
    const AD_AUDIO_URL_RE =
      /https:\/\/[a-zA-Z0-9-]+\.?(?:spotifycdn\.com|scdn\.co)\/audio\/[0-9a-f]{40}(?:\?[^\s"\\]*)?/g;
    const origFetch = window.fetch;
    if (typeof origFetch === "function") {
      window.fetch = function (input: RequestInfo | URL, init?: RequestInit): Promise<Response> {
        const reqUrl =
          typeof input === "string" ? input : input instanceof URL ? input.href : input?.url || "";
        const promise = Reflect.apply(origFetch, this, [input, init]);
        if (!STORAGE_RESOLVE_AD_RE.test(reqUrl)) return promise;
        return promise.then(async (resp) => {
          try {
            if (!resp || !resp.ok) return resp;
            const ct = resp.headers.get("content-type") || "";
            if (ct && !/json|text/i.test(ct)) return resp;
            const text = await resp.clone().text();
            AD_AUDIO_URL_RE.lastIndex = 0;
            if (!AD_AUDIO_URL_RE.test(text)) return resp;
            AD_AUDIO_URL_RE.lastIndex = 0;
            const replaced = text.replace(AD_AUDIO_URL_RE, NOOP_MP3_DATA_URI);
            const headers = new Headers(resp.headers);
            headers.delete("content-length");
            return new Response(replaced, {
              status: resp.status,
              statusText: resp.statusText,
              headers,
            });
          } catch {
            return resp;
          }
        });
      };
    }

    // 3. Track HTML5 <audio>/<video> elements so any ad is muted, fast-forwarded to `ended`,
    //    and auto-recovered if paused or stalled at 0:00.
    const mediaElements = new Set<HTMLMediaElement>();
    const adModifiedElements = new WeakSet<HTMLMediaElement>();

    const isAdBreakActive = (): boolean => {
      if (
        document.querySelector(
          '[data-context-item-type="ad"], [data-testid="context-item-info-ad-title"], [data-testid="ad-break-indicator"]',
        )
      ) {
        return true;
      }
      if (/^(?:Spotify\s*[–—-]\s*)?Advertisement$/i.test((document.title || "").trim())) {
        return true;
      }
      const footer = document.querySelector('footer[data-testid="now-playing-bar"], footer');
      if (
        footer?.querySelector(
          '[aria-label="Advertisement"], [data-testid="now-playing-widget"][aria-label*="Advertisement"]',
        )
      ) {
        return true;
      }
      const aside = document.querySelector('aside[aria-label="Now playing view"], aside');
      if (aside) {
        const text = aside.textContent || "";
        if (
          text.includes("Your music will continue after the break") ||
          /Advertisement\s*[•·]\s*\d+\s+of\s+\d+/i.test(text)
        ) {
          return true;
        }
      }
      return false;
    };

    const isAdMedia = (el: HTMLMediaElement, adActive: boolean): boolean => {
      const src = el.currentSrc || el.getAttribute("src") || el.src || "";
      if (src.startsWith("data:audio/") || src.startsWith("data:video/")) return true;
      if (adActive) return true;
      return /\/mp3-ad\/|adstudio-assets\.scdn\.co|amillionads\.com|2mdn\.net|adxcel\.com|\/ad-logic\//i.test(
        src,
      );
    };

    const restoreIfMusic = (el: HTMLMediaElement): void => {
      if (!adModifiedElements.has(el)) return;
      adModifiedElements.delete(el);
      try {
        el.muted = false;
        if (el.playbackRate !== 1) el.playbackRate = 1;
      } catch {}
    };

    const skipAdElement = (el: HTMLMediaElement, evt: string, adActive: boolean): void => {
      if (!isAdMedia(el, adActive)) {
        restoreIfMusic(el);
        return;
      }
      try {
        if (!el.muted) {
          el.muted = true;
          adModifiedElements.add(el);
        }
        const src = el.currentSrc || el.getAttribute("src") || el.src || "";
        if ((evt === "error" || el.error) && !src.startsWith("blob:") && src !== NOOP_MP3_DATA_URI) {
          el.src = NOOP_MP3_DATA_URI;
          el.load();
          el.play().catch(() => {});
          return;
        }
        if (Number.isFinite(el.duration) && el.duration > 0) {
          if (el.playbackRate < 16) {
            el.playbackRate = 16;
            adModifiedElements.add(el);
          }
          if (el.currentTime < el.duration - 0.05) {
            el.currentTime = el.duration;
          }
        }
        if (el.paused && !el.ended) {
          el.play().catch(() => {});
        }
      } catch {}
    };

    const trackMedia = (el: unknown): void => {
      if (!(el instanceof HTMLMediaElement) || mediaElements.has(el)) return;
      if (mediaElements.size > 32) {
        for (const old of mediaElements) {
          if (!old.src && !old.currentSrc && old.paused) {
            mediaElements.delete(old);
            break;
          }
        }
      }
      mediaElements.add(el);
      for (const evt of [
        "loadedmetadata",
        "durationchange",
        "canplay",
        "play",
        "playing",
        "pause",
        "timeupdate",
        "error",
        "stalled",
      ] as const) {
        el.addEventListener(evt, () => skipAdElement(el, evt, isAdBreakActive()), true);
      }
    };

    const origCreateElement = Document.prototype.createElement;
    Document.prototype.createElement = function (
      this: Document,
      tagName: string,
      options?: ElementCreationOptions,
    ) {
      const el = Reflect.apply(origCreateElement, this, [tagName, options]);
      if (typeof tagName === "string") {
        const lower = tagName.toLowerCase();
        if (lower === "audio" || lower === "video") trackMedia(el);
      }
      return el;
    } as typeof Document.prototype.createElement;

    if (typeof window.Audio === "function") {
      window.Audio = new Proxy(window.Audio, {
        construct(target, args, newTarget) {
          const el = Reflect.construct(target, args, newTarget);
          trackMedia(el);
          return el;
        },
      });
    }

    const origMediaPlay = HTMLMediaElement.prototype.play;
    HTMLMediaElement.prototype.play = function () {
      trackMedia(this);
      return Reflect.apply(origMediaPlay, this, arguments);
    };

    const origMediaLoad = HTMLMediaElement.prototype.load;
    HTMLMediaElement.prototype.load = function () {
      trackMedia(this);
      return Reflect.apply(origMediaLoad, this, arguments);
    };

    // Watchdog: unstick paused or 0:00-frozen ads and restore reused audio elements after ads.
    let adStuckSince = 0;
    let lastRecoveryAt = 0;
    setInterval(() => {
      const adActive = isAdBreakActive();
      if (!adActive) {
        adStuckSince = 0;
        for (const el of mediaElements) {
          if (!isAdMedia(el, false)) restoreIfMusic(el);
        }
        return;
      }

      const now = Date.now();
      if (!adStuckSince) adStuckSince = now;

      for (const el of mediaElements) {
        const src = el.currentSrc || el.getAttribute("src") || el.src || "";
        if (!src) continue;
        skipAdElement(el, "tick", true);
        if (
          !src.startsWith("blob:") &&
          src !== NOOP_MP3_DATA_URI &&
          now - adStuckSince > 500 &&
          (!Number.isFinite(el.duration) || el.duration === 0 || el.error)
        ) {
          try {
            el.src = NOOP_MP3_DATA_URI;
            el.load();
            el.play().catch(() => {});
          } catch {}
        }
      }

      const playPauseBtn = document.querySelector<HTMLButtonElement>(
        'button[data-testid="control-button-playpause"]',
      );
      if (playPauseBtn && now - adStuckSince > 600 && now - lastRecoveryAt > 1200) {
        const label = (playPauseBtn.getAttribute("aria-label") || "").toLowerCase();
        if (label === "play") {
          lastRecoveryAt = now;
          playPauseBtn.click();
          return;
        }
      }

      if (now - adStuckSince > 2000 && now - lastRecoveryAt > 2500) {
        lastRecoveryAt = now;
        const nextBtn = document.querySelector<HTMLButtonElement>(
          'button[data-testid="control-button-skip-forward"]',
        );
        if (nextBtn && !nextBtn.disabled) {
          nextBtn.click();
          return;
        }
        for (const el of mediaElements) {
          const src = el.currentSrc || el.getAttribute("src") || el.src || "";
          if (!src) continue;
          if (
            el.ended ||
            !Number.isFinite(el.duration) ||
            el.duration === 0 ||
            el.currentTime >= el.duration - 0.05
          ) {
            el.dispatchEvent(new Event("ended"));
          }
        }
        if (playPauseBtn && now - adStuckSince > 4500) {
          playPauseBtn.click();
          setTimeout(() => {
            if (!isAdBreakActive()) return;
            const btn = document.querySelector<HTMLButtonElement>(
              'button[data-testid="control-button-playpause"]',
            );
            const lbl = (btn?.getAttribute("aria-label") || "").toLowerCase();
            if (btn && lbl === "play") btn.click();
          }, 250);
        }
      }
    }, 350);
  }

  window.__sputInjectCss = (css: string) => injectStyle("sput-cosmetic-css", css);

  if (document.documentElement) {
    injectStyle("sput-base-css", BASE_CSS);
  } else {
    document.addEventListener("DOMContentLoaded", () => injectStyle("sput-base-css", BASE_CSS), {
      once: true,
    });
  }

  // Also remove OneTrust / custom cookie consent banners if injected dynamically.
  const removeCookieBanners = () => {
    for (const el of document.querySelectorAll(
      '#onetrust-consent-sdk, #onetrust-banner-sdk, .onetrust-pc-dark-filter, [data-testid="cookie-banner"]',
    )) {
      el.remove();
    }
    for (const el of document.querySelectorAll('[role="region"], [role="dialog"], [role="alertdialog"]')) {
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
  cookieObserver.observe(document.documentElement, { childList: true, subtree: true });
  if (document.body) removeCookieBanners();
  else document.addEventListener("DOMContentLoaded", removeCookieBanners, { once: true });
}
