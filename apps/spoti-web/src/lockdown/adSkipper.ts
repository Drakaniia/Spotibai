// Neutralize and auto-skip Spotify audio/video ads immediately without stalling at 0:00.
const NOOP_MP3_DATA_URI =
  "data:audio/mp3;base64,SUQzBAAAAAAAI1RTU0UAAAAPAAADTGF2ZjU2LjQwLjEwMQAAAAAAAAAAAAAA//tUAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAASW5mbwAAAA8AAAAGAAADAABgYGBgYGBgYGBgYGBgYGBggICAgICAgICAgICAgICAgICgoKCgoKCgoKCgoKCgoKCgwMDAwMDAwMDAwMDAwMDAwMDg4ODg4ODg4ODg4ODg4ODg4P////////////////////8AAAAATGF2YzU2LjYwAAAAAAAAAAAAAAAAJAAAAAAAAAAAAwDNZKlY//sUZAAP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAETEFNRTMuOTkuNVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZB4P8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZDwP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZFoP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZHgP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV//sUZJYP8AAAaQAAAAgAAA0gAAABAAABpAAAACAAADSAAAAEVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVVV";

const STORAGE_RESOLVE_AD_RE =
  /spclient(?:\.wg)?\.spotify\.com\/storage-resolve\/files\/audio\/interactive\b/i;
