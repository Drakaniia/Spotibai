import { afterEach, describe, expect, it, vi } from "vitest";

const mockAudio = {
  paused: false,
  muted: false,
  volume: 0.1,
  readyState: 4,
  currentSrc: "http://127.0.0.1:4321/stream/1",
  src: "http://127.0.0.1:4321/stream/1",
  captureStream: vi.fn(),
};

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("./desktopAudio", () => ({ getDesktopAudioElement: () => mockAudio }));

describe("desktop spectrum tap", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("pulls analysers through a silent destination gain, compensates volume, and reconnects on src change", async () => {
    const connections: Array<[unknown, unknown]> = [];
    const disconnects = vi.fn();
    let lowDb = -50;
    let rmsSample = 0.005;

    class FakeAnalyser {
      fftSize = 1024;
      smoothingTimeConstant = 0;
      get frequencyBinCount() {
        return this.fftSize / 2;
      }
      connect(dest: unknown) {
        connections.push([this, dest]);
      }
      getFloatFrequencyData(out: Float32Array) {
        out.fill(-120);
        for (let i = 1; i <= 10; i++) out[i] = lowDb;
      }
      getFloatTimeDomainData(out: Float32Array) {
        out.fill(rmsSample);
      }
    }

    const gainNode = {
      gain: { value: 1 },
      connect: vi.fn((dest: unknown) => connections.push([gainNode, dest])),
    };
    const destination = { id: "dest" };

    class FakeAudioContext {
      state: AudioContextState = "running";
      sampleRate = 48000;
      destination = destination;
      createAnalyser = () => new FakeAnalyser();
      createGain = () => gainNode;
      createMediaStreamSource = vi.fn(() => ({
        connect: vi.fn((dest: unknown) => connections.push(["src", dest])),
        disconnect: disconnects,
      }));
      resume = vi.fn(async () => {});
    }

    mockAudio.captureStream.mockImplementation(() => ({
      getAudioTracks: () => [{ readyState: "live" }],
    }));

    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
    vi.stubGlobal("navigator", {
      userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
    });
    vi.stubGlobal("AudioContext", FakeAudioContext);

    const { holdSpectrum, readSpectrum } = await import("./spectrum");
    const release = holdSpectrum();

    try {
      // Prime baseline at low volume (0.1 -> -20 dB attenuation)
      let now = 100;
      for (let i = 0; i < 15; i++) {
        readSpectrum(i * 0.025, true, now, 1);
        now += 25;
      }

      // Jump low band by +20 dB at volume = 0.1 (raw rmsSample = 0.005 would be borderline without compensation)
      lowDb = -30;
      rmsSample = 0.02;
      let peakLow = 0;
      for (let i = 0; i < 4; i++) {
        const out = readSpectrum(1 + i * 0.025, true, now, 1);
        now += 25;
        if (out && out.tLow > peakLow) peakLow = out.tLow;
      }

      expect(gainNode.gain.value).toBe(0);
      expect(
        connections.some(
          ([from, to]) => from === gainNode && to === destination,
        ),
      ).toBe(true);
      expect(peakLow).toBeGreaterThan(0.4);
      expect(mockAudio.captureStream).toHaveBeenCalledTimes(1);

      // Switching tracks must disconnect the stale stream and re-capture
      mockAudio.currentSrc = "http://127.0.0.1:4321/stream/2";
      mockAudio.src = mockAudio.currentSrc;
      readSpectrum(0, true, now, 2);
      expect(disconnects).toHaveBeenCalledTimes(1);
      expect(mockAudio.captureStream).toHaveBeenCalledTimes(2);
    } finally {
      release();
    }
  });
});
