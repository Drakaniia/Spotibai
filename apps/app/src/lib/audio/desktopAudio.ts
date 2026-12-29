// Desktop WebView audio bridge: executes commands emitted by `plugins/player/src/desktop.rs`
// and reports HTMLAudioElement state/ended/error events back to Rust's PlaybackController.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { audioOutput } from "$lib/state/audioOutput.svelte";
import { sleepTimer } from "$lib/state/sleepTimer.svelte";

type DesktopCommand =
  | {
      type: "load";
      url: string;
      videoId?: string | null;
      startPositionMs?: number | null;
      durationMs?: number | null;
      title?: string | null;
      artist?: string | null;
      album?: string | null;
      artworkUrl?: string | null;
      crossfadeMs?: number | null;
    }
  | { type: "pause" }
  | { type: "resume" }
  | { type: "seek"; positionMs: number }
  | { type: "stop" }
  | { type: "setVolume"; volume: number; muted: boolean };

let started = false;
let desktopAudioEl: HTMLAudioElement | null = null;
let desktopPair: HTMLAudioElement[] = [];
let currentEffect = { rate: 1, preservesPitch: true, bassBoostDb: 0 };
let eqCtx: AudioContext | null = null;
const eqFilters = new WeakMap<HTMLAudioElement, BiquadFilterNode>();

export function getDesktopAudioElement(): HTMLAudioElement | null {
  return desktopAudioEl;
}

function applyElementEffect(el: HTMLAudioElement) {
  el.playbackRate = currentEffect.rate;
  (
    el as HTMLAudioElement & {
      preservesPitch?: boolean;
      webkitPreservesPitch?: boolean;
    }
  ).preservesPitch = currentEffect.preservesPitch;
  (
    el as HTMLAudioElement & { webkitPreservesPitch?: boolean }
  ).webkitPreservesPitch = currentEffect.preservesPitch;
  const existing = eqFilters.get(el);
  if (existing) {
    existing.gain.value = currentEffect.bassBoostDb;
    return;
  }
  if (currentEffect.bassBoostDb <= 0 || typeof AudioContext === "undefined")
    return;
  try {
    if (!eqCtx) eqCtx = new AudioContext();
    if (eqCtx.state === "suspended") void eqCtx.resume().catch(() => {});
    const src = eqCtx.createMediaElementSource(el);
    const shelf = eqCtx.createBiquadFilter();
    shelf.type = "lowshelf";
    shelf.frequency.value = 120;
    shelf.gain.value = currentEffect.bassBoostDb;
    src.connect(shelf);
    shelf.connect(eqCtx.destination);
    eqFilters.set(el, shelf);
  } catch {
    // Leave native playback intact if Web Audio routing fails (e.g. CORS or already routed).
  }
}

export function setDesktopAudioEffects(effect: {
  rate: number;
  preservesPitch: boolean;
  bassBoostDb: number;
}) {
  currentEffect = {
    rate: Number.isFinite(effect.rate)
      ? Math.min(3, Math.max(0.5, effect.rate))
      : 1,
    preservesPitch: effect.preservesPitch,
    bassBoostDb: Number.isFinite(effect.bassBoostDb)
      ? Math.min(12, Math.max(0, effect.bassBoostDb))
      : 0,
  };
  for (const el of desktopPair) applyElementEffect(el);
}

