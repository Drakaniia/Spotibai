/**
 * The full player opening out of the mini player and folding back into it, as
 * the app's PlayerSheet does: the card's edges run between the mini player's
 * and the window's, the cover flies between the two covers, and the rest
 * fades in once the card is mostly open.
 */
export const OPEN_MS = 500;
export const CLOSE_MS = 460;
export const PANEL_MORPH_MS = 440;
const EASE = "cubic-bezier(0.3, 0.1, 0.2, 1)";
export const PANEL_MORPH_EASE = "cubic-bezier(0.2, 0, 0, 1)";

export interface RectLike {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Off with Settings › Motion, or when the system asks for less motion. */
export function motionAllowed(): boolean {
  return (
    document.documentElement.dataset.motion !== "false" &&
    !window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );
}

/** The first of [selector]'s elements that is on screen. */
function shown(selector: string): HTMLElement | null {
  for (const el of document.querySelectorAll<HTMLElement>(selector)) {
    const r = el.getBoundingClientRect();
    if (r.width > 0 && r.height > 0 && el.checkVisibility?.() !== false)
      return el;
  }
  return null;
}

function clipAt(r: DOMRect, radius: number): string {
  return `inset(${r.top}px ${innerWidth - r.right}px ${innerHeight - r.bottom}px ${r.left}px round ${radius}px)`;
}

/** The transform that puts [to] (measured as it stands) over [from], about its centre; [k] is the scale it already has. */
export function flightTransform(from: RectLike, to: RectLike, k = 1): string {
  const safeK = Math.max(0.01, k);
  const dx = from.left + from.width / 2 - (to.left + to.width / 2);
  const dy = from.top + from.height / 2 - (to.top + to.height / 2);
  const sx = from.width / Math.max(1, to.width);
  const sy = from.height / Math.max(1, to.height);
  return `translate(${dx / safeK}px, ${dy / safeK}px) scale(${sx}, ${sy})`;
}

/**
 * FLIP keyframes that fly an artwork box from [from] to [to] while compensating
 * border-radius for scale so rounded corners stay visually linear throughout.
 */
export function coverFlipKeyframes(
  from: RectLike,
  to: RectLike,
  startRadius: number,
  endRadius: number,
  k = 1,
): Keyframe[] {
  const safeK = Math.max(0.01, k);
  const dx = (from.left + from.width / 2 - (to.left + to.width / 2)) / safeK;
  const dy = (from.top + from.height / 2 - (to.top + to.height / 2)) / safeK;
  const sx = from.width / Math.max(1, to.width);
  const sy = from.height / Math.max(1, to.height);
  const startVisualScale = Math.max(0.01, sx * safeK);
  const midSx = (sx + 1) * 0.5;
  const midSy = (sy + 1) * 0.5;
  const midVisualScale = Math.max(0.01, midSx * safeK);
  const midRadius = (startRadius + endRadius) * 0.5;

  return [
    {
      offset: 0,
      transform: `translate(${dx}px, ${dy}px) scale(${sx}, ${sy})`,
      borderRadius: `${(startRadius / startVisualScale).toFixed(2)}px`,
    },
    {
      offset: 0.5,
      transform: `translate(${dx * 0.5}px, ${dy * 0.5}px) scale(${midSx}, ${midSy})`,
      borderRadius: `${(midRadius / midVisualScale).toFixed(2)}px`,
    },
    {
      offset: 1,
      transform: "none",
      borderRadius: `${endRadius}px`,
    },
  ];
}

/**
 * Runs the open or close animation on [root]; [cover] is the big cover,
 * [offset] how far a touch drag had already pulled the sheet down. Resolves
 * when it has finished, at once when there is nothing to animate.
 */
const live = new WeakMap<HTMLElement, Animation[]>();

export function morphPlayer(
  root: HTMLElement,
  cover: HTMLElement | null,
  opening: boolean,
  offset = 0,
): Promise<void> {
  // Reopened while it was still closing: the new motion takes over from the old one.
  live.get(root)?.forEach((a) => a.cancel());
  const fades = [...root.querySelectorAll<HTMLElement>("[data-morph-fade]")];
  if (!motionAllowed()) {
    if (!opening) return Promise.resolve();
    const fade = root.animate({ opacity: [0, 1] }, { duration: 160 });
    live.set(root, [fade]);
    return fade.finished.then(
      () => undefined,
      () => undefined,
    );
  }
  const ms = opening ? OPEN_MS : CLOSE_MS;
  const card = shown("[data-player-origin]");
  const small = shown("[data-cover-origin]");
  const running: Animation[] = [];
  const order = <T>(frames: [T, T]) =>
    opening ? frames : [frames[1], frames[0]];

  if (card) {
    const radius =
      Number.parseFloat(getComputedStyle(card).borderTopLeftRadius) || 28;
    running.push(
      root.animate(
        {
          clipPath: order([
            clipAt(card.getBoundingClientRect(), radius),
            "inset(0px 0px 0px 0px round 0px)",
          ]),
          translate: opening ? ["0 0", "0 0"] : [`0 ${offset}px`, "0 0"],
        },
        { duration: ms, easing: EASE, fill: opening ? "none" : "forwards" },
      ),
    );
  } else {
    running.push(
      root.animate(
        { opacity: order([0, 1]), translate: order(["0 32px", "0 0"]) },
        { duration: ms, easing: EASE, fill: opening ? "none" : "forwards" },
      ),
    );
  }

  if (cover && small) {
    const to = cover.getBoundingClientRect();
    if (to.width > 0) {
      const at = new DOMRect(to.left, to.top - offset, to.width, to.height);
      const k = Number.parseFloat(getComputedStyle(cover).scale) || 1;
      const smallRadius = getComputedStyle(small).borderTopLeftRadius || "10px";
      const coverRadius = getComputedStyle(cover).borderTopLeftRadius || "28px";
      // The small cover is the one flying: hidden while its copy travels.
      small.style.visibility = "hidden";
      const fly = cover.animate(
        {
          transform: order([
            flightTransform(small.getBoundingClientRect(), at, k),
            "none",
          ]),
          borderRadius: order([smallRadius, coverRadius]),
        },
        { duration: ms, easing: EASE, fill: opening ? "none" : "forwards" },
      );
      void fly.finished.finally(() => (small.style.visibility = ""));
      running.push(fly);
    }
  }

  for (const el of fades) {
    running.push(
      el.animate(
        { opacity: order([0, 1]), translate: order(["0 12px", "0 0"]) },
        opening
          ? {
              duration: ms * 0.7,
              delay: ms * 0.3,
              easing: EASE,
              fill: "backwards",
            }
          : { duration: ms * 0.35, easing: "ease-in", fill: "forwards" },
      ),
    );
  }
  live.set(root, running);
  return Promise.all(running.map((a) => a.finished)).then(() => undefined);
}
