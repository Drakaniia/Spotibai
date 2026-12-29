import { invoke } from "@tauri-apps/api/core";
import { settings } from "$lib/state/settings.svelte";
import { getDesktopAudioElement } from "./desktopAudio";
import { BANDS, EDGES, LevelsAnalyzer } from "./levels";

export interface SpectrumLevels {
  tLow: number;
  tMid: number;
  tHigh: number;
  pace: number;
  /** Per-band 0..1 levels, bass first. Shared buffer: read it within the same frame. */
  bands: ArrayLike<number>;
}

interface AndroidLevelSlice {
  startMs: number;
  rate: number;
  rms: number;
  db: number[];
}

type CapturableAudio = HTMLAudioElement & { captureStream?: () => MediaStream };

const FFT_MAIN = 1024;
const FFT_BASS = 4096;
// Web Audio AnalyserNode uses a Blackman window (a0 = 0.42) normalized by N,
// so a full-scale sine reads 20 * log10(0.21) ≈ -13.55 dB vs OpenTune's 0 dBFS.
const BLACKMAN_GAIN_DB = 13.55;
// Slices must reach JS before their (lead-shifted) play time, so poll often.
const ANDROID_POLL_MS = 50;
const ANDROID_READ_WINDOW_MS = 700;
const MAX_SLICE_QUEUE = 256;

const analyzer = new LevelsAnalyzer();

let holders = 0;
let lastDiscontinuity = -1;
let lastFrameMs = 0;
let lastFrameResult: SpectrumLevels | null = null;

// Desktop Web Audio state
let ctx: AudioContext | null = null;
let analyserMain: AnalyserNode | null = null;
let analyserBass: AnalyserNode | null = null;
let silentGain: GainNode | null = null;
let mainFreq: Float32Array<ArrayBuffer> | null = null;
let bassFreq: Float32Array<ArrayBuffer> | null = null;
let timeData: Float32Array<ArrayBuffer> | null = null;
let mainBins: Int32Array | null = null;
let bassBins: Int32Array | null = null;
let builtRate = 0;
const bandDbBuf = new Float32Array(BANDS);

let mediaStreamSource: MediaStreamAudioSourceNode | null = null;
let capturedTrack: MediaStreamTrack | null = null;
let capturedSrc: string | null = null;
let failedCaptureSrc: string | null = null;
// Crossfade swaps between two elements; WebKit can route each one only once.
const mediaElementAttached = new WeakSet<HTMLMediaElement>();
let resumePending = false;
let desktopFailed = false;
let desktopHopAcc = 0;
let desktopLast: SpectrumLevels | null = null;

// Android slice queue state
const sliceQueue: AndroidLevelSlice[] = [];
let pollTimer: ReturnType<typeof setTimeout> | null = null;
let pollInFlight = false;
let lastAndroidOutput: SpectrumLevels | null = null;
let lastAndroidSliceMs = -Infinity;

function isTauriDesktop(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    !/android|iphone|ipad|ipod/i.test(navigator.userAgent)
  );
}

function isTauriAndroid(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in window &&
    /android/i.test(navigator.userAgent)
  );
}

function buildBins(nfft: number, sampleRate: number): Int32Array {
  const out = new Int32Array(BANDS * 2);
  const binHz = sampleRate / nfft;
  const maxBin = nfft >> 1;
  for (let b = 0; b < BANDS; b++) {
    const lo = Math.min(maxBin, Math.max(1, Math.round(EDGES[b] / binHz)));
    const hi = Math.min(maxBin, Math.max(lo, Math.round(EDGES[b + 1] / binHz)));
    out[b * 2] = lo;
    out[b * 2 + 1] = hi;
  }
  return out;
}

function ensureAnalysers(): boolean {
  if (desktopFailed) return false;
  if (!ctx) {
    try {
      ctx = new AudioContext();
      analyserMain = ctx.createAnalyser();
      analyserMain.fftSize = FFT_MAIN;
      analyserMain.smoothingTimeConstant = 0;
      analyserBass = ctx.createAnalyser();
      analyserBass.fftSize = FFT_BASS;
      analyserBass.smoothingTimeConstant = 0;
      // Chromium can leave MediaStreamAudioSourceNode -> AnalyserNode unpulled without a path to destination.
      silentGain = ctx.createGain();
      silentGain.gain.value = 0;
      analyserMain.connect(silentGain);
      analyserBass.connect(silentGain);
      silentGain.connect(ctx.destination);
      mainFreq = new Float32Array(analyserMain.frequencyBinCount);
      bassFreq = new Float32Array(analyserBass.frequencyBinCount);
      timeData = new Float32Array(analyserMain.fftSize);
    } catch {
      desktopFailed = true;
      return false;
    }
  }
  if (ctx.sampleRate !== builtRate) {
    builtRate = ctx.sampleRate;
    mainBins = buildBins(FFT_MAIN, builtRate);
    bassBins = buildBins(FFT_BASS, builtRate);
  }
  return true;
}

