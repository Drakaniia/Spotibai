// Stale-while-revalidate cache for bottom-nav tabs (persisted) and detail pages (in-memory).

export const DEFAULT_TTL_MS = 15 * 60 * 1000;
const STORAGE_PREFIX = "spotibai.cache.";
const MAX_MEM_ENTRIES = 64;

interface CacheEntry<T> {
  data: T;
  updatedAt: number;
}

const mem = new Map<string, CacheEntry<unknown>>();

function storage(): Storage | null {
  return typeof localStorage !== "undefined" ? localStorage : null;
}

export function cacheGet<T>(
  key: string,
  opts: { persist?: boolean; ttlMs?: number; now?: number } = {},
): { data: T; stale: boolean } | null {
  const ttl = opts.ttlMs ?? DEFAULT_TTL_MS;
  const now = opts.now ?? Date.now();
  let entry = mem.get(key) as CacheEntry<T> | undefined;

  if (!entry && opts.persist) {
    try {
      const raw = storage()?.getItem(STORAGE_PREFIX + key);
      if (raw) {
        const parsed = JSON.parse(raw) as CacheEntry<T>;
        if (
          parsed &&
          typeof parsed.updatedAt === "number" &&
          "data" in parsed
        ) {
          entry = parsed;
          mem.set(key, parsed);
        }
      }
    } catch {
      // Ignore malformed or unavailable storage.
    }
  }

  if (!entry) return null;
  return { data: entry.data, stale: now - entry.updatedAt >= ttl };
}

export function cacheSet<T>(
  key: string,
  data: T,
  opts: { persist?: boolean; now?: number } = {},
): void {
  const entry: CacheEntry<T> = { data, updatedAt: opts.now ?? Date.now() };
  if (mem.size >= MAX_MEM_ENTRIES && !mem.has(key)) {
    const oldest = mem.keys().next().value;
    if (oldest !== undefined) mem.delete(oldest);
  }
  mem.set(key, entry);

  if (opts.persist) {
    try {
      storage()?.setItem(STORAGE_PREFIX + key, JSON.stringify(entry));
    } catch {
      // Ignore quota errors on large feeds.
    }
  }
}

export function cacheDelete(
  key: string,
  opts: { persist?: boolean } = {},
): void {
  mem.delete(key);
  if (opts.persist) {
    try {
      storage()?.removeItem(STORAGE_PREFIX + key);
    } catch {
      // Ignore unavailable storage.
    }
  }
}

export function clearMemoryCache(): void {
  mem.clear();
}
