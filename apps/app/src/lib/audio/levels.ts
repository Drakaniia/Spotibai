/**
 * Hit-driven 12-band spectrum analysis ported from OpenTune's AudioLevels.kt.
 * Turns un-tilted band dBFS levels and RMS loudness into smoothed macro-band
 * targets (low, mid, high) and song pace for the seek bar visualizer.
 */

export const BANDS = 12;

/** Thirteen edges (Hz) defining 12 log-spaced bands from 35 Hz to 16 kHz. */
export const EDGES = [
  35, 58, 97, 162, 270, 450, 750, 1250, 2080, 3470, 5780, 9630, 16000,
] as const;

const TILT_DB = Float64Array.from(
  { length: BANDS },
  (_, b) => 7.0 * Math.log10(EDGES[b + 1] / EDGES[1]),
);
const KNEE_DB = [
  6, 4, 3.5, 3.5, 2.5, 2.5, 2.5, 2.5, 2.5, 2.5, 2.5, 2.5,
] as const;
const MACRO_W = [
  [1, 1, 0.8, 0.6],
  [0.7, 1, 1, 0.9],
  [1, 0.9, 0.7, 0.5],
] as const;

const SILENCE_RMS = 0.00316;
const BAND_SILENCE_DB = -60;
const BAND_RELATIVE_DB = 55;
/** Lookback window for onset peaks: ~5 slices at 44.1 kHz / 1024 frames. */
const HIST_SEC = 0.12;
const HIST_SLOTS = 24;

export interface LevelsOutput {
  level: number;
  hit: number;
  low: number;
  mid: number;
  high: number;
  dance: number;
  tLow: number;
  tMid: number;
  tHigh: number;
  pace: number;
  /** Per-band 0..1 levels (onset-led). Reused buffer: valid until the next step(). */
  bands: Float32Array;
}

export function clamp01(x: number): number {
  return x <= 0 ? 0 : x >= 1 ? 1 : x;
}

/**
 * Steps a critically damped spring [x, v] toward `goal` over `dt` seconds.
 * Stiffness grades from `omegaMin` (settling) to `omegaMin + omegaSpan` (rising on a hit).
 */
export function stepSpring(
  xv: [number, number],
  goal: number,
  dt: number,
  omegaMin = 10,
  omegaSpan = 12,
): number {
  if (dt <= 0) return clamp01(xv[0]);
  const omega = omegaMin + omegaSpan * clamp01((goal - xv[0]) / 0.12);
  const a = xv[0] - goal;
  const b = xv[1] + omega * a;
  const e = Math.exp(-omega * dt);
  xv[0] = goal + (a + b * dt) * e;
  xv[1] = (b - omega * (a + b * dt)) * e;
  return clamp01(xv[0]);
}

export class LevelsAnalyzer {
  readonly #bandDb = new Float32Array(BANDS);
  readonly #bandN = new Float32Array(BANDS);
  readonly #floorDb = new Float32Array(BANDS);
  readonly #avgDb = new Float32Array(BANDS);
  readonly #avgInit = new Uint8Array(BANDS);
  readonly #onsetEnv = new Float32Array(BANDS);
  readonly #dbHist = new Float32Array(BANDS * HIST_SLOTS);
  readonly #histTs = new Float64Array(HIST_SLOTS);
  readonly #springX = new Float32Array(3);
  readonly #springV = new Float32Array(3);
  readonly #targetSm = new Float32Array(3);
  readonly #macroOut = new Float32Array(3);
  readonly #bandOut = new Float32Array(BANDS);
  #histSlot = 0;
  #histCount = 0;
  #timeSec = 0;
  #sens = 1;
  #paceSm = 0;

  constructor() {
    this.reset();
  }

  reset(): void {
    this.#floorDb.fill(-60);
    this.#avgDb.fill(0);
    this.#avgInit.fill(0);
    this.#onsetEnv.fill(0);
    this.#dbHist.fill(-100);
    this.#histTs.fill(0);
    this.#springX.fill(0);
    this.#springV.fill(0);
    this.#targetSm.fill(0);
    this.#macroOut.fill(0);
    this.#bandOut.fill(0);
    this.#histSlot = 0;
    this.#histCount = 0;
    this.#timeSec = 0;
    this.#sens = 1;
    this.#paceSm = 0;
  }

