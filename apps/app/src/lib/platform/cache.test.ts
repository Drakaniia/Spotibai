import { beforeEach, describe, expect, it } from "vitest";
import { cacheDelete, cacheGet, cacheSet, clearMemoryCache } from "./cache";

describe("SWR cache", () => {
  beforeEach(() => {
    clearMemoryCache();
    if (typeof localStorage !== "undefined") localStorage.clear();
  });

  it("returns fresh within TTL and stale after TTL", () => {
    cacheSet("explore", { ok: true }, { now: 1_000 });
    expect(cacheGet("explore", { ttlMs: 5_000, now: 3_000 })).toEqual({
      data: { ok: true },
      stale: false,
    });
    expect(cacheGet("explore", { ttlMs: 5_000, now: 6_000 })).toEqual({
      data: { ok: true },
      stale: true,
    });
  });

  it("persists and invalidates persisted keys when localStorage exists", () => {
    const store = new Map<string, string>();
    Object.defineProperty(globalThis, "localStorage", {
      configurable: true,
      value: {
        getItem: (k: string) => store.get(k) ?? null,
        setItem: (k: string, v: string) => store.set(k, v),
        removeItem: (k: string) => store.delete(k),
        clear: () => store.clear(),
      },
    });

    cacheSet("home:feed", { shelves: [1, 2] }, { persist: true, now: 100 });
    clearMemoryCache();

    expect(
      cacheGet("home:feed", { persist: true, ttlMs: 1_000, now: 500 }),
    ).toEqual({
      data: { shelves: [1, 2] },
      stale: false,
    });

    cacheDelete("home:feed", { persist: true });
    expect(cacheGet("home:feed", { persist: true, now: 500 })).toBeNull();
  });
});
