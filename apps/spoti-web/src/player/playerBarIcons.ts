import {
  findLikeButton,
  isLikeButtonLiked,
  isPlayButtonPlaying,
  readRepeatMode,
  readShuffleMode,
} from "./spotifyState";

const WAVES = 9;
const WAVE_DEPTH = 0.075;

function buildWavyCircle(depth: number): string {
  const steps = 120;
  let d = "";
  for (let i = 0; i <= steps; i++) {
    const a = (2 * Math.PI * i) / steps;
    const r = 50 * (1 - depth + depth * Math.cos(WAVES * a));
    d += `${i ? "L" : "M"}${(50 + r * Math.cos(a)).toFixed(2)} ${(50 + r * Math.sin(a)).toFixed(2)}`;
  }
  return `${d}Z`;
}

// Shared rotating scalloped disc path used by both FullscreenPlayer and the bottom player bars.
export const WAVY_DISC_PATH = buildWavyCircle(WAVE_DEPTH);

const OVERLAY_ATTR = "data-spotibai-bar-icon";

// Exact @lucide/svelte v1.88.0 icon geometry so the bottom bar matches FullscreenPlayer.
const ICON_MARKUP = {
  like: `
    <span class="spotibai-heart-ring"></span>
    <svg class="spotibai-heart-sparks" data-spotibai-svg viewBox="0 0 36 36" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
      <line x1="18" y1="3" x2="18" y2="6.5"/>
      <line x1="30.9" y1="10.5" x2="27.9" y2="12.2"/>
      <line x1="30.9" y1="25.5" x2="27.9" y2="23.8"/>
      <line x1="18" y1="33" x2="18" y2="29.5"/>
      <line x1="5.1" y1="25.5" x2="8.1" y2="23.8"/>
      <line x1="5.1" y1="10.5" x2="8.1" y2="12.2"/>
    </svg>
    <svg class="spotibai-heart-svg" data-spotibai-svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 9.5a5.5 5.5 0 0 1 9.591-3.676.56.56 0 0 0 .818 0A5.49 5.49 0 0 1 22 9.5c0 2.29-1.5 4-3 5.5l-5.492 5.313a2 2 0 0 1-3 .019L5 15c-1.5-1.5-3-3.2-3-5.5"/>
    </svg>`,
  shuffle: `
    <svg class="spotibai-ctrl-svg" data-spotibai-svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="m18 14 4 4-4 4"/>
      <path d="m18 2 4 4-4 4"/>
      <path d="M2 18h1.973a4 4 0 0 0 3.3-1.7l5.454-8.6a4 4 0 0 1 3.3-1.7H22"/>
      <path d="M2 6h1.972a4 4 0 0 1 3.6 2.2"/>
      <path d="M22 18h-6.041a4 4 0 0 1-3.3-1.8l-.359-.45"/>
    </svg>
    <svg class="spotibai-smart-spark" data-spotibai-svg viewBox="0 0 12 12" fill="currentColor">
      <path d="M6 0.8 7.3 4.7 11.2 6 7.3 7.3 6 11.2 4.7 7.3 0.8 6 4.7 4.7Z"/>
    </svg>`,
  "skip-back": `
    <svg class="spotibai-skip-svg" data-spotibai-svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M17.971 4.285A2 2 0 0 1 21 6v12a2 2 0 0 1-3.029 1.715l-9.997-5.998a2 2 0 0 1-.003-3.432z"/>
      <path d="M3 20V4" fill="none"/>
    </svg>`,
  "skip-forward": `
    <svg class="spotibai-skip-svg" data-spotibai-svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M21 4v16" fill="none"/>
      <path d="M6.029 4.285A2 2 0 0 0 3 6v12a2 2 0 0 0 3.029 1.715l9.997-5.998a2 2 0 0 0 .003-3.432z"/>
    </svg>`,
  repeat: `
    <svg class="spotibai-ctrl-svg spotibai-rep-all" data-spotibai-svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="m17 2 4 4-4 4"/>
      <path d="M3 11v-1a4 4 0 0 1 4-4h14"/>
      <path d="m7 22-4-4 4-4"/>
      <path d="M21 13v1a4 4 0 0 1-4 4H3"/>
    </svg>
    <svg class="spotibai-ctrl-svg spotibai-rep-one" data-spotibai-svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
      <path d="m17 2 4 4-4 4"/>
      <path d="M3 11v-1a4 4 0 0 1 4-4h14"/>
      <path d="m7 22-4-4 4-4"/>
      <path d="M21 13v1a4 4 0 0 1-4 4H3"/>
      <path d="M11 10h1v4"/>
    </svg>`,
  playpause: `
    <svg class="spotibai-bar-disc spotibai-bar-disc-round" data-spotibai-svg viewBox="0 0 100 100">
      <circle cx="50" cy="50" r="46" fill="currentColor"/>
    </svg>
    <svg class="spotibai-bar-disc spotibai-bar-disc-wavy" data-spotibai-svg viewBox="0 0 100 100">
      <path d="${WAVY_DISC_PATH}" fill="currentColor"/>
    </svg>
    <span class="spotibai-bar-play-glyph spotibai-bar-glyph-play">
      <svg data-spotibai-svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
        <path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>
      </svg>
    </span>
    <span class="spotibai-bar-play-glyph spotibai-bar-glyph-pause">
      <svg data-spotibai-svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round">
        <rect x="14" y="3" width="5" height="18" rx="1"/>
        <rect x="5" y="3" width="5" height="18" rx="1"/>
      </svg>
    </span>`,
} as const;

