/// <reference types="vite/client" />
export {};

declare global {
  const __APP_VERSION__: string;

  interface SpotibaiSpotifySession {
    auth: string | null;
    clientToken: string | null;
    appVersion: string | null;
    currentTrackId: string | null;
    lyricsCache: Map<string, unknown>;
  }

  interface Window {
    __spotibaiLockdown?: boolean;
    __spotibaiDesktopChrome?: boolean;
    __spotibaiDownloads?: boolean;
    __spotibaiSpotifySession?: SpotibaiSpotifySession;
    __spotibaiInjectCss?: (css: string) => void;
    __spotibaiSetMaximized?: (maximized: boolean) => void;
    __spotibaiHandleBack?: () => boolean;
    __spotibaiDownloadsEvent?: (event: unknown) => void;
    __spotibaiSessionCopied?: (ok: boolean, message: string) => void;
    SpotibaiDownloadsBridge?: {
      postMessage: (message: string) => void;
    };
    chrome?: {
      webview?: {
        postMessage: (message: string) => void;
      };
    };
  }
}
