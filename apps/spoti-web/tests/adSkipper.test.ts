import assert from "node:assert/strict";
import test from "node:test";
import {
  canTriggerReload,
  decideWatchdogAction,
  DEFAULT_AD_RELOAD_MS,
  LAST_AD_RELOAD_MS,
  parseAdBreakMeta,
  pruneReloadTimestamps,
  reloadThresholdFor,
} from "../src/lockdown/adSkipper.ts";

test("parseAdBreakMeta parses multi-ad break counter and countdown", () => {
  const lastAd = parseAdBreakMeta(
    "Your music will continue after the break Spotify Advertisement • 3 of 3 28s left in the break",
  );
  assert.deepEqual(lastAd, {
    index: 3,
    total: 3,
    isLastAd: true,
    remainingSec: 28,
  });

  const firstAd = parseAdBreakMeta(
    "Advertisement · 1 of 3 58s left in the break",
  );
  assert.deepEqual(firstAd, {
    index: 1,
    total: 3,
    isLastAd: false,
    remainingSec: 58,
  });

  assert.equal(parseAdBreakMeta("Liked Songs • 656 songs"), null);
});

test("reloadThresholdFor triggers faster on the last ad", () => {
  assert.equal(
    reloadThresholdFor({
      index: 3,
      total: 3,
      isLastAd: true,
      remainingSec: 28,
    }),
    LAST_AD_RELOAD_MS,
  );
  assert.equal(
    reloadThresholdFor({
      index: 1,
      total: 3,
      isLastAd: false,
      remainingSec: 58,
    }),
    DEFAULT_AD_RELOAD_MS,
  );
  assert.equal(reloadThresholdFor(null), DEFAULT_AD_RELOAD_MS);
});

test("canTriggerReload enforces 2 reloads per 60s loop guard and online check", () => {
  const t0 = 1_000_000;
  assert.equal(canTriggerReload([], t0, true), true);
  assert.equal(canTriggerReload([t0 - 5_000], t0, true), true);
  assert.equal(canTriggerReload([t0 - 15_000, t0 - 5_000], t0, true), false);
  // Once the oldest reload ages past 60s, recovery is permitted again.
  assert.equal(canTriggerReload([t0 - 65_000, t0 - 5_000], t0, true), true);
  assert.deepEqual(pruneReloadTimestamps([t0 - 65_000, t0 - 5_000], t0), [
    t0 - 5_000,
  ]);
  // Never reload when offline.
  assert.equal(canTriggerReload([], t0, false), false);
});

test("decideWatchdogAction progresses through soft recovery without starvation and reloads fast on last ad", () => {
  const lastAdMeta = { index: 3, total: 3, isLastAd: true, remainingSec: 28 };
  const firstAdMeta = { index: 1, total: 3, isLastAd: false, remainingSec: 58 };

  // Below 700ms: let ad load/play naturally without clobbering.
  assert.equal(
    decideWatchdogAction({
      stuckMs: 400,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 0,
      msSinceLastPlay: Infinity,
      endedAttempts: 0,
      msSinceLastEnded: Infinity,
      swappedForCurrentAd: false,
      hasStalledNonNoopMedia: true,
      canReload: true,
    }),
    "none",
  );

  // At 700ms with stalled non-noop media: swap to noop MP3 once.
  assert.equal(
    decideWatchdogAction({
      stuckMs: 700,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 0,
      msSinceLastPlay: Infinity,
      endedAttempts: 0,
      msSinceLastEnded: Infinity,
      swappedForCurrentAd: false,
      hasStalledNonNoopMedia: true,
      canReload: true,
    }),
    "swap-noop",
  );

  // At 800ms paused: click Play.
  assert.equal(
    decideWatchdogAction({
      stuckMs: 850,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 0,
      msSinceLastPlay: Infinity,
      endedAttempts: 0,
      msSinceLastEnded: Infinity,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: true,
    }),
    "click-play",
  );

  // After 2 failed Play clicks (even while still paused): does NOT starve ended recovery.
  assert.equal(
    decideWatchdogAction({
      stuckMs: 1_800,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 2,
      msSinceLastPlay: 1_000,
      endedAttempts: 0,
      msSinceLastEnded: Infinity,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: true,
    }),
    "dispatch-ended",
  );

  // At 2.5s on the last ad (3 of 3): triggers reload immediately.
  assert.equal(
    decideWatchdogAction({
      stuckMs: LAST_AD_RELOAD_MS,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 2,
      msSinceLastPlay: 1_200,
      endedAttempts: 1,
      msSinceLastEnded: 900,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: true,
    }),
    "reload",
  );

  // At 2.5s on ad 1 of 3: waits until DEFAULT_AD_RELOAD_MS instead of premature reload.
  assert.notEqual(
    decideWatchdogAction({
      stuckMs: LAST_AD_RELOAD_MS,
      meta: firstAdMeta,
      playButtonPaused: true,
      playAttempts: 2,
      msSinceLastPlay: 1_200,
      endedAttempts: 2,
      msSinceLastEnded: 900,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: true,
    }),
    "reload",
  );
  assert.equal(
    decideWatchdogAction({
      stuckMs: DEFAULT_AD_RELOAD_MS,
      meta: firstAdMeta,
      playButtonPaused: true,
      playAttempts: 2,
      msSinceLastPlay: 1_200,
      endedAttempts: 2,
      msSinceLastEnded: 900,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: true,
    }),
    "reload",
  );

  // Loop guard active (canReload: false): never reloads.
  assert.equal(
    decideWatchdogAction({
      stuckMs: DEFAULT_AD_RELOAD_MS + 5_000,
      meta: lastAdMeta,
      playButtonPaused: true,
      playAttempts: 2,
      msSinceLastPlay: 5_000,
      endedAttempts: 2,
      msSinceLastEnded: 5_000,
      swappedForCurrentAd: true,
      hasStalledNonNoopMedia: false,
      canReload: false,
    }),
    "none",
  );
});