type IconKind = keyof typeof ICON_MARKUP;

function ensureOverlay(
  btn: HTMLButtonElement,
  kind: IconKind,
): HTMLSpanElement {
  if (btn.dataset.spotibaiIcon !== kind) {
    btn.dataset.spotibaiIcon = kind;
  }
  let overlay = btn.querySelector<HTMLSpanElement>(
    `:scope > span[${OVERLAY_ATTR}="${kind}"]`,
  );
  if (!overlay) {
    btn
      .querySelectorAll(`:scope > span[${OVERLAY_ATTR}]`)
      .forEach((el) => el.remove());
    overlay = document.createElement("span");
    overlay.setAttribute(OVERLAY_ATTR, kind);
    overlay.setAttribute("aria-hidden", "true");
    overlay.innerHTML = ICON_MARKUP[kind];
    btn.appendChild(overlay);
  }
  return overlay;
}

function readBarTrackKey(bar: HTMLElement): string {
  const title =
    bar
      .querySelector('[data-testid="context-item-info-title"]')
      ?.textContent?.trim() ?? "";
  const sub =
    bar
      .querySelector('[data-testid="context-item-info-subtitles"]')
      ?.textContent?.trim() ?? "";
  return `${title}|${sub}`;
}

export function createPlayerBarIconSync(): () => void {
  let observedBar: HTMLElement | null = null;
  let rafId = 0;
  let lastTrackKey = "";
  let prevLiked: boolean | null = null;
  let lastLikeClickAt = 0;
  let burstTimer = 0;
  let wiredLikeBtn: WeakSet<HTMLButtonElement> = new WeakSet();

  const barObserver = new MutationObserver(() => {
    if (rafId) return;
    rafId = requestAnimationFrame(() => {
      rafId = 0;
      sync();
    });
  });

  function triggerHeartBurst(
    btn: HTMLButtonElement,
    kind: "like" | "unlike",
  ): void {
    delete btn.dataset.spotibaiBurst;
    // Force reflow so rapid consecutive clicks cleanly replay the keyframe animation.
    void btn.offsetWidth;
    btn.dataset.spotibaiBurst = kind;
    window.clearTimeout(burstTimer);
    burstTimer = window.setTimeout(
      () => {
        if (btn.isConnected && btn.dataset.spotibaiBurst === kind) {
          delete btn.dataset.spotibaiBurst;
        }
      },
      kind === "like" ? 540 : 300,
    );
  }

  function sync(): void {
    const bar = document.querySelector<HTMLElement>(
      '[data-testid="now-playing-bar"]',
    );
    if (!bar) {
      if (observedBar) {
        barObserver.disconnect();
        observedBar = null;
      }
      return;
    }

    if (bar !== observedBar) {
      barObserver.disconnect();
      observedBar = bar;
      // Only watch Spotify's own ARIA attributes (never data-spotibai-*) to avoid feedback loops.
      barObserver.observe(bar, {
        childList: true,
        subtree: true,
        attributes: true,
        attributeFilter: ["aria-label", "aria-checked", "aria-pressed"],
      });
    }

    const trackKey = readBarTrackKey(bar);
    const trackChanged = Boolean(
      lastTrackKey && trackKey && trackKey !== lastTrackKey,
    );
    if (trackKey) lastTrackKey = trackKey;

    const likeBtn = findLikeButton(bar);
    if (likeBtn) {
      ensureOverlay(likeBtn, "like");
      if (!wiredLikeBtn.has(likeBtn)) {
        wiredLikeBtn.add(likeBtn);
        likeBtn.addEventListener("click", () => {
          lastLikeClickAt = performance.now();
          // Re-sync shortly after click in case Spotify updates state asynchronously.
          window.setTimeout(sync, 60);
          window.setTimeout(sync, 220);
        });
      }
      const liked = isLikeButtonLiked(likeBtn);
      const recentlyClicked = performance.now() - lastLikeClickAt < 1600;
      if (
        prevLiked !== null &&
        liked !== prevLiked &&
        (!trackChanged || recentlyClicked)
      ) {
        triggerHeartBurst(likeBtn, liked ? "like" : "unlike");
      }
      prevLiked = liked;
      const likedStr = liked ? "true" : "false";
      if (likeBtn.dataset.spotibaiLiked !== likedStr) {
        likeBtn.dataset.spotibaiLiked = likedStr;
      }
    }

    const shuffleBtn = bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-shuffle"]',
    );
    if (shuffleBtn) {
      ensureOverlay(shuffleBtn, "shuffle");
      const mode = readShuffleMode(shuffleBtn);
      if (shuffleBtn.dataset.spotibaiShuffle !== mode) {
        shuffleBtn.dataset.spotibaiShuffle = mode;
      }
      const activeStr = mode !== "off" ? "true" : "false";
      if (shuffleBtn.dataset.spotibaiActive !== activeStr) {
        shuffleBtn.dataset.spotibaiActive = activeStr;
      }
    }

    const prevBtn = bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-skip-back"]',
    );
    if (prevBtn) {
      ensureOverlay(prevBtn, "skip-back");
    }

    const playBtn = bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-playpause"]',
    );
    if (playBtn) {
      ensureOverlay(playBtn, "playpause");
      const playingStr = isPlayButtonPlaying(playBtn) ? "true" : "false";
      if (playBtn.dataset.spotibaiPlaying !== playingStr) {
        playBtn.dataset.spotibaiPlaying = playingStr;
      }
    }

    const nextBtn = bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-skip-forward"]',
    );
    if (nextBtn) {
      ensureOverlay(nextBtn, "skip-forward");
    }

    const repeatBtn = bar.querySelector<HTMLButtonElement>(
      'button[data-testid="control-button-repeat"]',
    );
    if (repeatBtn) {
      ensureOverlay(repeatBtn, "repeat");
      const mode = readRepeatMode(repeatBtn);
      if (repeatBtn.dataset.spotibaiRepeat !== mode) {
        repeatBtn.dataset.spotibaiRepeat = mode;
      }
      const activeStr = mode !== "off" ? "true" : "false";
      if (repeatBtn.dataset.spotibaiActive !== activeStr) {
        repeatBtn.dataset.spotibaiActive = activeStr;
      }
    }
  }

  return sync;
}