function ensureDesktopTap(audio: CapturableAudio): boolean {
  if (!ensureAnalysers() || !ctx || !analyserMain || !analyserBass)
    return false;

  if (typeof audio.captureStream === "function") {
    if (audio.readyState < 2) return false;
    const src = audio.currentSrc || audio.src;
    if (src && src === failedCaptureSrc) return false;
    if (
      mediaStreamSource &&
      ((capturedTrack && capturedTrack.readyState === "ended") ||
        (src && src !== capturedSrc))
    ) {
      mediaStreamSource.disconnect();
      mediaStreamSource = null;
      capturedTrack = null;
      capturedSrc = null;
    }
    if (ctx.state === "suspended" && !resumePending) {
      resumePending = true;
      void ctx
        .resume()
        .catch(() => {})
        .finally(() => {
          resumePending = false;
        });
    }
    if (ctx.state !== "running") return false;
    if (!mediaStreamSource) {
      try {
        const stream = audio.captureStream();
        const tracks = stream.getAudioTracks();
        if (tracks.length === 0) return false;
        mediaStreamSource = ctx.createMediaStreamSource(stream);
        mediaStreamSource.connect(analyserMain);
        mediaStreamSource.connect(analyserBass);
        capturedTrack = tracks[0] ?? null;
        capturedSrc = src || null;
        failedCaptureSrc = null;
      } catch {
        failedCaptureSrc = src || null;
        return false;
      }
    }
    return true;
  }

  // WebKit (macOS / Linux) lacks captureStream; route via MediaElementSource only once running.
  if (!mediaElementAttached.has(audio)) {
    if (audio.paused || audio.readyState < 1) return false;
    if (!resumePending) {
      resumePending = true;
      void ctx
        .resume()
        .then(() => {
          if (
            !ctx ||
            ctx.state !== "running" ||
            mediaElementAttached.has(audio) ||
            !analyserMain ||
            !analyserBass
          ) {
            return;
          }
          mediaElementAttached.add(audio);
          const src = ctx.createMediaElementSource(audio);
          src.connect(analyserMain);
          src.connect(analyserBass);
          src.connect(ctx.destination);
        })
        .catch(() => {
          desktopFailed = true;
        })
        .finally(() => {
          resumePending = false;
        });
    }
    return false;
  }
  return ctx.state === "running";
}

function bandMeanDb(
  freq: Float32Array,
  bins: Int32Array,
  band: number,
): number {
  const lo = bins[band * 2];
  const hi = bins[band * 2 + 1];
  let sum = 0;
  for (let k = lo; k <= hi; k++) {
    const db = freq[k];
    if (Number.isFinite(db) && db > -140) {
      sum += Math.pow(10, db * 0.05);
    }
  }
  const mean = sum / (hi - lo + 1);
  return 20 * Math.log10(mean + 1e-7) + BLACKMAN_GAIN_DB;
}

function readDesktop(dtSec: number): SpectrumLevels | null {
  const audio = getDesktopAudioElement() as CapturableAudio | null;
  if (!audio || audio.paused || desktopFailed) return null;
  if (
    !ensureDesktopTap(audio) ||
    !ctx ||
    !analyserMain ||
    !analyserBass ||
    !mainFreq ||
    !bassFreq ||
    !timeData ||
    !mainBins ||
    !bassBins
  ) {
    return null;
  }

  // Onset thresholds assume Android's 1024-frame hop; per display frame (esp. 120+ Hz)
  // the dB rise per step is too small to register hits, so step at the same cadence.
  const hop = FFT_MAIN / ctx.sampleRate;
  desktopHopAcc += dtSec;
  if (desktopLast && desktopHopAcc < hop) return desktopLast;
  desktopHopAcc = Math.min(Math.max(0, desktopHopAcc - hop), hop);

  analyserMain.getFloatFrequencyData(mainFreq);
  analyserBass.getFloatFrequencyData(bassFreq);
  analyserMain.getFloatTimeDomainData(timeData);

  // Undo post-volume attenuation from HTMLAudioElement so quiet slider levels still clear the silence gate.
  const vol =
    !audio.muted && audio.volume > 0 && audio.volume < 1
      ? Math.max(audio.volume, 1e-3)
      : 1;
  const volGainDb = vol < 1 ? -20 * Math.log10(vol) : 0;

  let sumSq = 0;
  for (let i = 0; i < timeData.length; i++) {
    const s = timeData[i];
    sumSq += s * s;
  }
  const rms = Math.sqrt(sumSq / timeData.length) / vol;

  for (let b = 0; b < BANDS; b++) {
    let db: number;
    if (b <= 2) {
      db = bandMeanDb(bassFreq, bassBins, b);
    } else if (b === 3) {
      db = Math.max(
        bandMeanDb(mainFreq, mainBins, b),
        bandMeanDb(bassFreq, bassBins, b),
      );
    } else {
      db = bandMeanDb(mainFreq, mainBins, b);
    }
    bandDbBuf[b] = db + volGainDb;
  }

  const out = analyzer.step(bandDbBuf, rms, hop);
  desktopLast = {
    tLow: out.tLow,
    tMid: out.tMid,
    tHigh: out.tHigh,
    pace: out.pace,
    bands: out.bands,
  };
  return desktopLast;
}

