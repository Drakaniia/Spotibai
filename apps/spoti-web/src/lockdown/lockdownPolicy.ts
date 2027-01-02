const ALLOWED_HOSTS = new Set([
  "open.spotify.com",
  "accounts.spotify.com",
  "login5.spotify.com",
  "challenge.spotify.com",
  "accounts.google.com",
  "accounts.youtube.com",
  "gds.google.com",
  "consent.google.com",
  "myaccount.google.com",
  "appleid.apple.com",
  "idmsa.apple.com",
  "facebook.com",
  "www.facebook.com",
  "m.facebook.com",
  "web.facebook.com",
  "touch.facebook.com",
]);

export function shouldRunLockdown(
  hostname: string,
  isTopFrame: boolean,
): boolean {
  return isTopFrame && hostname.toLowerCase() === "open.spotify.com";
}

export function isAllowedUrl(raw: string | null | undefined): boolean {
  if (!raw || typeof raw !== "string") return false;
  try {
    const parsed = new URL(raw, window.location.href);
    if (parsed.protocol === "about:" && parsed.href === "about:blank")
      return true;
    return (
      parsed.protocol === "https:" &&
      ALLOWED_HOSTS.has(parsed.hostname.toLowerCase())
    );
  } catch {
    return false;
  }
}

export function isEditable(el: EventTarget | null): boolean {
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

// Baseline Spotify upsell, ad-slot, lyrics & miniplayer hiding CSS
export const BASE_CSS = `
  html, body {
    touch-action: pan-x pan-y !important;
    overscroll-behavior: none;
  }
  body, body * {
    user-select: none !important;
    -webkit-user-select: none !important;
  }
  input,
  textarea,
  select,
  [contenteditable="true"],
  [contenteditable="true"] * {
    user-select: text !important;
    -webkit-user-select: text !important;
  }
  button[data-testid="upgrade-button"],
  a[data-testid="upgrade-button"],
  button[aria-label="Upgrade to Premium"],
  a[aria-label="Install App" i],
  button[aria-label="Install App" i],
  a[aria-label="Download app" i],
  button[aria-label="Download app" i],
  a[aria-label="Download Spotify" i],
  button[aria-label="Download Spotify" i],
  a[aria-label="Open App" i],
  button[aria-label="Open App" i],
  a[aria-label="Open in App" i],
  button[aria-label="Open in App" i],
  a[aria-label="Get App" i],
  button[aria-label="Get App" i],
  a[aria-label="Use App" i],
  button[aria-label="Use App" i],
  [data-testid="install-app-button"],
  [data-testid="download-app-button"],
  [data-testid="open-app-button"],
  [data-testid="open-in-app-button"],
  [data-testid="web-player-download-button"],
  [data-testid="mobile-web-open-app"],
  [data-testid="home-banner"],
  [data-testid="premium-upsell"],
  [data-testid="upsell-banner"],
  [data-testid="get-app-banner"],
  [data-testid="mobile-upsell"],
  a[href^="/download"],
  a[href*="spotify.com/download"],
  a[href^="spotify:"],
  a[href*="spotify.app.link"],
  a[href*="spotify.link"],
  a[href*="play.google.com/store"],
  a[href*="apps.apple.com"],
  [data-testid="footer-div"],
  [data-testid="footer"],
  [data-testid="footer-section"],
  nav[aria-label="Footer" i],
  nav[aria-label="Company" i],
  nav[aria-label="Communities" i],
  nav[aria-label="Useful links" i],
  footer:not([data-testid="now-playing-bar"]):not(.mini-player):not(.spotibai-fs-bottom),
  [data-testid="leaderboard-ad-slot"],
  [data-testid="ad-slot-container"],
  [data-testid="hpto-parent-container"],
  [data-testid="sponsored-playlist-banner"],
  [data-testid="signup-bar"],
  [data-testid="signup-button"],
  [data-testid="signup-link"],
  [data-testid="sign-up-link"],
  [data-testid="signup-banner"],
  [data-testid="unauth-banner"],
  [data-testid="login-signup-banner"],
  #sign-up-link,
  a[href*="/signup"],
  a[href*="spotify.com/signup"],
  a[href*="/get-started"],
  div[aria-label="Advertisement"],
  a[data-context-item-type="ad"],
  #leaderboard-ad-element,
  .ads-container,
  [href^="https://adclick.g.doubleclick.net/"],
  #onetrust-consent-sdk,
  #onetrust-banner-sdk,
  #onetrust-pc-sdk,
  .onetrust-pc-dark-filter,
  [data-testid="cookie-banner"],
  button[data-testid="lyrics-button"],
  [data-testid="now-playing-bar"] button[aria-label="Lyrics"],
  [data-testid="now-playing-bar"] button[aria-label*="Lyrics" i],
  button[data-testid="pip-toggle-button"],
  button[data-testid="miniplayer-button"],
  [data-testid="now-playing-bar"] button[aria-label="Open Miniplayer"],
  [data-testid="now-playing-bar"] button[aria-label*="Miniplayer" i],
  [data-testid="now-playing-bar"] button[aria-label*="Mini player" i],
  [data-testid="now-playing-bar"] button[aria-label*="Picture-in-Picture" i],
  [data-testid="now-playing-bar"] button[aria-label*="Picture in Picture" i],
  button[data-testid="fullscreen-mode-button"],
  [data-testid="now-playing-bar"] button[aria-label="Enter full screen"]:not([data-spotibai-fullscreen-btn]),
  [data-testid="now-playing-bar"] button[aria-label="Exit full screen"]:not([data-spotibai-fullscreen-btn]),
  [data-testid="now-playing-bar"] button[aria-label*="full screen" i]:not([data-spotibai-fullscreen-btn]) {
    display: none !important;
  }
`;

export function injectStyle(id: string, css: string): void {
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
