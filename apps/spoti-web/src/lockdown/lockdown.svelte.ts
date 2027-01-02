import { installAdSkipper } from "./adSkipper";
import {
  BASE_CSS,
  injectStyle,
  isAllowedUrl,
  isEditable,
  shouldRunLockdown,
} from "./lockdownPolicy";
import {
  disablePictureInPicture,
  installMediaSessionBridge,
  installSpotifySessionCapture,
} from "./sessionBridge";
import { installSpotifyUiCleanup } from "./uiCleanup";

// Only run JS/DOM lockdown in the top-level Spotify player frame so login pages,
// reCAPTCHA iframes, and third-party OAuth hosts never see modified globals or DOM mutations.
if (
  !window.__spotibaiLockdown &&
  shouldRunLockdown(window.location.hostname, window.top === window)
) {
  window.__spotibaiLockdown = true;

  // Block browser context menu (Back / Forward / Inspect / Open in new tab)
  window.addEventListener("contextmenu", (e) => e.preventDefault(), {
    capture: true,
  });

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
    installMediaSessionBridge();
    installSpotifySessionCapture();
    disablePictureInPicture();
  }

  // Lock viewport scaling and block pinch-zoom gestures on touch webviews.
  const lockViewportZoom = () => {
    let meta = document.querySelector<HTMLMetaElement>('meta[name="viewport"]');
    const content =
      "width=device-width, initial-scale=1.0, maximum-scale=1.0, minimum-scale=1.0, user-scalable=no, viewport-fit=cover";
    if (!meta) {
      if (!document.head) return;
      meta = document.createElement("meta");
      meta.name = "viewport";
      document.head.appendChild(meta);
    }
    if (meta.getAttribute("content") !== content) {
      meta.setAttribute("content", content);
    }
  };
  lockViewportZoom();
  document.addEventListener("DOMContentLoaded", lockViewportZoom, {
    once: true,
  });
  window.addEventListener(
    "touchstart",
    (e) => {
      if (e.touches.length > 1) e.preventDefault();
    },
    { capture: true, passive: false },
  );
  window.addEventListener(
    "touchmove",
    (e) => {
      if (e.touches.length > 1) e.preventDefault();
    },
    { capture: true, passive: false },
  );
  window.addEventListener("gesturestart", (e) => e.preventDefault(), {
    capture: true,
    passive: false,
  });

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

  installSpotifyUiCleanup();
}