function scheduleAndroidPoll() {
  if (pollTimer !== null || holders <= 0 || !isTauriAndroid()) return;
  pollTimer = setTimeout(async () => {
    pollTimer = null;
    if (holders <= 0) return;
    if (
      typeof document === "undefined" ||
      document.visibilityState !== "hidden"
    ) {
      if (!pollInFlight) {
        pollInFlight = true;
        try {
          const incoming = await invoke<AndroidLevelSlice[]>(
            "plugin:spotibai-player|take_levels",
          );
          if (Array.isArray(incoming) && incoming.length > 0) {
            for (const s of incoming) {
              sliceQueue.push(s);
            }
            if (sliceQueue.length > MAX_SLICE_QUEUE) {
              sliceQueue.splice(0, sliceQueue.length - MAX_SLICE_QUEUE);
            }
          }
        } catch {
          // Ignore transient bridge errors; waves stay at base height.
        } finally {
          pollInFlight = false;
        }
      }
    }
    if (holders > 0) scheduleAndroidPoll();
  }, ANDROID_POLL_MS);
}

function stopAndroidPoll() {
  if (pollTimer !== null) {
    clearTimeout(pollTimer);
    pollTimer = null;
  }
}

function readAndroid(
  positionMs: number,
  playing: boolean,
): SpectrumLevels | null {
  if (!playing) return null;
  while (sliceQueue.length > 0 && sliceQueue[0]!.startMs <= positionMs) {
    const slice = sliceQueue.shift()!;
    if (positionMs - slice.startMs > 1500) continue;
    const dt = 1024 / (slice.rate > 0 ? slice.rate : 44100);
    const out = analyzer.step(slice.db, slice.rms, dt);
    lastAndroidOutput = {
      tLow: out.tLow,
      tMid: out.tMid,
      tHigh: out.tHigh,
      pace: out.pace,
      bands: out.bands,
    };
    lastAndroidSliceMs = slice.startMs;
  }
  if (
    lastAndroidOutput &&
    Math.abs(positionMs - lastAndroidSliceMs) <= ANDROID_READ_WINDOW_MS
  ) {
    return lastAndroidOutput;
  }
  return null;
}

/**
 * Marks an active spectrum consumer on screen. Returns its release callback.
 * While zero consumers hold, desktop analysis and Android polling stop.
 */
export function holdSpectrum(): () => void {
  let released = false;
  holders++;
  if (holders === 1 && isTauriAndroid()) {
    scheduleAndroidPoll();
  }
  return () => {
    if (released) return;
    released = true;
    holders = Math.max(0, holders - 1);
    if (holders === 0) {
      stopAndroidPoll();
      sliceQueue.length = 0;
      lastAndroidOutput = null;
      lastFrameResult = null;
    }
  };
}

/**
 * Reads the current song-reactive wave targets for this animation frame.
 * Multiple visible Scrubber instances share one analyzer step per frame.
 */
export function readSpectrum(
  positionSec: number,
  playing: boolean,
  nowMs: number,
  discontinuity: number,
): SpectrumLevels | null {
  if (discontinuity !== lastDiscontinuity) {
    lastDiscontinuity = discontinuity;
    analyzer.reset();
    sliceQueue.length = 0;
    lastAndroidOutput = null;
    lastAndroidSliceMs = -Infinity;
    lastFrameMs = 0;
    lastFrameResult = null;
    desktopLast = null;
    desktopHopAcc = 0;
  }

  if (!playing || holders === 0) {
    lastFrameMs = nowMs;
    lastFrameResult = null;
    desktopLast = null;
    return null;
  }

  if (lastFrameMs > 0 && Math.abs(nowMs - lastFrameMs) < 2) {
    return lastFrameResult;
  }

  const dtSec = lastFrameMs > 0 ? (nowMs - lastFrameMs) / 1000 : 1 / 60;
  lastFrameMs = nowMs;

  if (isTauriDesktop()) {
    lastFrameResult = readDesktop(dtSec);
  } else if (isTauriAndroid()) {
    // Smoothing and output latency leave the visuals behind the beat; read slices that far ahead.
    lastFrameResult = readAndroid(
      positionSec * 1000 + settings.spectrumLeadMs,
      playing,
    );
  } else {
    lastFrameResult = null;
  }
  return lastFrameResult;
}
