// Capture MediaSession position state & action handlers so Spotibai's custom mini-player
// and fullscreen player can track progress and invoke play/pause/next/prev/seek on Mobile Web.
export function installMediaSessionBridge(): void {
  const msBridge = (window.__spotibaiMediaSession ??= {
    positionSec: 0,
    durationSec: 0,
    playbackRate: 1,
    updatedAtMs: 0,
    handlers: {},
  });
  try {
    const ms = navigator.mediaSession;
    if (!ms) return;
    const origSetPos = ms.setPositionState?.bind(ms);
    if (typeof origSetPos === "function") {
      ms.setPositionState = function (state?: MediaPositionState) {
        if (
          state &&
          typeof state.duration === "number" &&
          Number.isFinite(state.duration)
        ) {
          msBridge.durationSec = Math.max(0, state.duration);
          msBridge.positionSec =
            typeof state.position === "number" &&
            Number.isFinite(state.position)
              ? Math.max(0, state.position)
              : 0;
          msBridge.playbackRate =
            typeof state.playbackRate === "number" && state.playbackRate > 0
              ? state.playbackRate
              : 1;
          msBridge.updatedAtMs = performance.now();
        } else if (!state) {
          msBridge.durationSec = 0;
          msBridge.positionSec = 0;
          msBridge.updatedAtMs = 0;
        }
        return origSetPos(state);
      };
    }
    const origSetHandler = ms.setActionHandler?.bind(ms);
    if (typeof origSetHandler === "function") {
      ms.setActionHandler = function (
        action: MediaSessionAction,
        handler: MediaSessionActionHandler | null,
      ) {
        if (handler) msBridge.handlers[action] = handler;
        else delete msBridge.handlers[action];
        return origSetHandler(action, handler);
      };
    }
  } catch {}
}

// Capture Spotify's active session headers & color-lyrics responses so Spotibai's fullscreen player
// can fetch Spotify's own synced lyrics directly without ever opening Spotify's lyrics page/sidebar.
export function installSpotifySessionCapture(): void {
  const session = (window.__spotibaiSpotifySession ??= {
    auth: null,
    clientToken: null,
    appVersion: null,
    appPlatform: null,
    currentTrackId: null,
    lyricsCache: new Map<string, unknown>(),
    libraryV3Hash: null,
    libraryV3Url: null,
    libraryV3Cache: null,
  });

  const captureHeader = (name: string, value: string | null | undefined) => {
    if (!value) return;
    const lower = name.toLowerCase();
    if (lower === "authorization" && value.startsWith("Bearer ")) {
      session.auth = value;
    } else if (lower === "client-token") {
      session.clientToken = value;
    } else if (lower === "spotify-app-version") {
      session.appVersion = value;
    } else if (lower === "app-platform") {
      session.appPlatform = value;
    }
  };

  const readHeaders = (headers: HeadersInit | undefined) => {
    if (!headers) return;
    if (headers instanceof Headers) {
      headers.forEach((v, k) => captureHeader(k, v));
    } else if (Array.isArray(headers)) {
      for (const [k, v] of headers) captureHeader(k, v);
    } else {
      for (const [k, v] of Object.entries(headers)) captureHeader(k, v);
    }
  };

  const origSessionFetch = window.fetch;
  if (typeof origSessionFetch !== "function") return;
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
    if (/(?:^https:\/\/[^/]*spotify\.com\/|spclient)/i.test(reqUrl)) {
      try {
        if (input instanceof Request) readHeaders(input.headers);
        readHeaders(init?.headers);
      } catch {}
    }
    let isLibraryV3 = false;
    if (/api-partner\.spotify\.com\/pathfinder\/v[12]\/query\b/i.test(reqUrl)) {
      try {
        const parsedUrl = new URL(reqUrl);
        if (parsedUrl.searchParams.get("operationName") === "libraryV3") {
          isLibraryV3 = true;
          session.libraryV3Url = `${parsedUrl.origin}${parsedUrl.pathname}`;
          const extRaw = parsedUrl.searchParams.get("extensions");
          if (extRaw) {
            const ext = JSON.parse(extRaw) as {
              persistedQuery?: { sha256Hash?: string };
            };
            if (ext?.persistedQuery?.sha256Hash) {
              session.libraryV3Hash = ext.persistedQuery.sha256Hash;
            }
          }
        } else if (typeof init?.body === "string") {
          const body = JSON.parse(init.body) as {
            operationName?: string;
            extensions?: { persistedQuery?: { sha256Hash?: string } };
          };
          if (body?.operationName === "libraryV3") {
            isLibraryV3 = true;
            session.libraryV3Url = `${parsedUrl.origin}${parsedUrl.pathname}`;
            if (body.extensions?.persistedQuery?.sha256Hash) {
              session.libraryV3Hash = body.extensions.persistedQuery.sha256Hash;
            }
          }
        }
      } catch {}
    }
    const promise = Reflect.apply(origSessionFetch, this, [input, init]);
    if (isLibraryV3) {
      promise
        .then((resp) => {
          if (!resp || !resp.ok) return;
          return resp
            .clone()
            .json()
            .then((data) => {
              session.libraryV3Cache = data;
            })
            .catch(() => {});
        })
        .catch(() => {});
    }
    const lyricsMatch = reqUrl.match(
      /\/color-lyrics\/v2\/track\/([A-Za-z0-9]{22})\b/,
    );
    if (lyricsMatch) {
      const trackId = lyricsMatch[1]!;
      promise
        .then((resp) => {
          if (!resp || !resp.ok) return;
          return resp
            .clone()
            .json()
            .then((data) => {
              session.lyricsCache.set(trackId, data);
            })
            .catch(() => {});
        })
        .catch(() => {});
    }
    return promise;
  };
}

