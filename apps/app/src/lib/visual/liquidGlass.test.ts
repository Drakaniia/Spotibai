import { afterEach, expect, it, vi } from "vitest";
import { displacementPixels, liquidGlass } from "./liquidGlass";

const at = (data: Uint8ClampedArray, width: number, x: number, y: number) => {
  const i = (y * width + x) * 4;
  return [data[i]!, data[i + 1]!];
};

it("leaves the middle of the glass still", () => {
  const data = displacementPixels(200, 60, 30, 20);
  expect(at(data, 200, 100, 30)).toEqual([128, 128]);
});

it("pulls the backdrop inward at each edge, most at the rim", () => {
  const width = 200;
  const data = displacementPixels(width, 60, 30, 20);
  // Left and right ends: sampling moves toward the centre across; top and bottom: down and up.
  expect(at(data, width, 0, 30)[0]).toBeGreaterThan(210);
  expect(at(data, width, 199, 30)[0]).toBeLessThan(46);
  expect(at(data, width, 100, 0)[1]).toBeGreaterThan(200);
  expect(at(data, width, 100, 59)[1]).toBeLessThan(56);
  // Further in, the bend is gentler.
  expect(at(data, width, 100, 8)[1]).toBeLessThan(at(data, width, 100, 1)[1]!);
  expect(at(data, width, 100, 8)[1]).toBeGreaterThan(128);
});

it("bends corners along their diagonal", () => {
  const data = displacementPixels(100, 100, 30, 20);
  const [x, y] = at(data, 100, 3, 3);
  expect(x).toBeGreaterThan(150);
  expect(y).toBeGreaterThan(150);
  expect(Math.abs(x! - y!)).toBeLessThan(3);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

it("keeps data-liquid active during resize transitions and caches filters across collapse/expand", () => {
  let resizeCb: (() => void) | null = null;
  let canvasCount = 0;
  const fakeSvgNode = () => {
    const attrs = new Map<string, string>();
    return {
      isConnected: true,
      style: { setProperty: () => {}, removeProperty: () => {} },
      setAttribute: (k: string, v: string) => attrs.set(k, v),
      getAttribute: (k: string) => attrs.get(k),
      append: () => {},
      remove: () => {},
    };
  };
  vi.stubGlobal("navigator", {
    userAgentData: { brands: [{ brand: "Chromium" }] },
  });
  vi.stubGlobal(
    "ImageData",
    class {
      constructor(
        public data: Uint8ClampedArray,
        public width: number,
        public height: number,
      ) {}
    },
  );
  vi.stubGlobal("getComputedStyle", () => ({ borderTopLeftRadius: "32px" }));
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(cb: () => void) {
        resizeCb = cb;
      }
      observe() {}
      disconnect() {}
    },
  );
  vi.stubGlobal("document", {
    body: { append: () => {} },
    createElementNS: () => fakeSvgNode(),
    createElement: () => {
      canvasCount++;
      return {
        width: 0,
        height: 0,
        getContext: () => ({ putImageData: () => {} }),
        toDataURL: () => "data:,",
      };
    },
  });

  let width = 280;
  let height = 64;
  const props = new Map<string, string>();
  const node = Object.defineProperties(new EventTarget(), {
    dataset: { value: {} as DOMStringMap, enumerable: true },
    style: {
      value: {
        setProperty: (k: string, v: string) => props.set(k, v),
        removeProperty: (k: string) => props.delete(k),
      },
      enumerable: true,
    },
    offsetWidth: { get: () => width, enumerable: true },
    offsetHeight: { get: () => height, enumerable: true },
  }) as unknown as HTMLElement;

  const action = liquidGlass(node, {
    enabled: true,
    bezel: 20,
    depth: 20,
    resizeDelay: 350,
  });
  const expandedFilter = props.get("--liquid-filter");
  expect(node.dataset.liquid).toBe("");
  expect(expandedFilter).toBeTruthy();

  // Mid-collapse resize must not drop data-liquid.
  width = 150;
  height = 60;
  resizeCb!();
  expect(node.dataset.liquid).toBe("");

  // Settling at collapsed size swaps to a new filter on transitionend.
  width = 56;
  height = 56;
  node.dispatchEvent(
    Object.assign(new Event("transitionend"), { propertyName: "width" }),
  );
  const collapsedFilter = props.get("--liquid-filter");
  expect(collapsedFilter).not.toBe(expandedFilter);
  expect(node.dataset.liquid).toBe("");

  // Expanding back reuses the cached expanded filter without rebuilding canvas.
  const buildsBeforeExpand = canvasCount;
  width = 280;
  height = 64;
  node.dispatchEvent(
    Object.assign(new Event("transitionend"), { propertyName: "width" }),
  );
  expect(props.get("--liquid-filter")).toBe(expandedFilter);
  expect(canvasCount).toBe(buildsBeforeExpand);

  action.destroy();
});
