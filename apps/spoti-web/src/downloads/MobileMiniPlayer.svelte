<script lang="ts">
  import { Play, Pause, SkipForward, MonitorSpeaker } from "@lucide/svelte";
  import type { SpotifyTrackState } from "../player/spotifyState";

  interface Props {
    track: SpotifyTrackState;
    progress: number;
    onOpenFullscreen: () => void;
    onOpenConnect: (event: MouseEvent) => void;
    onTogglePlay: (event: MouseEvent) => void;
    onNext: (event: MouseEvent) => void;
  }

  let {
    track,
    progress,
    onOpenFullscreen,
    onOpenConnect,
    onTogglePlay,
    onNext,
  }: Props = $props();

  let startY = 0;
</script>

<section
  class="ot-mini"
  aria-label="Mini player"
  onpointerdown={(e) => (startY = e.clientY)}
  onpointerup={(e) => {
    if (startY - e.clientY > 30) onOpenFullscreen();
  }}
>
  <button
    type="button"
    class="ot-mini-track"
    aria-label="Open player: {track.title}"
    onclick={onOpenFullscreen}
  >
    {#if track.artworkUrl}
      <img src={track.artworkUrl} alt="" referrerpolicy="no-referrer" />
    {:else}
      <span class="ot-mini-art-fallback" aria-hidden="true">♪</span>
    {/if}
    {#key track.key}
      <span class="ot-mini-meta">
        <strong>{track.title}</strong>
        <small>{track.artistText || "Spotify"}</small>
      </span>
    {/key}
  </button>
  <button
    type="button"
    class="ot-mini-btn ot-mini-connect"
    aria-label="Connect to a device"
    onclick={onOpenConnect}
  >
    <MonitorSpeaker size={17} strokeWidth={1.9} />
  </button>
  <button
    type="button"
    class="ot-mini-btn ot-mini-play"
    aria-label={track.playing ? "Pause" : "Play"}
    onclick={onTogglePlay}
  >
    {#if track.playing}
      <Pause size={18} fill="currentColor" strokeWidth={1.8} />
    {:else}
      <Play size={18} fill="currentColor" strokeWidth={1.8} class="ot-play-nudge" />
    {/if}
  </button>
  <button
    type="button"
    class="ot-mini-btn ot-mini-next"
    aria-label="Next"
    onclick={onNext}
  >
    <SkipForward size={18} fill="currentColor" strokeWidth={1.6} />
  </button>
  <span class="ot-mini-progress" aria-hidden="true">
    <span class="ot-mini-progress-fill" style:transform={`scaleX(${progress})`}></span>
  </span>
</section>

<style>
  .ot-mini {
    position: absolute;
    bottom: calc(var(--dock-size) + var(--dock-gap));
    left: 0;
    width: 100%;
    height: var(--dock-size);
    display: flex;
    align-items: center;
    padding: 8px;
    gap: 4px;
    overflow: hidden;
    box-sizing: border-box;
    border-radius: 999px;
    border: 1px solid var(--spotibai-line-strong);
    background: var(--spotibai-glass);
    box-shadow: 0 10px 28px rgb(0 0 0 / 0.45), inset 0 1px 0 rgb(255 255 255 / 0.08);
    -webkit-backdrop-filter: saturate(190%) blur(32px);
    backdrop-filter: saturate(190%) blur(32px);
    contain: layout style;
    will-change: width, height, left, bottom;
    transition:
      width var(--dock-shift),
      height var(--dock-shift),
      left var(--dock-shift),
      bottom var(--dock-shift),
      color 180ms ease,
      background-color 180ms ease;
  }
  :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini {
    height: var(--compact-size);
    bottom: 0;
    left: calc(var(--compact-size) + var(--dock-gap));
    width: calc(100% - 2 * (var(--compact-size) + var(--dock-gap)));
    padding: 6px 7px;
    gap: 2px;
  }
  :global(body:has(#spotibai-downloads-host .mini-player)) .ot-mini {
    display: none;
  }
  .ot-mini-track {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--spotibai-primary);
    text-align: left;
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    touch-action: manipulation;
    transition: opacity 140ms ease, transform 120ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .ot-mini-track:active {
    opacity: 0.82;
    transform: scale(0.985);
  }
  .ot-mini-track img,
  .ot-mini-art-fallback {
    width: 44px;
    height: 44px;
    flex-shrink: 0;
    border-radius: 14px;
    object-fit: cover;
    display: grid;
    place-items: center;
    background: var(--spotibai-quaternary);
    color: var(--spotibai-secondary);
    transition: width var(--dock-shift), height var(--dock-shift), border-radius var(--dock-shift);
  }
  :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-track img,
  :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-art-fallback {
    width: 38px;
    height: 38px;
    border-radius: 12px;
  }
  .ot-mini-meta {
    min-width: 0;
    display: block;
    animation: spotibai-mini-swap 240ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes spotibai-mini-swap {
    from {
      opacity: 0;
      transform: translateY(5px);
    }
  }
  .ot-mini-meta strong,
  .ot-mini-meta small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ot-mini-meta strong {
    font: 600 13.5px/1.25 var(--spotibai-font);
    color: var(--spotibai-primary);
  }
  .ot-mini-meta small {
    font: 500 12px/1.2 var(--spotibai-font);
    color: var(--spotibai-secondary);
    margin-top: 2px;
  }
  .ot-mini-btn {
    flex: 0 0 40px;
    height: 40px;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
    color: var(--spotibai-primary);
    cursor: pointer;
    -webkit-tap-highlight-color: transparent;
    touch-action: manipulation;
    transition:
      background-color 140ms ease,
      transform 120ms cubic-bezier(0.22, 1, 0.36, 1),
      width var(--dock-shift),
      height var(--dock-shift),
      flex-basis var(--dock-shift);
  }
  :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-btn {
    flex-basis: 34px;
    height: 34px;
  }
  :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-connect {
    display: none;
  }
  .ot-mini-btn:active {
    transform: scale(0.88);
    background: var(--spotibai-quaternary);
  }
  .ot-mini-play {
    box-shadow: inset 0 0 0 1.5px var(--spotibai-line-strong);
  }
  .ot-mini-play :global(.ot-play-nudge) {
    transform: translateX(1px);
  }
  .ot-mini-progress {
    position: absolute;
    inset-inline: 22px;
    bottom: 3px;
    height: 2px;
    border-radius: 999px;
    background: var(--spotibai-quaternary);
    overflow: hidden;
    pointer-events: none;
  }
  .ot-mini-progress-fill {
    display: block;
    width: 100%;
    height: 100%;
    border-radius: 999px;
    background: var(--spotibai-green);
    transform-origin: left;
    transition: transform 280ms linear;
  }
  .ot-mini-track:focus-visible,
  .ot-mini-btn:focus-visible {
    outline: 2px solid var(--spotibai-green);
    outline-offset: 2px;
  }
  @media (max-width: 380px) {
    :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini {
      padding: 5px 6px;
    }
    :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-track {
      gap: 6px;
    }
    :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-track img,
    :global(.ot-spotibai-dock[data-collapsed="true"]) .ot-mini-art-fallback {
      width: 34px;
      height: 34px;
      border-radius: 10px;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .ot-mini,
    .ot-mini * {
      transition: none !important;
      animation: none !important;
    }
  }
</style>