const AD_AUDIO_URL_RE =
  /https:\/\/[a-zA-Z0-9-]+\.?(?:spotifycdn\.com|scdn\.co)\/audio\/[0-9a-f]{40}(?:\?[^\s"\\]*)?/g;

const RECOVERY_STORAGE_KEY = "__spotibai_ad_recover";
const RELOAD_WINDOW_MS = 60_000;
const MAX_RELOADS_PER_WINDOW = 2;
const RESUME_MAX_AGE_MS = 30_000;
const RESUME_POLL_MS = 250;
const RESUME_TIMEOUT_MS = 12_000;

export const LAST_AD_RELOAD_MS = 2_500;
export const DEFAULT_AD_RELOAD_MS = 6_000;

export interface AdBreakMeta {
  index: number;
  total: number;
  isLastAd: boolean;
  remainingSec: number | null;
}

export interface RecoveryStorageState {
  pendingResume: boolean;
  reloadTimestamps: number[];
}

export function parseAdBreakMeta(text: string): AdBreakMeta | null {
  if (!text) return null;
  const ofMatch = text.match(/Advertisement\s*[•·|-]\s*(\d+)\s+of\s+(\d+)/i);
  const remMatch = text.match(/\b(\d+)\s*s\s+left\b/i);
  const remainingSec = remMatch ? Number.parseInt(remMatch[1]!, 10) : null;
  if (!ofMatch) {
    return remainingSec !== null
      ? { index: 0, total: 0, isLastAd: false, remainingSec }
      : null;
  }
  const index = Number.parseInt(ofMatch[1]!, 10);
  const total = Number.parseInt(ofMatch[2]!, 10);
  return {
    index,
    total,
    isLastAd: total > 0 && index >= total,
    remainingSec,
  };
}

export function pruneReloadTimestamps(
  timestamps: number[],
  now: number,
  windowMs = RELOAD_WINDOW_MS,
): number[] {
  return timestamps.filter(
    (ts) => Number.isFinite(ts) && ts <= now && now - ts < windowMs,
  );
}

export function canTriggerReload(
  timestamps: number[],
  now: number,
  online = true,
): boolean {
  if (!online) return false;
  return pruneReloadTimestamps(timestamps, now).length < MAX_RELOADS_PER_WINDOW;
}

export function reloadThresholdFor(meta: AdBreakMeta | null): number {
  return meta?.isLastAd ? LAST_AD_RELOAD_MS : DEFAULT_AD_RELOAD_MS;
}

export interface WatchdogDecisionInput {
  stuckMs: number;
  meta: AdBreakMeta | null;
  playButtonPaused: boolean;
  playAttempts: number;
  msSinceLastPlay: number;
  endedAttempts: number;
  msSinceLastEnded: number;
  swappedForCurrentAd: boolean;
  hasStalledNonNoopMedia: boolean;
  canReload: boolean;
}

export type WatchdogAction =
  | "none"
  | "swap-noop"
  | "click-play"
  | "dispatch-ended"
  | "reload";

export function decideWatchdogAction(
  input: WatchdogDecisionInput,
): WatchdogAction {
  const threshold = reloadThresholdFor(input.meta);
  if (
    input.stuckMs >= threshold &&
    input.canReload &&
    (input.playAttempts > 0 ||
      input.endedAttempts > 0 ||
      input.playButtonPaused ||
      input.stuckMs >= threshold + 500)
  ) {
    return "reload";
  }
  if (
    input.stuckMs >= 700 &&
    !input.swappedForCurrentAd &&
    input.hasStalledNonNoopMedia
  ) {
    return "swap-noop";
  }
  if (
    input.stuckMs >= 800 &&
    input.playButtonPaused &&
    input.playAttempts < 2 &&
    input.msSinceLastPlay >= 900
  ) {
    return "click-play";
  }
  if (
    input.stuckMs >= 1_400 &&
    input.endedAttempts < 2 &&
    input.msSinceLastEnded >= 800
  ) {
    return "dispatch-ended";
  }
  return "none";
}

function readRecoveryStorage(): RecoveryStorageState {
  try {
    const raw = window.sessionStorage.getItem(RECOVERY_STORAGE_KEY);
    if (!raw) return { pendingResume: false, reloadTimestamps: [] };
    const parsed = JSON.parse(raw) as Partial<RecoveryStorageState>;
    const reloadTimestamps = Array.isArray(parsed.reloadTimestamps)
      ? parsed.reloadTimestamps.filter((n): n is number => typeof n === "number")
      : [];
    return {
      pendingResume: Boolean(parsed.pendingResume),
      reloadTimestamps,
    };
  } catch {
    return { pendingResume: false, reloadTimestamps: [] };
  }
}

function writeRecoveryStorage(state: RecoveryStorageState): void {
  try {
    window.sessionStorage.setItem(RECOVERY_STORAGE_KEY, JSON.stringify(state));
  } catch {}
}

function isPlayButtonPaused(btn: HTMLButtonElement | null): boolean {
  if (!btn || btn.disabled) return false;
  const label = (btn.getAttribute("aria-label") || "").trim().toLowerCase();
  if (!label) return false;
  return label === "play" || (label.includes("play") && !label.includes("pause"));
}

function isPlayButtonPlaying(btn: HTMLButtonElement | null): boolean {
  if (!btn) return false;
  const label = (btn.getAttribute("aria-label") || "").trim().toLowerCase();
  return label.includes("pause");
}

function isNoopUri(src: string): boolean {
  return src.startsWith(NOOP_MP3_DATA_URI);
}

function isDrmElement(el: HTMLMediaElement): boolean {
  try {
    return Boolean((el as HTMLMediaElement & { mediaKeys?: unknown }).mediaKeys);
  } catch {
    return false;
  }
}

export function installAdSkipper(): void {
  let noopSeq = 0;
  // Distinct fragment per ad prevents Spotify's _getCacheKey from reusing an ended entry across consecutive ads.
  const nextNoopAudioUri = (): string => `${NOOP_MP3_DATA_URI}#ad=${++noopSeq}`;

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
          item._url = nextNoopAudioUri();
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
          const replaced = text.replace(AD_AUDIO_URL_RE, () =>
            nextNoopAudioUri(),
          );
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
  //    and auto-recovered if paused or deadlocked.
  const mediaElements = new Set<HTMLMediaElement>();
  const adModifiedElements = new WeakSet<HTMLMediaElement>();
  let hasModifiedMedia = false;

  const readAdAsideText = (): string => {
    const aside = document.querySelector(
      'aside[aria-label="Now playing view"], aside, #Desktop_PanelContainer_Id',
    );
    return aside?.textContent || "";
  };

  const isAdBreakActive = (): boolean => {
    if (
      /^(?:Spotify\s*[–—-]\s*)?Advertisement$/i.test(
        (document.title || "").trim(),
      )
    ) {
      return true;
    }
    if (
      document.querySelector(
        '[data-context-item-type="ad"], [data-testid="context-item-info-ad-title"], [data-testid="ad-break-indicator"]',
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
    const text = readAdAsideText();
    if (
      text &&
      (text.includes("Your music will continue after the break") ||
        /Advertisement\s*[•·|-]\s*\d+\s+of\s+\d+/i.test(text))
    ) {
      return true;
    }
    return false;
  };

  const isAdMedia = (el: HTMLMediaElement, adActive: boolean): boolean => {
    if (isDrmElement(el)) return false;
    const src = el.currentSrc || el.getAttribute("src") || el.src || "";
    if (src.startsWith("blob:")) return false;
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
        hasModifiedMedia = true;
      }
      const src = el.currentSrc || el.getAttribute("src") || el.src || "";
      if ((evt === "error" || el.error) && !isNoopUri(src)) {
        el.src = nextNoopAudioUri();
        el.load();
        el.play().catch(() => {});
        return;
      }
      if (Number.isFinite(el.duration) && el.duration > 0) {
        if (el.playbackRate < 16) {
          el.playbackRate = 16;
          adModifiedElements.add(el);
          hasModifiedMedia = true;
        }
        // Only jump currentTime on real long ads once playable; let 0.15s noop MP3 finish naturally (~9ms at 16x).
        const canSeek =
          el.duration > 0.5 &&
          el.readyState >= 2 &&
          (evt === "canplay" ||
            evt === "playing" ||
            evt === "timeupdate" ||
            evt === "tick");
        if (canSeek && el.currentTime < el.duration - 0.05) {
          el.currentTime = el.duration;
        }
      }
      // Never call play() inside loadedmetadata/durationchange/pause-at-end, which can abort Spotify's own transition.
      const nearEnd =
        Number.isFinite(el.duration) &&
        el.duration > 0 &&
        el.currentTime >= el.duration - 0.05;
      if (
        el.paused &&
        !el.ended &&
        !nearEnd &&
        evt !== "loadedmetadata" &&
        evt !== "durationchange" &&
        evt !== "pause"
      ) {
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

  // 4. Resume queued music automatically after a last-resort deadlock reload.
  const resumeAfterAdRecovery = (): void => {
    const saved = readRecoveryStorage();
    const now = Date.now();
    const recent = pruneReloadTimestamps(saved.reloadTimestamps, now);
    if (!saved.pendingResume) return;

    writeRecoveryStorage({ pendingResume: false, reloadTimestamps: recent });
    const lastReload = recent[recent.length - 1] ?? 0;
    if (!lastReload || now - lastReload > RESUME_MAX_AGE_MS) return;

    const startedAt = now;
    let clicks = 0;
    let lastClickAt = 0;
    let done = false;

    const cleanup = () => {
      if (done) return;
      done = true;
      window.clearInterval(timer);
      window.removeEventListener("pointerdown", cleanup, true);
      window.removeEventListener("keydown", cleanup, true);
    };

    window.addEventListener("pointerdown", cleanup, true);
    window.addEventListener("keydown", cleanup, true);

    const timer = window.setInterval(() => {
      const tickNow = Date.now();
      if (tickNow - startedAt > RESUME_TIMEOUT_MS || clicks >= 4) {
        cleanup();
        return;
      }
      if (isAdBreakActive()) {
        cleanup();
        return;
      }
      const btn = document.querySelector<HTMLButtonElement>(
        'button[data-testid="control-button-playpause"]',
      );
      if (!btn || btn.disabled) return;
      if (isPlayButtonPlaying(btn)) {
        console.debug("[spotibai:adSkipper] resumed playback after reload");
        cleanup();
        return;
      }
      if (!isPlayButtonPaused(btn)) return;
      const hasTrackTitle = Boolean(
        document
          .querySelector('[data-testid="context-item-info-title"]')
          ?.textContent?.trim(),
      );
      if (!hasTrackTitle && tickNow - startedAt < 2_500) return;
      if (tickNow - lastClickAt < 1_000) return;
      lastClickAt = tickNow;
      clicks += 1;
      btn.click();
    }, RESUME_POLL_MS);
  };

  resumeAfterAdRecovery();

  // 5. Watchdog: track per-ad progress so multi-ad transitions reset timers cleanly,
  //    run bounded soft recovery, and trigger silent reload+resume if Spotify deadlocks.
  let lastFingerprint = "";
  let adStuckSince = 0;
  let playAttempts = 0;
  let lastPlayClickAt = 0;
  let endedAttempts = 0;
  let lastEndedAt = 0;
  let swappedForCurrentAd = false;
  let loopGuardLogged = false;
  let reloadingNow = false;

  const resetAdWatchdog = () => {
    lastFingerprint = "";
    adStuckSince = 0;
    playAttempts = 0;
    lastPlayClickAt = 0;
    endedAttempts = 0;
    lastEndedAt = 0;
    swappedForCurrentAd = false;
    loopGuardLogged = false;
  };

  const buildAdFingerprint = (meta: AdBreakMeta | null): string => {
    const pos =
      document
        .querySelector('[data-testid="playback-position"]')
        ?.textContent?.trim() || "";
    let mediaSig = "";
    for (const el of mediaElements) {
      if (!isAdMedia(el, true)) continue;
      const src = el.currentSrc || el.getAttribute("src") || el.src || "";
      if (!src) continue;
      const tBucket = Number.isFinite(el.currentTime)
        ? Math.floor(el.currentTime * 2)
        : -1;
      const srcTag =
        src.length <= 48 ? src : `${src.slice(0, 24)}..${src.slice(-24)}`;
      mediaSig += `${srcTag}:${tBucket}:${el.ended ? 1 : 0}|`;
    }
    return `${meta?.index ?? 0}/${meta?.total ?? 0}:${meta?.remainingSec ?? ""}:${pos}:${mediaSig}`;
  };

  window.setInterval(() => {
    if (reloadingNow) return;

    const adActive = isAdBreakActive();
    if (!adActive) {
      if (adStuckSince !== 0) resetAdWatchdog();
      if (hasModifiedMedia) {
        let stillModified = false;
        for (const el of mediaElements) {
          if (!isAdMedia(el, false)) {
            restoreIfMusic(el);
          } else if (adModifiedElements.has(el)) {
            stillModified = true;
          }
        }
        hasModifiedMedia = stillModified;
      }
      return;
    }

    const now = Date.now();
    const meta = parseAdBreakMeta(readAdAsideText());

    let hasStalledNonNoopMedia = false;
    for (const el of mediaElements) {
      if (!isAdMedia(el, true)) continue;
      const src = el.currentSrc || el.getAttribute("src") || el.src || "";
      if (!src) continue;
      skipAdElement(el, "tick", true);
      if (
        !isNoopUri(src) &&
        (!Number.isFinite(el.duration) ||
          el.duration === 0 ||
          el.readyState === 0 ||
          Boolean(el.error))
      ) {
        hasStalledNonNoopMedia = true;
      }
    }

    const fingerprint = buildAdFingerprint(meta);
    if (fingerprint !== lastFingerprint) {
      lastFingerprint = fingerprint;
      adStuckSince = now;
      playAttempts = 0;
      lastPlayClickAt = 0;
      endedAttempts = 0;
      lastEndedAt = 0;
      swappedForCurrentAd = false;
      loopGuardLogged = false;
      return;
    }

    if (!adStuckSince) adStuckSince = now;
    const stuckMs = now - adStuckSince;

    const playPauseBtn = document.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-playpause"]',
    );
    const playButtonPaused = isPlayButtonPaused(playPauseBtn);
    const saved = readRecoveryStorage();
    const canReload = canTriggerReload(
      saved.reloadTimestamps,
      now,
      navigator.onLine !== false,
    );

    const action = decideWatchdogAction({
      stuckMs,
      meta,
      playButtonPaused,
      playAttempts,
      msSinceLastPlay: lastPlayClickAt ? now - lastPlayClickAt : Infinity,
      endedAttempts,
      msSinceLastEnded: lastEndedAt ? now - lastEndedAt : Infinity,
      swappedForCurrentAd,
      hasStalledNonNoopMedia,
      canReload,
    });

    if (action === "swap-noop") {
      swappedForCurrentAd = true;
      for (const el of mediaElements) {
        if (!isAdMedia(el, true)) continue;
        const src = el.currentSrc || el.getAttribute("src") || el.src || "";
        if (
          src &&
          !isNoopUri(src) &&
          (!Number.isFinite(el.duration) ||
            el.duration === 0 ||
            el.readyState === 0 ||
            Boolean(el.error))
        ) {
          try {
            el.src = nextNoopAudioUri();
            el.load();
            el.play().catch(() => {});
          } catch {}
        }
      }
    } else if (action === "click-play" && playPauseBtn) {
      playAttempts += 1;
      lastPlayClickAt = now;
      playPauseBtn.click();
    } else if (action === "dispatch-ended") {
      endedAttempts += 1;
      lastEndedAt = now;
      const nextBtn = document.querySelector<HTMLButtonElement>(
        'button[data-testid="control-button-skip-forward"]',
      );
      if (nextBtn && !nextBtn.disabled) {
        nextBtn.click();
        return;
      }
      for (const el of mediaElements) {
        if (!isAdMedia(el, true)) continue;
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
    } else if (action === "reload") {
      reloadingNow = true;
      const recent = pruneReloadTimestamps(saved.reloadTimestamps, now);
      writeRecoveryStorage({
        pendingResume: true,
        reloadTimestamps: [...recent, now],
      });
      console.debug(
        "[spotibai:adSkipper] ad break deadlocked; reloading to resume queue",
        { meta, stuckMs },
      );
      window.location.reload();
    } else if (
      stuckMs >= reloadThresholdFor(meta) &&
      !canReload &&
      !loopGuardLogged
    ) {
      loopGuardLogged = true;
      console.debug(
        "[spotibai:adSkipper] ad deadlock reload skipped by loop guard",
        { meta, stuckMs },
      );
    }
  }, 350);
}
