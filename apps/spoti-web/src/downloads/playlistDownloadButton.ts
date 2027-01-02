import { parseSpotifyHref, type SpotifyContextTarget } from "./contextMenu";

export const PLAYLIST_DL_BTN_ATTR = "data-spotibai-playlist-dl";
export const REPLACED_DL_ATTR = "data-spotibai-replaced-dl";

const NATIVE_DL_SELECTOR = [
  '[data-testid="download-button"]',
  '[data-testid="playlist-download-button"]',
  'button[aria-label="Download" i]',
  'button[aria-label="Download playlist" i]',
  'button[aria-label="Download album" i]',
  'button[aria-label^="Download " i]',
].join(", ");

const IGNORED_DOWNLOAD_LABELS = new Set([
  "download app",
  "install app",
  "download spotify",
  "download the free app",
  "get the app",
  "open in desktop app",
]);

function normalize(text: string | null | undefined): string {
  return (text || "").replace(/\s+/g, " ").trim().toLowerCase();
}

function isNativePlaylistDownloadButton(el: Element): el is HTMLButtonElement {
  if (!(el instanceof HTMLButtonElement)) return false;
  if (el.hasAttribute(PLAYLIST_DL_BTN_ATTR)) return false;
  if (
    el.closest("#spotibai-downloads-host") ||
    el.closest("#spotibai-update-host") ||
    el.closest('[role="menu"]')
  ) {
    return false;
  }
  const aria = normalize(el.getAttribute("aria-label"));
  if (IGNORED_DOWNLOAD_LABELS.has(aria)) return false;
  return el.matches(NATIVE_DL_SELECTOR);
}

function findCurrentListTarget(): SpotifyContextTarget | null {
  const parsed = parseSpotifyHref(window.location.pathname);
  if (!parsed || (parsed.kind !== "playlist" && parsed.kind !== "album")) {
    return null;
  }
  return {
    kind: parsed.kind,
    id: parsed.id,
    url: `https://open.spotify.com/${parsed.kind}/${parsed.id}`,
    capturedAt: Date.now(),
  };
}

function findActionBar(): HTMLElement | null {
  const main =
    document.querySelector<HTMLElement>("#main-view") ||
    document.querySelector<HTMLElement>(".Root__main-view") ||
    document.querySelector<HTMLElement>("main");
  if (!main) return null;

  const explicit = main.querySelector<HTMLElement>(
    '[data-testid="action-bar-row"]',
  );
  if (explicit) return explicit;

  const pageRoot =
    main.querySelector<HTMLElement>(
      '[data-testid="playlist-page"], [data-testid="album-page"]',
    ) || main;

  const anchor = pageRoot.querySelector<HTMLElement>(
    '[data-testid="more-button"], button[aria-label*="Invite collaborators" i], [data-testid="play-button"]',
  );
  if (!anchor) return null;

  let cur: HTMLElement | null = anchor.parentElement;
  for (let i = 0; i < 4 && cur && cur !== pageRoot; i++) {
    if (cur.querySelectorAll("button").length >= 3) return cur;
    cur = cur.parentElement;
  }
  return anchor.parentElement;
}

function createCircularDownloadIcon(): SVGSVGElement {
  const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("width", "24");
  svg.setAttribute("height", "24");
  svg.setAttribute("fill", "none");
  svg.setAttribute("stroke", "currentColor");
  svg.setAttribute("stroke-width", "1.9");
  svg.setAttribute("stroke-linecap", "round");
  svg.setAttribute("stroke-linejoin", "round");
  svg.setAttribute("aria-hidden", "true");

  const circle = document.createElementNS(
    "http://www.w3.org/2000/svg",
    "circle",
  );
  circle.setAttribute("cx", "12");
  circle.setAttribute("cy", "12");
  circle.setAttribute("r", "9.25");

  const arrow = document.createElementNS("http://www.w3.org/2000/svg", "path");
  arrow.setAttribute("d", "M12 7.5v8M8.75 12.25 12 15.5l3.25-3.25");

  svg.append(circle, arrow);
  return svg;
}