export async function startDesktopAudio(): Promise<void> {
  if (
    started ||
    typeof window === "undefined" ||
    !("__TAURI_INTERNALS__" in window) ||
    typeof Audio === "undefined"
  ) {
    return;
  }
  started = true;

  // Two elements so a crossfade can fade the old song out while the next fades in;
  // `audio` is the active one and only its events reach Rust.
  const pair = [new Audio(), new Audio()];
  desktopPair = pair;
  for (const el of pair) {
    el.preload = "auto";
    applyElementEffect(el);
  }
  let audio = pair[0];
  desktopAudioEl = audio;
  audioOutput.register(...pair);
  let holdNext = false;
  let gain = 1;
  let muted = false;
  let fade: {
    from: HTMLAudioElement;
    start: number;
    ms: number;
    timer: ReturnType<typeof setInterval>;
  } | null = null;

  let currentVideoId: string | null = null;
  let currentUrl: string | null = null;
  let corsRetried = false;
  let loopbackNeedsNoCors = false;
  let loadSeq = 0;
  let erroredSeq = -1;
  let fallbackDurationMs = 0;
  let pendingSeekMs: number | null = null;
  let lastTimeReport = 0;

  const report = (event: Record<string, unknown>) => {
    void invoke("desktop_player_event", { event }).catch(() => {});
  };

  const silence = (el: HTMLAudioElement) => {
    el.pause();
    el.removeAttribute("src");
    el.load();
  };

  /** Ends any running crossfade at once: the old song stops, the new one gets full volume. */
  const finishFade = () => {
    if (!fade) return;
    clearInterval(fade.timer);
    silence(fade.from);
    fade = null;
    audio.volume = gain;
  };

  const startFade = (from: HTMLAudioElement, ms: number) => {
    finishFade();
    audio.volume = 0;
    // Equal-power curves keep loudness steady through the blend; setInterval keeps running when the window is hidden.
    const step = () => {
      if (!fade) return;
      const t = Math.min(1, (performance.now() - fade.start) / fade.ms);
      if (t >= 1) return finishFade();
      from.volume = gain * Math.cos((t * Math.PI) / 2);
      audio.volume = gain * Math.sin((t * Math.PI) / 2);
    };
    fade = { from, start: performance.now(), ms, timer: setInterval(step, 50) };
  };

  const startPlay = (seq: number, videoId: string | null) => {
    void audio.play().catch((err) => {
      if (seq !== loadSeq || erroredSeq === seq || audio.error) return;
      if ((err as { name?: string } | null)?.name === "AbortError") return;
      report({
        type: "error",
        videoId,
        code: "PLAY_REJECTED",
        message: String(err),
      });
    });
  };

  const durationMs = () => {
    if (Number.isFinite(audio.duration) && audio.duration > 0) {
      return Math.round(audio.duration * 1000);
    }
    return fallbackDurationMs;
  };

  const reportState = (
    playbackState: "IDLE" | "BUFFERING" | "READY" | "ENDED",
  ) => {
    report({
      type: "state",
      isPlaying: !audio.paused && !audio.ended && playbackState !== "IDLE",
      playbackState,
      positionMs: Math.max(0, Math.round((audio.currentTime || 0) * 1000)),
      durationMs: durationMs(),
      videoId: currentVideoId,
    });
  };

  for (const el of pair) {
    el.addEventListener("loadedmetadata", () => {
      if (el !== audio) return;
      if (pendingSeekMs !== null && pendingSeekMs > 0) {
        audio.currentTime = pendingSeekMs / 1000;
        pendingSeekMs = null;
      }
      reportState(audio.paused ? "READY" : "READY");
    });

    el.addEventListener(
      "waiting",
      () => el === audio && reportState("BUFFERING"),
    );
    el.addEventListener("playing", () => {
      if (el !== audio) return;
      lastTimeReport = performance.now();
      reportState("READY");
    });
    el.addEventListener("pause", () => {
      if (el !== audio) return;
      if (!audio.ended) reportState("READY");
    });
    el.addEventListener("seeked", () => el === audio && reportState("READY"));
    el.addEventListener("timeupdate", () => {
      if (el !== audio) return;
      const now = performance.now();
      if (now - lastTimeReport < 450) return;
      lastTimeReport = now;
      reportState("READY");
    });
    el.addEventListener("ended", () => {
      if (el !== audio) return;
      // YouTube can close a stream early mid-song; emit a recoverable error so Rust re-resolves and resumes.
      if (
        fallbackDurationMs > 0 &&
        Number.isFinite(audio.currentTime) &&
        audio.currentTime > 5 &&
        audio.currentTime * 1000 < fallbackDurationMs - 8000
      ) {
        erroredSeq = loadSeq;
        report({
          type: "error",
          videoId: currentVideoId,
          code: "EARLY_EOF",
          message: "Stream ended early; resuming",
        });
        return;
      }
      reportState("ENDED");
      holdNext = sleepTimer.consumeEndOfSong();
      report({ type: "ended", videoId: currentVideoId });
    });
    el.addEventListener("error", () => {
      if (el !== audio) return;
      if (!currentUrl) return;
      if (audio.crossOrigin === "anonymous" && !corsRetried) {
        // Fall back to non-CORS playback if WebView2 blocks loopback CORS/PNA.
        corsRetried = true;
        loopbackNeedsNoCors = true;
        const seq = ++loadSeq;
        const videoId = currentVideoId;
        audio.crossOrigin = null;
        audio.src = currentUrl;
        audio.load();
        startPlay(seq, videoId);
        return;
      }
      erroredSeq = loadSeq;
      const code = audio.error?.code ?? 0;
      const message = audio.error?.message || `HTMLAudio error (code ${code})`;
      report({
        type: "error",
        videoId: currentVideoId,
        code: `HTML_AUDIO_${code}`,
        message,
      });
    });
  }

  if ("mediaSession" in navigator) {
    const bind = (action: MediaSessionAction, command: string) => {
      try {
        navigator.mediaSession.setActionHandler(action, () => {
          report({ type: "remoteCommand", command });
        });
      } catch {
        // Ignore unsupported MediaSession actions.
      }
    };
    bind("play", "play");
    bind("pause", "pause");
    bind("nexttrack", "next");
    bind("previoustrack", "previous");
  }

  await listen<DesktopCommand>(
    "spotibai-player://desktop-cmd",
    ({ payload: cmd }) => {
      switch (cmd.type) {
        case "load": {
          const seq = ++loadSeq;
          // Stream lookup may have eaten into the window, so fade over what is left of the old song.
          const left = (audio.duration - audio.currentTime) * 1000;
          const fadeMs =
            cmd.crossfadeMs && !audio.paused && !holdNext
              ? Math.min(
                  cmd.crossfadeMs,
                  Number.isFinite(left) ? left : cmd.crossfadeMs,
                )
              : 0;
          if (fadeMs > 0) {
            const from = audio;
            audio = pair[0] === from ? pair[1] : pair[0];
            desktopAudioEl = audio;
            startFade(from, fadeMs);
          } else {
            finishFade();
            audio.volume = gain;
          }
          audio.muted = muted;
          erroredSeq = -1;
          currentVideoId = cmd.videoId ?? null;
          currentUrl = cmd.url;
          corsRetried = false;
          fallbackDurationMs = Math.max(0, cmd.durationMs ?? 0);
          pendingSeekMs =
            cmd.startPositionMs && cmd.startPositionMs > 0
              ? cmd.startPositionMs
              : null;
          audio.crossOrigin =
            !loopbackNeedsNoCors && cmd.url.startsWith("http://127.0.0.1:")
              ? "anonymous"
              : null;
          audio.src = cmd.url;
          audio.load();
          applyElementEffect(audio);
          if (
            "mediaSession" in navigator &&
            typeof MediaMetadata !== "undefined"
          ) {
            navigator.mediaSession.metadata = new MediaMetadata({
              title: cmd.title ?? "",
              artist: cmd.artist ?? "",
              album: cmd.album ?? "",
              artwork: cmd.artworkUrl ? [{ src: cmd.artworkUrl }] : [],
            });
          }
          if (holdNext) {
            // Sleep timer "end of song": next track loads but stays paused.
            holdNext = false;
            audio.pause();
            break;
          }
          startPlay(seq, currentVideoId);
          break;
        }
        case "pause":
          finishFade();
          audio.pause();
          break;
        case "resume":
          finishFade();
          void audio.play().catch(() => {});
          break;
        case "seek":
          finishFade();
          if (audio.readyState >= 1) {
            audio.currentTime = Math.max(0, cmd.positionMs / 1000);
          } else {
            pendingSeekMs = cmd.positionMs;
          }
          break;
        case "stop":
          finishFade();
          loadSeq += 1;
          currentVideoId = null;
          currentUrl = null;
          corsRetried = false;
          fallbackDurationMs = 0;
          pendingSeekMs = null;
          silence(audio);
          break;
        case "setVolume": {
          const clamped = Number.isFinite(cmd.volume)
            ? Math.min(1, Math.max(0, cmd.volume))
            : 1;
          gain = clamped * clamped;
          muted = Boolean(cmd.muted);
          for (const el of pair) el.muted = muted;
          if (!fade) audio.volume = gain;
          break;
        }
      }
    },
  );
}
