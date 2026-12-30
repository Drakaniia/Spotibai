// Neutralize and auto-skip Spotify audio/video ads immediately without stalling at 0:00.
const NOOP_MP3_DATA_URI =
  "data:audio/mp3;base64,SUQzBAAAAAAAI1RTU0UAAAAPAAADTGF2ZjU2LjQwLjEwMQAAAAAAAAAAAAAA//tUAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAASW5mbwAAAA8AAAAGAAADAABgYGBgYGBgYGBgYGBgYGBggICAgICAgICAgICAgICAgICgoKCgoKCgoKCgoKCgoKCgwMDAwMDAwMDAwMDAwMDAwMDg4ODg4ODg4ODg4ODg4ODg4P////////////////////8AAAAATGF2YzU2LjYwAAAAAAAAAAAAAAAAJAAAAAAAAAAAAwDNZKlY//sUZAAP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAETEFNRTMuOTkuNVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZB4P8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZDwP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZFoP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZHgP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZJYP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV";

const STORAGE_RESOLVE_AD_RE =
  /spclient(?:\.wg)?\.spotify\.com\/storage-resolve\/files\/audio\/interactive\b/i;
const AD_AUDIO_URL_RE =
  /https:\/\/[a-zA-Z0-9-]+\.?(?:spotifycdn\.com|scdn\.co)\/audio\/[0-9a-f]{40}(?:\?[^\s"\\]*)?/g;

export function installAdSkipper(): void {
  // 1. Replace Spotify's internal spotify:ad:* audio/video URLs with a 0.15s silent MP3.
  const onResolved: ProxyHandler<(...args: unknown[]) => unknown> = {
    apply(target, thisArg, args) {
      try {
        const item = args[0] as
          | { _uri?: unknown; _url?: unknown }
          | undefined;
        if (
          item &&
          typeof item._uri === "string" &&
          item._uri.startsWith("spotify:ad:") &&
          item._url
        ) {
          item._url = NOOP_MP3_DATA_URI;
        }
      } catch {}
      return Reflect.apply(target, thisArg, args);
    },
  };
  const onThen: ProxyHandler<Promise<unknown>["then"]> = {
    apply(target, thisArg, args) {
      try {
        const fn =
          typeof args[0] === "function" ? args[0].toString() : undefined;
        if (fn && fn.includes("this._getCacheKey")) {
          args[0] = new Proxy(
            args[0] as (...a: unknown[]) => unknown,
            onResolved,
          );
        }
      } catch {}
      return Reflect.apply(target, thisArg, args);
    },
  };
  window.Promise.prototype.then = new Proxy(
    window.Promise.prototype.then,
    onThen,
  );

  // 2. Replace unencrypted v1 storage-resolve audio ad CDN URLs (real Widevine songs use /v2/).
  const origFetch = window.fetch;
  if (typeof origFetch === "function") {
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
    if (
      /^(?:Spotify\s*[–—-]\s*)?Advertisement$/i.test(
        (document.title || "").trim(),
      )
    ) {
      return true;
    }
    const footer = document.querySelector(
      'footer[data-testid="now-playing-bar"], footer',
    );
    if (
      footer?.querySelector(
        '[aria-label="Advertisement"], [data-testid="now-playing-widget"][aria-label*="Advertisement"]',
      )
    ) {
      return true;
    }
    const aside = document.querySelector(
      'aside[aria-label="Now playing view"], aside',
    );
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
    if (src.startsWith("data:audio/") || src.startsWith("data:video/"))
      return true;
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

  const skipAdElement = (
    el: HTMLMediaElement,
    evt: string,
    adActive: boolean,
  ): void => {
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
      if (
        (evt === "error" || el.error) &&
        !src.startsWith("blob:") &&
        src !== NOOP_MP3_DATA_URI
      ) {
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
      el.addEventListener(
        evt,
        () => skipAdElement(el, evt, isAdBreakActive()),
        true,
      );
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
    if (
      playPauseBtn &&
      now - adStuckSince > 600 &&
      now - lastRecoveryAt > 1200
    ) {
      const label = (
        playPauseBtn.getAttribute("aria-label") || ""
      ).toLowerCase();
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
