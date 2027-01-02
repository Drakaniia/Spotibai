export function findBar(): HTMLElement | null {
  return document.querySelector<HTMLElement>('[data-testid="now-playing-bar"]');
}

function isSpotibaiUi(el: Element | null): boolean {
  if (!el) return false;
  return Boolean(
    el.closest(
      "#spotibai-navigation, #spotibai-downloads-host, #spotibai-fullscreen-host, #spotibai-library-host, #spotibai-update-host",
    ),
  );
}

function isInFixedChrome(el: HTMLElement): boolean {
  let cur: HTMLElement | null = el;
  while (cur && cur !== document.body && cur !== document.documentElement) {
    const cs = getComputedStyle(cur);
    if (cs.position === "fixed" || cs.position === "sticky") return true;
    if (
      cur !== el &&
      (cs.overflowY === "auto" || cs.overflowY === "scroll")
    ) {
      return false;
    }
    cur = cur.parentElement;
  }
  return false;
}

/**
 * Locate Spotify's native Mobile Web Player mini-player bar (which does not use
 * `[data-testid="now-playing-bar"]`). Tags the detected container with
 * `data-spotibai-native-mini="true"` so mobile.css can hide it visually while
 * keeping its controls mounted for state and click forwarding.
 */
export function findMobileMiniBar(): HTMLElement | null {
  if (findBar()) return null;

  const existing = document.querySelector<HTMLElement>(
    '[data-spotibai-native-mini="true"]',
  );
  if (existing && existing.isConnected && !isSpotibaiUi(existing)) {
    if (
      !existing.hasAttribute("data-spotibai-native-nav") &&
      !existing.closest('[data-spotibai-native-nav="true"]') &&
      findPlayButtonInBar(existing)
    ) {
      return existing;
    }
    existing.removeAttribute("data-spotibai-native-mini");
  }

  const known = document.querySelector<HTMLElement>(
    '[data-testid="mobile-now-playing-bar"], [data-testid="mini-player"], [data-testid="footer-player"]',
  );
  if (known && !isSpotibaiUi(known)) {
    known.setAttribute("data-spotibai-native-mini", "true");
    return known;
  }

  // Heuristic for Spotify Mobile Web: a fixed/shell bottom bar containing play/pause + art or transport controls.
  const vh = window.innerHeight || 800;
  const playButtons = document.querySelectorAll<HTMLButtonElement>(
    'button[data-testid="control-button-playpause"], button[aria-label="Play" i], button[aria-label="Pause" i], button[aria-label^="Play " i], button[aria-label^="Pause " i]',
  );
  for (const btn of playButtons) {
    if (isSpotibaiUi(btn)) continue;
    if (
      btn.closest(
        '[role="menu"], [role="dialog"], [data-testid="tracklist-row"], [data-spotibai-native-nav="true"]',
      )
    ) {
      continue;
    }
    const label = (btn.getAttribute("aria-label") || "").toLowerCase();
    if (
      label.includes("open app") ||
      label.includes("play all") ||
      label.includes("playlist")
    ) {
      continue;
    }
    const btnRect = btn.getBoundingClientRect();
    if (btnRect.width === 0 || btnRect.height === 0) continue;
    if (btnRect.bottom < vh - 260) continue;

    let cur: HTMLElement | null = btn.parentElement;
    for (let depth = 0; depth < 6 && cur && cur !== document.body; depth++) {
      const r = cur.getBoundingClientRect();
      const hasMiniMediaOrControls = Boolean(
        cur.querySelector("img") ||
          cur.querySelector(
            'button[data-testid="control-button-playpause"], button[aria-label="Pause" i], button[aria-label^="Pause " i], button[aria-label="Next" i], button[aria-label="Previous" i]',
          ),
      );
      if (
        r.height >= 40 &&
        r.height <= 128 &&
        r.width >= Math.min(260, window.innerWidth * 0.7) &&
        r.bottom >= vh - 220 &&
        hasMiniMediaOrControls &&
        !cur.hasAttribute("data-spotibai-native-nav") &&
        !cur.querySelector('a[href="/search"], [data-spotibai-native-nav="true"]') &&
        !cur.matches("main, #main, nav") &&
        // Avoid tagging scrolled tracklist rows inside <main>.
        (isInFixedChrome(cur) || !cur.closest('main, [role="main"]'))
      ) {
        cur.setAttribute("data-spotibai-native-mini", "true");
        return cur;
      }
      cur = cur.parentElement;
    }
  }
  return null;
}

export function findAnyPlayerBar(): HTMLElement | null {
  return findBar() ?? findMobileMiniBar();
}

export function findLikeButton(bar: HTMLElement): HTMLButtonElement | null {
  const widget = bar.querySelector<HTMLElement>(
    '[data-testid="now-playing-widget"]',
  );
  if (widget) {
    const candidates = widget.querySelectorAll<HTMLButtonElement>(
      'button[data-testid="add-button"], button[data-testid="control-button-heart"], button[aria-checked], button[aria-label*="Liked Songs" i], button[aria-label*="Library" i], button[aria-label*="playlist" i]',
    );
    for (const btn of candidates) {
      if (btn.querySelector("img")) continue;
      const tid = btn.getAttribute("data-testid") ?? "";
      if (tid.startsWith("control-button-") && tid !== "control-button-heart") {
        continue;
      }
      return btn;
    }
  }
  return bar.querySelector<HTMLButtonElement>(
    'button[data-testid="add-button"], button[data-testid="control-button-heart"], button[aria-label*="Save to" i], button[aria-label*="Remove from" i], button[aria-label*="Liked Songs" i], button[aria-label*="Like" i]',
  );
}

