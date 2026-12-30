import { describe, expect, it } from "vitest";
import { BANDS, LevelsAnalyzer, stepSpring, type LevelsOutput } from "./levels";

function makeBands(baseDb = -120): Float32Array {
  const arr = new Float32Array(BANDS);
  arr.fill(baseDb);
  return arr;
}

function runSteps(
  analyzer: LevelsAnalyzer,
  steps: number,
  dt: number,
  bands: ArrayLike<number>,
  rms: number,
): LevelsOutput[] {
  const out: LevelsOutput[] = [];
  for (let i = 0; i < steps; i++) {
    out.push(analyzer.step(bands, rms, dt));
  }
  return out;
}

describe("LevelsAnalyzer", () => {
  it("returns zero on silence", () => {
    const a = new LevelsAnalyzer();
    const res = runSteps(a, 10, 1 / 60, makeBands(-120), 0);
    const last = res[res.length - 1]!;
    expect(last.tLow).toBe(0);
    expect(last.tMid).toBe(0);
    expect(last.tHigh).toBe(0);
    expect(last.pace).toBe(0);
  });

  it("lifts tLow above 0.5 within ~60 ms on a +15 dB low-band jump while tMid stays low", () => {
    const a = new LevelsAnalyzer();
    const quiet = makeBands(-30);
    runSteps(a, 30, 1 / 60, quiet, 0.05);

    const kick = makeBands(-30);
    kick[0] = -15;
    kick[1] = -15;
    const hitSteps = runSteps(a, 4, 1 / 60, kick, 0.5); // ~67 ms
    const peakLow = Math.max(...hitSteps.map((s) => s.tLow));
    const maxMid = Math.max(...hitSteps.map((s) => s.tMid));
    expect(peakLow).toBeGreaterThan(0.5);
    expect(maxMid).toBeLessThan(0.2);
  });

  it("settles steady loud sound instead of pinning the top", () => {
    const a = new LevelsAnalyzer();
    const steady = makeBands(-40);
    steady[3] = -10;
    const attack = runSteps(a, 4, 0.023, steady, 0.5);
    const attackPeak = Math.max(...attack.map((s) => s.tLow));
    const settled = runSteps(a, 90, 0.023, steady, 0.5);
    const tail = settled[settled.length - 1]!;
    expect(attackPeak).toBeGreaterThan(0.4);
    expect(tail.tLow).toBeLessThan(0.2);
    expect(tail.hit).toBeLessThan(0.15);
  });

  it("produces close results for 16 ms and 23 ms step sizes", () => {
    const runAtDt = (dt: number) => {
      const a = new LevelsAnalyzer();
      const quiet = makeBands(-35);
      runSteps(a, Math.round(0.6 / dt), dt, quiet, 0.04);
      const hit = makeBands(-35);
      hit[5] = -14;
      const frames = runSteps(a, Math.round(0.06 / dt), dt, hit, 0.4);
      return Math.max(...frames.map((f) => f.tMid));
    };
    const at16 = runAtDt(1 / 60);
    const at23 = runAtDt(1024 / 44100);
    expect(at16).toBeGreaterThan(0.5);
    expect(at23).toBeGreaterThan(0.5);
    expect(Math.abs(at16 - at23)).toBeLessThan(0.15);
  });

  it("steps critically damped spring smoothly without overshoot", () => {
    const xv: [number, number] = [0, 0];
    for (let i = 0; i < 30; i++) {
      const x = stepSpring(xv, 1, 1 / 60);
      expect(x).toBeGreaterThanOrEqual(0);
      expect(x).toBeLessThanOrEqual(1);
    }
    expect(xv[0]).toBeGreaterThan(0.8);
  });
});
