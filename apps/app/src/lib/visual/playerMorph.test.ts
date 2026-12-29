import { describe, expect, it } from "vitest";
import {
  forgetArtworkLoaded,
  isArtworkLoaded,
  markArtworkLoaded,
} from "./artwork";
import { coverFlipKeyframes } from "./playerMorph";

describe("coverFlipKeyframes", () => {
  it("compensates border radius when shrinking from full cover to upper-left header", () => {
    const from = { left: 35, top: 110, width: 320, height: 320 };
    const to = { left: 24, top: 14, width: 60, height: 60 };
    const frames = coverFlipKeyframes(from, to, 28, 12, 1);

    expect(frames).toHaveLength(3);
    const startRadius = Number.parseFloat(String(frames[0]!.borderRadius));
    // Visual corner radius at t=0: startRadius * (320 / 60) ~= 28px.
    expect(startRadius * (320 / 60)).toBeCloseTo(28, 1);
    expect(frames[2]!.transform).toBe("none");
    expect(frames[2]!.borderRadius).toBe("12px");
  });

  it("compensates paused CSS scale when expanding from header back to cover", () => {
    const from = { left: 24, top: 14, width: 60, height: 60 };
    const k = 0.92;
    const to = { left: 48, top: 120, width: 320 * k, height: 320 * k };
    const frames = coverFlipKeyframes(from, to, 12, 28, k);

    const startRadius = Number.parseFloat(String(frames[0]!.borderRadius));
    const visualScale = (from.width / to.width) * k;
    expect(startRadius * visualScale).toBeCloseTo(12, 1);
    expect(frames[2]!.transform).toBe("none");
    expect(frames[2]!.borderRadius).toBe("28px");
  });
});

describe("artwork loaded cache", () => {
  it("tracks and forgets loaded URLs safely", () => {
    const url = "https://lh3.googleusercontent.com/test-cover=w120-h120-l90-rj";
    forgetArtworkLoaded(url);
    expect(isArtworkLoaded(url)).toBe(false);
    expect(isArtworkLoaded(null)).toBe(false);

    markArtworkLoaded(url);
    expect(isArtworkLoaded(url)).toBe(true);

    forgetArtworkLoaded(url);
    expect(isArtworkLoaded(url)).toBe(false);
  });
});
