import { describe, expect, it } from "vitest";
import {
  extractArtworkTheme,
  shapeBackdropRgb,
  vibrantAccent,
} from "$lib/visual/artworkColor";
import { activeLineIndex, LyricClock, wordProgress } from "./clock";
import type { LyricLine } from "$lib/ipc";

describe("LyricClock", () => {
  it("advances smoothly without jumping backwards on minor jitter", () => {
    const clock = new LyricClock(0, true);
    expect(clock.frame(1000, 10_000, 1000, 0)).toBe(10_000);
    // 500ms later, native report is slightly behind by 80ms — clock slows rather than reversing.
    const t1 = clock.frame(1500, 10_420, 1500, 0);
    expect(t1).toBeGreaterThanOrEqual(10_000);
    // Announced seek discontinuity jumps immediately when beyond glide threshold.
    const t2 = clock.frame(1600, 45_000, 1600, 1);
    expect(t2).toBe(45_000);
  });

  it("holds position when paused", () => {
    const clock = new LyricClock(0, true);
    clock.hold(12_345, 2000);
    expect(clock.displayedMs).toBe(12_345);
  });
});

describe("activeLineIndex & wordProgress", () => {
  const lines: LyricLine[] = [
    {
      timeMs: 0,
      text: "",
      words: [],
      sungUntilMs: null,
      background: null,
      alignment: "start",
    },
    {
      timeMs: 5000,
      text: "Hello world",
      words: [
        { startMs: 5000, endMs: 5500, text: "Hello" },
        { startMs: 5500, endMs: 6500, text: "world" },
      ],
      sungUntilMs: 6500,
      background: null,
      alignment: "start",
    },
    {
      timeMs: 9000,
      text: "Second line",
      words: [],
      sungUntilMs: null,
      background: null,
      alignment: "end",
    },
  ];

  it("selects active line with small lookahead and computes word fill", () => {
    expect(activeLineIndex(lines, 100)).toBe(0);
    expect(activeLineIndex(lines, 4900)).toBe(1);
    expect(activeLineIndex(lines, 9500)).toBe(2);

    const w = lines[1]!.words[0]!;
    expect(wordProgress(w, 4900)).toBe(0);
    expect(wordProgress(w, 5250)).toBeCloseTo(0.5, 2);
    expect(wordProgress(w, 6000)).toBe(1);
  });
});

describe("artworkColor", () => {
  it("caps backdrop brightness for WCAG AA contrast and extracts vivid hue", () => {
    const [r, g, b] = shapeBackdropRgb([255, 255, 255]);
    const lum = (0.2126 * r + 0.7152 * g + 0.0722 * b) / 255;
    expect(lum).toBeLessThanOrEqual(0.25);

    // Solid warm red 4x4 RGBA block.
    const pixels = new Uint8ClampedArray(4 * 4 * 4);
    for (let i = 0; i < pixels.length; i += 4) {
      pixels[i] = 210;
      pixels[i + 1] = 40;
      pixels[i + 2] = 35;
      pixels[i + 3] = 255;
    }
    expect(vibrantAccent(pixels)).toMatch(/^hsl\(/);
    const theme = extractArtworkTheme(pixels, 4);
    expect(theme.backdrop).toContain("radial-gradient");
    expect(theme.miniGlow).toContain("radial-gradient");
  });
});
