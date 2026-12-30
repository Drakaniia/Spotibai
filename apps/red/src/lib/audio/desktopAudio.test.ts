import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn(
  (_cmd: string, _args?: { event?: Record<string, unknown> }) =>
    Promise.resolve(),
);
let cmdListener: ((ev: { payload: Record<string, unknown> }) => void) | null =
  null;

vi.mock("@tauri-apps/api/core", () => ({ invoke: invokeMock }));
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(
    async (
      _name: string,
      cb: (ev: { payload: Record<string, unknown> }) => void,
    ) => {
      cmdListener = cb;
      return () => {};
    },
  ),
}));
vi.mock("$lib/state/audioOutput.svelte", () => ({
  audioOutput: { register: vi.fn() },
}));
vi.mock("$lib/state/sleepTimer.svelte", () => ({
  sleepTimer: { consumeEndOfSong: () => false },
}));

class FakeAudio {
  preload = "";
  crossOrigin: string | null = null;
  src = "";
  paused = true;
  ended = false;
  currentTime = 0;
  duration = 120;
  readyState = 0;
  error: { code: number; message: string } | null = null;
  volume = 1;
  muted = false;
  listeners = new Map<string, Array<() => void>>();
  playImpl: () => Promise<void> = () => Promise.resolve();

  addEventListener(type: string, cb: () => void) {
    const list = this.listeners.get(type) ?? [];
    list.push(cb);
    this.listeners.set(type, list);
  }
  emit(type: string) {
    for (const cb of this.listeners.get(type) ?? []) cb();
  }
  load() {}
  pause() {
    this.paused = true;
  }
  removeAttribute(name: string) {
    if (name === "src") this.src = "";
  }
  play() {
    this.paused = false;
    return this.playImpl();
  }
}

describe("desktopAudio error and AbortError handling", () => {
  let audio: FakeAudio;
  let pair: FakeAudio[];

  beforeEach(async () => {
    vi.resetModules();
    invokeMock.mockClear();
    cmdListener = null;
    pair = [];
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    vi.stubGlobal("Audio", function () {
      const el = new FakeAudio();
      pair.push(el);
      return el;
    });
    const { startDesktopAudio } = await import("./desktopAudio");
    await startDesktopAudio();
    audio = pair[0];
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  const reportedErrors = () =>
    invokeMock.mock.calls
      .map((c) => c[1]?.event)
      .filter((e) => e?.type === "error");

  it("ignores AbortError when play() is interrupted by pause or stop", async () => {
    audio.playImpl = () =>
      Promise.reject(
        Object.assign(new Error("interrupted by pause"), {
          name: "AbortError",
        }),
      );
    cmdListener!({
      payload: {
        type: "load",
        url: "http://127.0.0.1:9999/stream/1",
        videoId: "v1",
      },
    });
    cmdListener!({ payload: { type: "stop" } });
    await Promise.resolve();
    await Promise.resolve();

    expect(reportedErrors()).toEqual([]);
  });

  it("falls back once to non-CORS playback when loopback CORS fails", async () => {
    let attempts = 0;
    audio.playImpl = () => {
      attempts++;
      return attempts === 1
        ? Promise.reject(new Error("NotSupportedError"))
        : Promise.resolve();
    };
    cmdListener!({
      payload: {
        type: "load",
        url: "http://127.0.0.1:9999/stream/1",
        videoId: "v1",
      },
    });
    expect(audio.crossOrigin).toBe("anonymous");

    audio.error = { code: 4, message: "CORS failed" };
    audio.emit("error");
    await Promise.resolve();
    await Promise.resolve();

    expect(audio.crossOrigin).toBeNull();
    expect(attempts).toBe(2);
    expect(reportedErrors()).toEqual([]);
  });

  it("does not double-report PLAY_REJECTED after an HTMLAudio error", async () => {
    audio.playImpl = () => Promise.reject(new Error("NotSupportedError"));
    cmdListener!({
      payload: {
        type: "load",
        url: "https://example.com/a.mp3",
        videoId: "v1",
      },
    });
    audio.error = { code: 4, message: "bad source" };
    audio.emit("error");
    await Promise.resolve();
    await Promise.resolve();

    expect(reportedErrors()).toEqual([
      {
        type: "error",
        videoId: "v1",
        code: "HTML_AUDIO_4",
        message: "bad source",
      },
    ]);
  });

  it("crossfades into the other element and ignores the old one", async () => {
    vi.useFakeTimers();
    cmdListener!({ payload: { type: "setVolume", volume: 1, muted: false } });
    cmdListener!({
      payload: { type: "load", url: "https://example.com/a.mp3", videoId: "a" },
    });
    audio.currentTime = 116;
    cmdListener!({
      payload: {
        type: "load",
        url: "https://example.com/b.mp3",
        videoId: "b",
        crossfadeMs: 4000,
      },
    });
    const [old, next] = pair;
    expect(next.src).toBe("https://example.com/b.mp3");
    expect(next.paused).toBe(false);
    expect(next.volume).toBe(0);

    vi.advanceTimersByTime(2000);
    expect(old.volume).toBeGreaterThan(0);
    expect(next.volume).toBeGreaterThan(0);

    invokeMock.mockClear();
    old.emit("ended");
    expect(invokeMock).not.toHaveBeenCalled();

    vi.advanceTimersByTime(2500);
    expect(old.src).toBe("");
    expect(old.paused).toBe(true);
    expect(next.volume).toBe(1);
    vi.useRealTimers();
  });
});