// Disable Document Picture-in-Picture / Miniplayer feature completely.
export function disablePictureInPicture(): void {
  const rejectPip = () =>
    Promise.reject(
      new DOMException("Miniplayer is disabled", "NotAllowedError"),
    );
  try {
    const docPip = (
      window as Window & {
        documentPictureInPicture?: { requestWindow?: () => Promise<Window> };
      }
    ).documentPictureInPicture;
    if (docPip && typeof docPip === "object") {
      Object.defineProperty(docPip, "requestWindow", {
        value: rejectPip,
        writable: false,
        configurable: false,
      });
    }
    const docPipProto = (
      window as unknown as {
        DocumentPictureInPicture?: { prototype?: object };
      }
    ).DocumentPictureInPicture?.prototype;
    if (docPipProto) {
      Object.defineProperty(docPipProto, "requestWindow", {
        value: rejectPip,
        writable: false,
        configurable: false,
      });
    }
  } catch {}
  try {
    Object.defineProperty(Document.prototype, "pictureInPictureEnabled", {
      get: () => false,
      configurable: false,
    });
  } catch {}
  try {
    Object.defineProperty(
      HTMLVideoElement.prototype,
      "requestPictureInPicture",
      {
        value: rejectPip,
        writable: false,
        configurable: false,
      },
    );
  } catch {}
  window.addEventListener(
    "click",
    (e) => {
      const target = e.target instanceof Element ? e.target : null;
      if (!target) return;
      if (
        target.closest(
          'button[data-testid="lyrics-button"], button[data-testid="pip-toggle-button"], button[data-testid="miniplayer-button"], button[data-testid="fullscreen-mode-button"], [data-testid="now-playing-bar"] button[aria-label*="Lyrics" i], [data-testid="now-playing-bar"] button[aria-label*="Miniplayer" i], [data-testid="now-playing-bar"] button[aria-label*="Mini player" i], [data-testid="now-playing-bar"] button[aria-label*="Picture-in-Picture" i], [data-testid="now-playing-bar"] button[aria-label*="full screen" i]:not([data-spotibai-fullscreen-btn])',
        )
      ) {
        e.preventDefault();
        e.stopPropagation();
        e.stopImmediatePropagation();
      }
    },
    { capture: true },
  );
}