function hideNativeButton(btn: HTMLButtonElement): void {
  if (btn.getAttribute(REPLACED_DL_ATTR) !== "true") {
    btn.setAttribute(REPLACED_DL_ATTR, "true");
    btn.setAttribute("aria-hidden", "true");
    btn.tabIndex = -1;
  }
}

export function syncPlaylistDownloadButton(
  onDownload: (target: SpotifyContextTarget) => Promise<void> | void,
): void {
  const target = findCurrentListTarget();
  const actionBar = target ? findActionBar() : null;

  if (!target || !actionBar) {
    for (const stale of document.querySelectorAll(
      `[${PLAYLIST_DL_BTN_ATTR}]`,
    )) {
      stale.remove();
    }
    return;
  }

  const nativeBtn = Array.from(actionBar.querySelectorAll("button")).find(
    isNativePlaylistDownloadButton,
  );
  if (nativeBtn) hideNativeButton(nativeBtn);

  const label =
    target.kind === "album" ? "Download album" : "Download playlist";

  let btn = actionBar.querySelector<HTMLButtonElement>(
    `button[${PLAYLIST_DL_BTN_ATTR}]`,
  );
  if (!btn) {
    btn = document.createElement("button");
    btn.type = "button";
    btn.setAttribute(PLAYLIST_DL_BTN_ATTR, "true");
    btn.dataset.state = "idle";
    btn.appendChild(createCircularDownloadIcon());

    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      const el = e.currentTarget as HTMLButtonElement;
      if (el.dataset.state === "busy") return;
      const current = findCurrentListTarget();
      if (!current) return;

      el.dataset.state = "busy";
      el.disabled = true;
      Promise.resolve(onDownload(current))
        .then(() => {
          el.dataset.state = "done";
          window.setTimeout(() => {
            if (el.isConnected && el.dataset.state === "done") {
              el.dataset.state = "idle";
            }
          }, 2400);
        })
        .catch(() => {
          el.dataset.state = "idle";
        })
        .finally(() => {
          el.disabled = false;
        });
    });
  }

  if (btn.getAttribute("aria-label") !== label) {
    btn.setAttribute("aria-label", label);
    btn.title = label;
  }
  if (btn.dataset.targetId !== target.id) {
    btn.dataset.targetId = target.id;
    btn.dataset.targetKind = target.kind;
    btn.dataset.state = "idle";
    btn.disabled = false;
  }

  // Place right where Spotify's native download button lived (or before invite/more button).
  if (nativeBtn && nativeBtn.parentElement) {
    if (
      btn.parentElement !== nativeBtn.parentElement ||
      btn.nextSibling !== nativeBtn
    ) {
      nativeBtn.parentElement.insertBefore(btn, nativeBtn);
    }
    return;
  }

  if (btn.isConnected && actionBar.contains(btn)) return;

  const fallbackAnchor = actionBar.querySelector<HTMLElement>(
    'button[aria-label*="Invite collaborators" i], [data-testid="more-button"]',
  );
  if (fallbackAnchor && fallbackAnchor.parentElement) {
    fallbackAnchor.parentElement.insertBefore(btn, fallbackAnchor);
  } else {
    actionBar.appendChild(btn);
  }
}

export function interceptNativePlaylistDownloadClick(
  onDownload: (target: SpotifyContextTarget) => Promise<void> | void,
): () => void {
  const onClick = (e: Event) => {
    if (!(e.target instanceof Element)) return;
    const rawBtn = e.target.closest("button");
    if (!rawBtn || !isNativePlaylistDownloadButton(rawBtn)) return;
    const target = findCurrentListTarget();
    if (!target) return;
    const actionBar = findActionBar();
    if (!actionBar || !actionBar.contains(rawBtn)) return;

    e.preventDefault();
    e.stopPropagation();
    e.stopImmediatePropagation();
    hideNativeButton(rawBtn);
    void onDownload(target);
  };

  window.addEventListener("click", onClick, { capture: true });
  return () => window.removeEventListener("click", onClick, { capture: true });
}
