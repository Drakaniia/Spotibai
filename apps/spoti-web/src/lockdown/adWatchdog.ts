const RECOVERY_STORAGE_KEY = "__spotibai_ad_recover";
const RELOAD_WINDOW_MS = 60_000;
const MAX_RELOADS_PER_WINDOW = 2;

export const LAST_AD_RELOAD_MS = 2_500;
export const DEFAULT_AD_RELOAD_MS = 6_000;

export interface AdBreakMeta {
  index: number;
  total: number;
  isLastAd: boolean;
  remainingSec: number | null;
}

export interface RecoveryStorageState {
  pendingResume: boolean;
  reloadTimestamps: number[];
}

export function parseAdBreakMeta(text: string): AdBreakMeta | null {
  if (!text) return null;
  const ofMatch = text.match(/Advertisement\s*[•·|-]\s*(\d+)\s+of\s+(\d+)/i);
  const remMatch = text.match(/\b(\d+)\s*s\s+left\b/i);
  const remainingSec = remMatch ? Number.parseInt(remMatch[1]!, 10) : null;
  if (!ofMatch) {
    return remainingSec !== null
      ? { index: 0, total: 0, isLastAd: false, remainingSec }
      : null;
  }
  const index = Number.parseInt(ofMatch[1]!, 10);
  const total = Number.parseInt(ofMatch[2]!, 10);
  return {
    index,
    total,
    isLastAd: total > 0 && index >= total,
    remainingSec,
  };
}

export function pruneReloadTimestamps(
  timestamps: number[],
  now: number,
  windowMs = RELOAD_WINDOW_MS,
): number[] {
  return timestamps.filter(
    (ts) => Number.isFinite(ts) && ts <= now && now - ts < windowMs,
  );
}

export function canTriggerReload(
  timestamps: number[],
  now: number,
  online = true,
): boolean {
  if (!online) return false;
  return pruneReloadTimestamps(timestamps, now).length < MAX_RELOADS_PER_WINDOW;
}

export function reloadThresholdFor(meta: AdBreakMeta | null): number {
  return meta?.isLastAd ? LAST_AD_RELOAD_MS : DEFAULT_AD_RELOAD_MS;
}

export interface WatchdogDecisionInput {
  stuckMs: number;
  meta: AdBreakMeta | null;
  playButtonPaused: boolean;
  playAttempts: number;
  msSinceLastPlay: number;
  endedAttempts: number;
  msSinceLastEnded: number;
  swappedForCurrentAd: boolean;
  hasStalledNonNoopMedia: boolean;
  canReload: boolean;
}

export type WatchdogAction =
  "none" | "swap-noop" | "click-play" | "dispatch-ended" | "reload";

export function decideWatchdogAction(
  input: WatchdogDecisionInput,
): WatchdogAction {
  const threshold = reloadThresholdFor(input.meta);
  if (
    input.stuckMs >= threshold &&
    input.canReload &&
    (input.playAttempts > 0 ||
      input.endedAttempts > 0 ||
      input.playButtonPaused ||
      input.stuckMs >= threshold + 500)
  ) {
    return "reload";
  }
  if (
    input.stuckMs >= 700 &&
    !input.swappedForCurrentAd &&
    input.hasStalledNonNoopMedia
  ) {
    return "swap-noop";
  }
  if (
    input.stuckMs >= 800 &&
    input.playButtonPaused &&
    input.playAttempts < 2 &&
    input.msSinceLastPlay >= 900
  ) {
    return "click-play";
  }
  if (
    input.stuckMs >= 1_400 &&
    input.endedAttempts < 2 &&
    input.msSinceLastEnded >= 800
  ) {
    return "dispatch-ended";
  }
  return "none";
}

export function readRecoveryStorage(): RecoveryStorageState {
  try {
    const raw = window.sessionStorage.getItem(RECOVERY_STORAGE_KEY);
    if (!raw) return { pendingResume: false, reloadTimestamps: [] };
    const parsed = JSON.parse(raw) as Partial<RecoveryStorageState>;
    const reloadTimestamps = Array.isArray(parsed.reloadTimestamps)
      ? parsed.reloadTimestamps.filter(
          (n): n is number => typeof n === "number",
        )
      : [];
    return {
      pendingResume: Boolean(parsed.pendingResume),
      reloadTimestamps,
    };
  } catch {
    return { pendingResume: false, reloadTimestamps: [] };
  }
}

export function writeRecoveryStorage(state: RecoveryStorageState): void {
  try {
    window.sessionStorage.setItem(RECOVERY_STORAGE_KEY, JSON.stringify(state));
  } catch {}
}
