export {};

declare global {
  interface Window {
    __sputLockdown?: boolean;
    __sputDesktopChrome?: boolean;
    __sputDownloads?: boolean;
    __sputInjectCss?: (css: string) => void;
    __sputSetMaximized?: (maximized: boolean) => void;
    __sputDownloadsEvent?: (event: unknown) => void;
    SputDownloadsBridge?: {
      postMessage: (message: string) => void;
    };
    chrome?: {
      webview?: {
        postMessage: (message: string) => void;
      };
    };
  }
}