  /**
   * Advances the analyzer by one frame/slice of length `dtSec`.
   * `rawBandDb` holds 12 un-tilted band magnitudes in dBFS (0 dBFS = full-scale sine).
   */
  step(rawBandDb: ArrayLike<number>, rms: number, dtSec: number): LevelsOutput {
    const dt = Number.isFinite(dtSec)
      ? Math.min(0.1, Math.max(1e-4, dtSec))
      : 1 / 60;
    this.#timeSec += dt;

    let maxDb = -Infinity;
    for (let b = 0; b < BANDS; b++) {
      const raw = rawBandDb[b];
      const db = (Number.isFinite(raw) ? raw : -140) + TILT_DB[b];
      this.#bandDb[b] = db;
      if (db > maxDb) maxDb = db;
    }

    if (rms >= SILENCE_RMS) {
      const alpha = 1 - Math.exp(-dt / 2.5);
      for (let b = 0; b < BANDS; b++) {
        const db = this.#bandDb[b];
        if (db < BAND_SILENCE_DB) continue;
        this.#floorDb[b] =
          db < this.#floorDb[b]
            ? Math.max(db, -78)
            : Math.min(this.#floorDb[b] + 0.5 * dt, db);
        if (!this.#avgInit[b]) {
          this.#avgDb[b] = db;
          this.#avgInit[b] = 1;
        } else {
          this.#avgDb[b] += (db - this.#avgDb[b]) * alpha;
        }
      }
    }

    const onsetDecay = Math.exp(-dt / 0.09);
    for (let b = 0; b < BANDS; b++) {
      const db = this.#bandDb[b];
      const silent = db < BAND_SILENCE_DB || db < maxDb - BAND_RELATIVE_DB;
      this.#bandN[b] =
        silent || !this.#avgInit[b]
          ? 0
          : clamp01(0.5 + (db - this.#avgDb[b]) / 13);

      let ref = -100;
      const rowOffset = b * HIST_SLOTS;
      for (let h = 0; h < this.#histCount; h++) {
        if (this.#timeSec - this.#histTs[h] <= HIST_SEC) {
          const v = this.#dbHist[rowOffset + h];
          if (v > ref) ref = v;
        }
      }

      const knee = KNEE_DB[b];
      const span = b === 0 ? 9 : 7.5;
      let raw = clamp01((db - ref - knee) / span);
      if (silent || db < this.#floorDb[b] + 3) raw = 0;
      const decayed = this.#onsetEnv[b] * onsetDecay;
      this.#onsetEnv[b] = raw > decayed ? raw : decayed;
      this.#dbHist[rowOffset + this.#histSlot] = db;
    }

    this.#histTs[this.#histSlot] = this.#timeSec;
    this.#histSlot = (this.#histSlot + 1) % HIST_SLOTS;
    if (this.#histCount < HIST_SLOTS) this.#histCount++;

    let hit = 0;
    for (let b = 0; b < BANDS; b++) {
      if (this.#onsetEnv[b] > hit) hit = this.#onsetEnv[b];
    }
    this.#paceSm += (hit - this.#paceSm) * (1 - Math.exp(-dt / 2.5));
    const pace = clamp01(this.#paceSm / 0.3);

    const riseAlpha = 1 - Math.exp(-dt / 0.02);
    const fallAlpha = 1 - Math.exp(-dt / 0.06);
    for (let g = 0; g < 3; g++) {
      const base = g * 4;
      let mx = 0;
      let vsum = 0;
      let wsum = 0;
      let omx = 0;
      for (let i = 0; i < 4; i++) {
        const b = base + i;
        const w = MACRO_W[g][i];
        if (this.#bandN[b] > mx) mx = this.#bandN[b];
        vsum += this.#bandN[b] * w;
        wsum += w;
        if (this.#onsetEnv[b] > omx) omx = this.#onsetEnv[b];
      }
      const target = clamp01(
        0.88 * omx + 0.09 * (0.75 * mx + 0.25 * (vsum / wsum)),
      );
      const sm = this.#targetSm[g];
      this.#targetSm[g] =
        sm + (target - sm) * (target > sm ? riseAlpha : fallAlpha);
      const goal = this.#targetSm[g];

      const xv: [number, number] = [this.#springX[g], this.#springV[g]];
      this.#macroOut[g] = stepSpring(xv, goal, dt, 16, 26);
      this.#springX[g] = xv[0];
      this.#springV[g] = xv[1];
    }

    if (Math.max(this.#macroOut[0], this.#macroOut[1], this.#macroOut[2]) > 1) {
      this.#sens *= 0.98;
    } else if (rms >= SILENCE_RMS) {
      this.#sens = Math.min(4, Math.max(0.25, this.#sens * 1.001));
    }

    const low = clamp01(this.#macroOut[0] * this.#sens);
    const mid = clamp01(this.#macroOut[1] * this.#sens);
    const high = clamp01(this.#macroOut[2] * this.#sens);
    for (let b = 0; b < BANDS; b++) {
      // Onsets drive the peaks; the loudness term keeps sustained bands from collapsing to zero.
      this.#bandOut[b] = clamp01(
        0.85 * this.#onsetEnv[b] + 0.35 * this.#bandN[b],
      );
    }

    return {
      level: rms,
      hit,
      low,
      mid,
      high,
      dance: Math.max(low, mid, high),
      tLow: this.#targetSm[0],
      tMid: this.#targetSm[1],
      tHigh: this.#targetSm[2],
      pace,
      bands: this.#bandOut,
    };
  }
}
