<script lang="ts">
  import { Pause, Play, Repeat, Repeat1, Shuffle, SkipBack, SkipForward } from "@lucide/svelte";
  import { WAVY_DISC_PATH } from "../player/playerBarIcons";
  import { formatArtists, formatDuration, type DownloadEntry } from "./downloadsBridge";

  type RepeatMode = "off" | "all" | "one";

  interface Props {
    playingEntry: DownloadEntry;
    isPlaying: boolean;
    currentTime: number;
    duration: number;
    volume: number;
    shuffle: boolean;
    repeatMode: RepeatMode;
    onPlayToggle: (entry: DownloadEntry) => void;
    onPrev: () => void;
    onNext: () => void;
    onToggleShuffle: () => void;
    onCycleRepeat: () => void;
    onSeek: (time: number) => void;
    onVolumeChange: (volume: number) => void;
    onStop: () => void;
  }

  let {
    playingEntry,
    isPlaying,
    currentTime,
    duration,
    volume,
    shuffle,
    repeatMode,
    onPlayToggle,
    onPrev,
    onNext,
    onToggleShuffle,
    onCycleRepeat,
    onSeek,
    onVolumeChange,
    onStop,
  }: Props = $props();
</script>

<footer class="mini-player" aria-label="Offline audio player">
  <div class="mp-track">
    {#if playingEntry.track.thumbnail}
      <img class="row-thumb" src={playingEntry.track.thumbnail} alt="" />
    {:else}
      <div class="row-thumb fallback">♪</div>
    {/if}
    <div class="row-text">
      <div class="row-title">{playingEntry.track.title}</div>
      <div class="row-sub">
        {formatArtists(playingEntry.track.artists) || "Offline"} • Local file
      </div>
    </div>
  </div>

  <div class="mp-center">
    <div class="mp-controls">
      <button
        type="button"
        class="icon-btn mp-mode"
        class:active={shuffle}
        aria-pressed={shuffle}
        aria-label={shuffle ? "Disable shuffle" : "Enable shuffle"}
        title={shuffle ? "Shuffle on" : "Shuffle off"}
        onclick={onToggleShuffle}
      >
        <Shuffle size={16} strokeWidth={1.8} />
      </button>
      <button type="button" class="icon-btn mp-skip" aria-label="Previous" onclick={onPrev}>
        <SkipBack size={19} fill="currentColor" strokeWidth={1.6} />
      </button>
      <button
        type="button"
        class="mp-play"
        class:is-playing={isPlaying}
        aria-label={isPlaying ? "Pause" : "Play"}
        onclick={() => onPlayToggle(playingEntry)}
      >
        <svg class="mp-disc mp-disc-round" viewBox="0 0 100 100" aria-hidden="true">
          <circle cx="50" cy="50" r="46" fill="currentColor" />
        </svg>
        <svg class="mp-disc mp-disc-wavy" viewBox="0 0 100 100" aria-hidden="true">
          <path d={WAVY_DISC_PATH} fill="currentColor" />
        </svg>
        <span class="mp-play-glyph" data-hidden={isPlaying || undefined}>
          <Play size={16} fill="currentColor" class="mp-play-offset" />
        </span>
        <span class="mp-play-glyph" data-hidden={!isPlaying || undefined}>
          <Pause size={16} fill="currentColor" />
        </span>
      </button>
      <button type="button" class="icon-btn mp-skip" aria-label="Next" onclick={onNext}>
        <SkipForward size={19} fill="currentColor" strokeWidth={1.6} />
      </button>
      <button
        type="button"
        class="icon-btn mp-mode"
        class:active={repeatMode !== "off"}
        aria-label={`Repeat: ${repeatMode}`}
        title={`Repeat: ${repeatMode}`}
        onclick={onCycleRepeat}
      >
        {#if repeatMode === "one"}
          <Repeat1 size={16} strokeWidth={1.8} />
        {:else}
          <Repeat size={16} strokeWidth={1.8} />
        {/if}
      </button>
    </div>
    <div class="mp-seek">
      <span>{formatDuration(currentTime)}</span>
      <input
        type="range"
        min="0"
        max={Math.max(duration, 1)}
        step="0.5"
        value={currentTime}
        aria-label="Seek"
        oninput={(e) => onSeek(Number((e.currentTarget as HTMLInputElement).value))}
      />
      <span>{formatDuration(duration)}</span>
    </div>
  </div>

  <div class="mp-right">
    <input
      type="range"
      min="0"
      max="1"
      step="0.02"
      value={volume}
      aria-label="Volume"
      class="vol-slider"
      oninput={(e) => onVolumeChange(Number((e.currentTarget as HTMLInputElement).value))}
    />
    <button type="button" class="icon-btn" aria-label="Close mini player" onclick={onStop}>
      <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6">
        <path d="M3 3l10 10M13 3L3 13" />
      </svg>
    </button>
  </div>
</footer>
