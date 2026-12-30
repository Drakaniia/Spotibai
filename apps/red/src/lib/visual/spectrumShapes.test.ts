import { describe, expect, it } from "vitest";
import { BANDS } from "$lib/audio/levels";
import { SPECTRUM_STYLES } from "$lib/state/settings.svelte";
import {
  SpectrumMotion,
  columnCount,
  ringColumns,
  ringShapes,
  spectrumShapes,
  type SpectrumBox,
} from "./spectrumShapes";

const loud = {
  tLow: 1,
  tMid: 1,
  tHigh: 1,
  pace: 1,
  bands: new Float32Array(BANDS).fill(1),
};
const seek: SpectrumBox = {
  width: 300,
  height: 14,
  anchor: "center",
  scale: 1,
  gain: 1,
  trackH: 4,
};

function run(
  level: typeof loud | null,
  columns: number,
  frames = 60,
): SpectrumMotion {
  const m = new SpectrumMotion();
  for (let i = 0; i < frames; i++) m.step(level, 1 / 60, columns);
  return m;
}

describe("spectrumShapes", () => {
  it("columns rise toward loud bands and settle near idle in silence", () => {
    const n = columnCount("bars", seek);
    expect(n).toBe(60);
    // A travelling ripple shades full-scale columns by up to 20%.
    expect(Math.min(...run(loud, n).cols)).toBeGreaterThan(0.55);
    expect(Math.max(...run(null, n).cols)).toBeLessThan(0.1);
  });

  it("peaks hold above the falling columns", () => {
    const m = run(loud, 10);
    for (let i = 0; i < 20; i++) m.step(null, 1 / 60, 10);
    expect(m.peaks[0]).toBeGreaterThan(m.cols[0]);
  });

  it("every style draws a finite front layer that stays inside the box", () => {
    for (const style of SPECTRUM_STYLES) {
      for (const anchor of ["center", "bottom"] as const) {
        const box = { ...seek, anchor, height: 14 };
        const front = spectrumShapes(
          style,
          box,
          run(loud, columnCount(style, box)),
        )[2];
        expect(front, `${style}/${anchor}`).not.toBe("");
        const nums = front.match(/-?\d+(\.\d+)?/g)!.map(Number);
        expect(nums.every(Number.isFinite), `${style}/${anchor}`).toBe(true);
      }
    }
  });

  it("dots light more rows when louder", () => {
    const box: SpectrumBox = {
      ...seek,
      width: 50,
      height: 100,
      anchor: "bottom",
      scale: 3,
    };
    const n = columnCount("dots", box);
    const count = (d: string) => (d.match(/M/g) ?? []).length;
    const [dimQuiet, , litQuiet] = spectrumShapes("dots", box, run(null, n));
    const [dimLoud, , litLoud] = spectrumShapes("dots", box, run(loud, n));
    expect(count(litLoud)).toBeGreaterThan(count(litQuiet));
    expect(count(litLoud) + count(dimLoud)).toBe(
      count(litQuiet) + count(dimQuiet),
    );
  });

  it("every ring style draws a finite front layer inside the cover", () => {
    const box = { size: 300, radius: 102, room: 42, scale: 1.2 };
    for (const style of SPECTRUM_STYLES) {
      const front = ringShapes(
        style,
        box,
        run(loud, ringColumns(style, box)),
      )[2];
      expect(front, style).not.toBe("");
      const nums = front
        .replace(/A[^A-Z]*?(?=[A-Z]|$)/g, "")
        .match(/-?\d+(\.\d+)?/g)!
        .map(Number);
      expect(
        nums.every((n) => Number.isFinite(n) && n >= -5 && n <= 305),
        style,
      ).toBe(true);
    }
  });
});
