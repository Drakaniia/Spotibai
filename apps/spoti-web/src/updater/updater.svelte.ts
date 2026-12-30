import { callBackend, onUpdateProgress } from "../downloads/downloadsBridge";

const FIRST_CHECK_MS = 10_000;
const RELEASES_PAGE_URL =
  "https://github.com/Drakaniia/Spotibai/releases/latest";
const NEEDS_INSTALL_PERMISSION = "needs_install_permission";

export type UpdateStatus =
  | "idle"
  | "checking"
  | "up-to-date"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "error";

export interface UpdateCheckResult {
  available: boolean;
  currentVersion: string;
  version: string | null;
  notes: string | null;
  pageUrl: string;
  assetName: string | null;
  supported: boolean;
}

export interface ReleaseNoteSegment {
  text: string;
  bold?: boolean;
  href?: string;
}

export function isSpotibaiGithubUrl(raw: string): boolean {
  try {
    const u = new URL(raw);
    return (
      u.protocol === "https:" &&
      u.hostname === "github.com" &&
      u.pathname.startsWith("/Drakaniia/Spotibai/") &&
      !u.username &&
      !u.password
    );
  } catch {
    return false;
  }
}

/** Splits GitHub release notes into plain/bold/link runs without HTML injection. */
export function parseReleaseNoteLines(notes: string): ReleaseNoteSegment[][] {
  const tokenRe = /\*\*([^*]+)\*\*|(https:\/\/[^\s)]+)/g;
  return notes.split(/\r?\n/).map((line) => {
    const segments: ReleaseNoteSegment[] = [];
    let last = 0;
    for (const match of line.matchAll(tokenRe)) {
      const idx = match.index ?? 0;
      if (idx > last) segments.push({ text: line.slice(last, idx) });
      if (match[1] !== undefined) {
        segments.push({ text: match[1], bold: true });
      } else if (match[2] !== undefined) {
        const raw = match[2].replace(/[.,;!?]+$/, "");
        const trail = match[2].slice(raw.length);
        segments.push(
          isSpotibaiGithubUrl(raw) ? { text: raw, href: raw } : { text: raw },
        );
        if (trail) segments.push({ text: trail });
      }
      last = idx + match[0].length;
    }
    if (last < line.length) segments.push({ text: line.slice(last) });
    return segments;
  });
}

let status = $state<UpdateStatus>("idle");
let supported = $state(true);
let currentVersion = $state<string>(
  typeof __APP_VERSION__ === "string" ? __APP_VERSION__ : "",
);
let availableVersion = $state<string | null>(null);
let notes = $state<string | null>(null);
let releaseUrl = $state<string>(RELEASES_PAGE_URL);
let progress = $state<number | null>(null);
let error = $state<string | null>(null);
let promptOpen = $state(false);
let busy = false;
let listenerBound = false;

function ensureProgressListener(): void {
  if (listenerBound) return;
  listenerBound = true;
  onUpdateProgress((pct, nextStatus) => {
    progress = pct;
    status = nextStatus;
  });
}

async function checkForUpdate(silent = false): Promise<boolean> {
  if (busy) return false;
  ensureProgressListener();
  busy = true;
  status = "checking";
  error = null;
  try {
    const res = await callBackend<UpdateCheckResult>("check_update", {}, 25000);
    supported = res.supported;
    if (res.currentVersion) currentVersion = res.currentVersion;
    if (res.pageUrl && isSpotibaiGithubUrl(res.pageUrl)) {
      releaseUrl = res.pageUrl;
    }
    if (res.available && res.version) {
      availableVersion = res.version;
      notes = res.notes?.trim() || null;
      status = "available";
      return true;
    }
    availableVersion = null;
    notes = null;
    status = silent ? "idle" : "up-to-date";
    return false;
  } catch (e) {
    if (silent) {
      console.warn("updater:", e);
      status = availableVersion ? "available" : "idle";
    } else {
      status = "error";
      error = e instanceof Error ? e.message : String(e);
    }
    return false;
  } finally {
    busy = false;
  }
}

async function installUpdate(): Promise<void> {
  if (busy || !availableVersion) return;
  ensureProgressListener();
  busy = true;
  error = null;
  status = "downloading";
  progress = 0;
  try {
    const res = await callBackend<{ status: string }>(
      "install_update",
      {},
      180_000,
    );
    progress = 100;
    status = res.status === "installing" ? "installing" : "ready";
  } catch (e) {
    const msg = e instanceof Error ? e.message : String(e);
    status = "error";
    error = msg.includes(NEEDS_INSTALL_PERMISSION)
      ? "Allow Spotibai to install apps on the settings screen that just opened, then tap Update again."
      : msg;
  } finally {
    busy = false;
  }
}

async function openReleasePage(url = releaseUrl): Promise<void> {
  if (!isSpotibaiGithubUrl(url)) return;
  try {
    await callBackend("open_release_url", { url }, 10_000);
  } catch (e) {
    status = "error";
    error = e instanceof Error ? e.message : String(e);
  }
}

export const updater = {
  get supported() {
    return supported;
  },
  get currentVersion() {
    return currentVersion;
  },
  get status() {
    return status;
  },
  get availableVersion() {
    return availableVersion;
  },
  get notes() {
    return notes;
  },
  get releaseUrl() {
    return releaseUrl;
  },
  get progress() {
    return progress;
  },
  get error() {
    return error;
  },
  get promptOpen() {
    return promptOpen;
  },
  openPrompt: () => {
    promptOpen = true;
  },
  dismissPrompt: () => {
    promptOpen = false;
  },
  check: (silent = false) => checkForUpdate(silent),
  install: () => installUpdate(),
  openReleasePage,
};

/** Checks once after launch and opens the modal when a newer release exists (never auto-installs). */
export function startUpdater(): () => void {
  ensureProgressListener();
  const first = window.setTimeout(() => {
    void checkForUpdate(true).then((found) => {
      if (found) promptOpen = true;
    });
  }, FIRST_CHECK_MS);
  return () => window.clearTimeout(first);
}
