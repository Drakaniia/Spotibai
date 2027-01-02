/// <reference types="vite/client" />
export {};

declare global {
  const __APP_VERSION__: string;

  interface SpotibaiSpotifySession {
    auth: string | null;
    clientToken: string | null;
    appVersion: string | null;
    appPlatform?: string | null;
    currentTrackId: string | null;
    lyricsCache: Map<string, unknown>;
    libraryV3Hash?: string | null;
    libraryV3Url?: string | null;
    libraryV3Cache?: unknown;
  }

  interface SpotibaiMediaSessionBridge {
    positionSec: number;
    durationSec: number;
    playbackRate: number;
    updatedAtMs: number;
    handlers: Partial<Record<MediaSessionAction, MediaSessionActionHandler>>;
  }

  interface Window {
    __spotibaiLockdown?: boolean;
    __spotibaiDesktopChrome?: boolean;
    __spotibaiDownloads?: boolean;
    __spotibaiSpotifySession?: SpotibaiSpotifySession;
    __spotibaiMediaSession?: SpotibaiMediaSessionBridge;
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
