<script lang="ts">
  import type { SpotifySyncedLine } from "./spotifyLyrics";

  interface Props {
    showLyrics: boolean;
    lyricsLoading: boolean;
    lyricsSynced: boolean;
    lyricLines: SpotifySyncedLine[];
    lyricActiveIndex: number;
    lyricMessage: string | null;
    lyricsListEl?: HTMLDivElement;
    onUserScroll: () => void;
    onSeekMs: (startTimeMs: number) => void;
  }

  let {
    showLyrics,
    lyricsLoading,
    lyricsSynced,
    lyricLines,
    lyricActiveIndex,
    lyricMessage,
    lyricsListEl = $bindable(),
    onUserScroll,
    onSeekMs,
  }: Props = $props();
</script>

<aside
  class="spotibai-fs-lyrics"
  aria-label="Spotify lyrics"
  aria-hidden={!showLyrics}
  inert={!showLyrics}
>
  <div class="spotibai-fs-lyrics-inner">
    {#if lyricsLoading && lyricLines.length === 0}
      <p class="spotibai-fs-side-empty">Loading Spotify lyrics…</p>
    {:else if lyricLines.length === 0}
      <p class="spotibai-fs-side-empty">
        {lyricMessage ?? "No lyrics available for this song on Spotify."}
      </p>
    {:else}
      <div
        bind:this={lyricsListEl}
        class="spotibai-fs-lyrics-list"
        role="region"
        aria-label="Lyrics lines"
        onwheel={onUserScroll}
        ontouchmove={onUserScroll}
      >
        {#each lyricLines as line, idx (line.id)}
          {#if lyricsSynced}
            <button
              type="button"
              data-lyric-index={idx}
              class="spotibai-fs-lyric-line"
              class:is-active={idx === lyricActiveIndex}
              class:is-past={lyricActiveIndex >= 0 && idx < lyricActiveIndex}
              onclick={() => onSeekMs(line.startTimeMs)}
            >
              {line.text}
            </button>
          {:else}
            <p class="spotibai-fs-lyric-line is-unsynced">{line.text}</p>
          {/if}
        {/each}
      </div>
    {/if}
  </div>
</aside>