export function findPlayButtonInBar(
  bar: HTMLElement | null,
): HTMLButtonElement | null {
  if (!bar) return null;
  return (
    bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-playpause"]',
    ) ??
    bar.querySelector<HTMLButtonElement>(
      'button[aria-label="Pause" i], button[aria-label="Play" i], button[aria-label^="Pause " i], button[aria-label^="Play " i]',
    )
  );
}

function setRangeValue(input: HTMLInputElement, value: number): boolean {
  const min = Number.parseFloat(input.min || "0");
  const max = Number.parseFloat(input.max || "1");
  const clamped = Math.min(max, Math.max(min, value));
  const setter = Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )?.set;
  if (!setter) return false;
  setter.call(input, String(clamped));
  input.dispatchEvent(new Event("input", { bubbles: true }));
  input.dispatchEvent(new Event("change", { bubbles: true }));
  return true;
}

function clickBarAtFraction(container: Element, fraction: number): void {
  const clamped = Math.min(1, Math.max(0, fraction));
  const rect = container.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return;
  const x = rect.left + rect.width * clamped;
  const y = rect.top + rect.height / 2;
  const init: PointerEventInit = {
    bubbles: true,
    cancelable: true,
    clientX: x,
    clientY: y,
    button: 0,
    pointerId: 1,
    pointerType: "mouse",
  };
  container.dispatchEvent(new PointerEvent("pointerdown", init));
  container.dispatchEvent(new MouseEvent("mousedown", init));
  container.dispatchEvent(new PointerEvent("pointerup", init));
  container.dispatchEvent(new MouseEvent("mouseup", init));
  container.dispatchEvent(new MouseEvent("click", init));
}

function invokeMediaSessionAction(
  action: MediaSessionAction,
  details?: MediaSessionActionDetails,
): boolean {
  const handler = window.__spotibaiMediaSession?.handlers?.[action];
  if (typeof handler !== "function") return false;
  try {
    handler(details ?? { action });
    return true;
  } catch {
    return false;
  }
}

export const spotifyControls = {
  togglePlay(): void {
    const btn = findPlayButtonInBar(findAnyPlayerBar());
    if (btn) {
      btn.click();
      return;
    }
    const isPlaying = navigator.mediaSession?.playbackState === "playing";
    invokeMediaSessionAction(isPlaying ? "pause" : "play");
  },
  skip(dir: 1 | -1): void {
    const sel =
      dir > 0
        ? 'button[data-testid="control-button-skip-forward"], button[aria-label="Next" i]'
        : 'button[data-testid="control-button-skip-back"], button[aria-label="Previous" i]';
    const btn = findAnyPlayerBar()?.querySelector<HTMLButtonElement>(sel);
    if (btn) {
      btn.click();
      return;
    }
    invokeMediaSessionAction(dir > 0 ? "nexttrack" : "previoustrack");
  },
  toggleShuffle(): void {
    findAnyPlayerBar()
      ?.querySelector<HTMLButtonElement>(
        'button[data-testid="control-button-shuffle"]',
      )
      ?.click();
  },
  cycleRepeat(): void {
    findAnyPlayerBar()
      ?.querySelector<HTMLButtonElement>(
        'button[data-testid="control-button-repeat"]',
      )
      ?.click();
  },
  toggleLike(): void {
    const bar = findAnyPlayerBar();
    if (bar) findLikeButton(bar)?.click();
  },
  seekTo(seconds: number, durationSec: number): void {
    if (durationSec <= 0) return;
    const bar = findAnyPlayerBar();
    const progressRoot = bar?.querySelector(
      '[data-testid="playback-progressbar"]',
    );
    if (progressRoot) {
      const input = progressRoot.querySelector<HTMLInputElement>(
        'input[type="range"]',
      );
      if (input) {
        const max = Number.parseFloat(input.max || "0");
        if (Number.isFinite(max) && max > 0) {
          const fraction = Math.min(1, Math.max(0, seconds / durationSec));
          const normalized =
            max <= 1.5
              ? fraction
              : max <= durationSec + 5
                ? seconds
                : fraction * max;
          if (setRangeValue(input, normalized)) return;
        }
      }
      const track =
        progressRoot.querySelector('[data-testid="progress-bar-background"]') ??
        progressRoot.querySelector('[data-testid="progress-bar"]') ??
        progressRoot;
      clickBarAtFraction(track, seconds / durationSec);
      return;
    }
    if (
      invokeMediaSessionAction("seekto", {
        action: "seekto",
        seekTime: seconds,
      })
    ) {
      const ms = window.__spotibaiMediaSession;
      if (ms) {
        ms.positionSec = seconds;
        ms.updatedAtMs = performance.now();
      }
    }
  },
  setVolume(volume: number): void {
    const bar = findBar();
    if (!bar) return;
    const volRoot = bar.querySelector('[data-testid="volume-bar"]');
    if (!volRoot) return;
    const clamped = Math.min(1, Math.max(0, volume));
    const input = volRoot.querySelector<HTMLInputElement>(
      'input[type="range"]',
    );
    if (input && setRangeValue(input, clamped)) return;
    const track =
      volRoot.querySelector('[data-testid="progress-bar-background"]') ??
      volRoot.querySelector('[data-testid="progress-bar"]') ??
      volRoot;
    clickBarAtFraction(track, clamped);
  },
  toggleMute(): void {
    findBar()
      ?.querySelector<HTMLButtonElement>(
        '[data-testid="volume-bar-toggle-mute-button"]',
      )
      ?.click();
  },
  openConnect(): void {
    findAnyPlayerBar()
      ?.querySelector<HTMLButtonElement>(
        'button[aria-label="Connect to a device"], button[aria-label*="Connect to a device" i], button[data-testid="control-button-connect"]',
      )
      ?.click();
  },
};
