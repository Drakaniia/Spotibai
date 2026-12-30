const ALLOWED_HOSTS = new Set([
  "open.spotify.com",
  "accounts.spotify.com",
  "login5.spotify.com",
  "challenge.spotify.com",
  "accounts.google.com",
  "accounts.youtube.com",
  "appleid.apple.com",
]);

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
