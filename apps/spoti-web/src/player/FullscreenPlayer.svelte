<script lang="ts">
  import {
    ChevronDown,
    Heart,
    MessageSquareQuote,
    Pause,
    Play,
    Repeat,
    Repeat1,
    Shuffle,
    SkipBack,
    SkipForward,
    Volume1,
    Volume2,
    VolumeX,
  } from "@lucide/svelte";
  import { onMount, untrack } from "svelte";
  import FullscreenLyrics from "./FullscreenLyrics.svelte";
  import { WAVY_DISC_PATH } from "./playerBarIcons";
  import {
    fetchSpotifyLyrics,
    findActiveSyncedLine,
    getCachedSpotifyLyrics,
    type SpotifySyncedLine,
  } from "./spotifyLyrics";
  import {
    formatTime,
    readSpotifyState,
    spotifyControls,
    type SpotifyTrackState,
  } from "./spotifyState";

  interface Props {
    open: boolean;
    onClose: () => void;
  }

  let { open, onClose }: Props = $props();

  const EXIT_MS = 260;

  let prevSnapshot: SpotifyTrackState | undefined;
  let lastTrackKey = "";
  let lastActiveLyric = -1;
  let didInitialLyricScroll = false;
  let userScrolledLyricsUntil = 0;
  let lyricsAbort: AbortController | null = null;
  let lyricsLoadedKey = "";
  let slideReset: number | undefined;
  let likeBurstTimer: number | undefined;
  let closeTimer: number | undefined;

  let rendered = $state(false);
  let closing = $state(false);
  let track = $state<SpotifyTrackState>(readSpotifyState());
  let displaySec = $state(0);
  let showLyrics = $state(false);
  let lyricsLoading = $state(false);
  let lyricsSynced = $state(false);
  let lyricLines = $state<SpotifySyncedLine[]>([]);
  let lyricActiveIndex = $state(-1);
  let lyricMessage = $state<string | null>(null);
  let lyricsListEl = $state<HTMLDivElement | undefined>();
  let artSrc = $state<string | null>(null);
  let artCandidateIdx = 0;
  let slideDir = $state<1 | -1>(1);
  let likeBurst = $state(false);
  let dragFrac = $state<number | null>(null);
  let scrubTrackEl = $state<HTMLDivElement | undefined>();

  function updateActiveLyric(positionSec: number): void {
    if (!showLyrics || !lyricsSynced || lyricLines.length === 0) return;
    const nextIdx = findActiveSyncedLine(lyricLines, positionSec * 1000);
    if (nextIdx !== lyricActiveIndex) lyricActiveIndex = nextIdx;
    if (
      nextIdx >= 0 &&
      lyricsListEl &&
      Date.now() > userScrolledLyricsUntil &&
      (!didInitialLyricScroll || nextIdx !== lastActiveLyric)
    ) {
      const instant = !didInitialLyricScroll;
      lastActiveLyric = nextIdx;
      didInitialLyricScroll = true;
      requestAnimationFrame(() => {
        lyricsListEl
          ?.querySelector<HTMLElement>(`[data-lyric-index="${nextIdx}"]`)
          ?.scrollIntoView({ behavior: instant ? "instant" : "smooth", block: "center" });
      });
    }
  }

  function applyLyricsResult(
    res: { synced: boolean; lines: SpotifySyncedLine[]; message: string | null },
    key: string,
  ): void {
    lyricsLoadedKey = key;
    lyricsLoading = false;
    lyricsSynced = res.synced;
    lyricLines = res.lines;
    lyricMessage = res.message;
    lyricActiveIndex = res.synced ? findActiveSyncedLine(res.lines, displaySec * 1000) : -1;
    if (showLyrics && res.synced && lyricActiveIndex >= 0) updateActiveLyric(displaySec);
  }

  function loadLyricsForCurrentTrack(snapshot: SpotifyTrackState = track): void {
    if (!snapshot.hasTrack || !snapshot.title) return;
    const identity = {
      title: snapshot.title,
      artist: snapshot.artistText,
      albumHref: snapshot.albumHref,
      durationSec: snapshot.durationSec,
    };

    const cached = getCachedSpotifyLyrics(identity);
    if (cached) {
      lyricsAbort?.abort();
      lyricsAbort = null;
      applyLyricsResult(cached, snapshot.key);
      return;
    }

    lyricsAbort?.abort();
    const ctrl = new AbortController();
    lyricsAbort = ctrl;
    lyricsLoading = true;
    lyricMessage = null;
    lastActiveLyric = -1;
    didInitialLyricScroll = false;

    fetchSpotifyLyrics(identity, ctrl.signal).then((res) => {
      if (ctrl.signal.aborted) return;
      applyLyricsResult(res, snapshot.key);
    });
  }

  function syncState(): void {
    const next = readSpotifyState(prevSnapshot);
    prevSnapshot = next;

    const trackChanged = Boolean(next.key && next.key !== lastTrackKey);
    if (trackChanged) {
      lastTrackKey = next.key;
      artCandidateIdx = 0;
      artSrc = next.artworkCandidates[0] ?? next.artworkUrl;
      lyricsLoadedKey = "";
      lyricLines = [];
      lyricsSynced = false;
      lyricActiveIndex = -1;
      lyricMessage = null;
      lastActiveLyric = -1;
      didInitialLyricScroll = false;
    }

    const dur = Math.max(0, next.durationSec);
    if (dragFrac === null) {
      const since =
        next.playing && Number.isFinite(next.sampledAtMs)
          ? Math.min(1.5, Math.max(0, (performance.now() - next.sampledAtMs) / 1000))
          : 0;
      const smooth = next.positionSec + since;
      displaySec = dur > 0 ? Math.min(dur, smooth) : smooth;
    }

    const albumHrefArrived = !track.albumHref && Boolean(next.albumHref);
    if (
      track.key !== next.key ||
      track.albumHref !== next.albumHref ||
      track.playing !== next.playing ||
      track.positionSec !== next.positionSec ||
      track.durationSec !== next.durationSec ||
      track.shuffle !== next.shuffle ||
      track.repeat !== next.repeat ||
      track.liked !== next.liked ||
      track.muted !== next.muted ||
      track.artistText !== next.artistText ||
      Math.abs(track.volume - next.volume) > 0.005 ||
      track.sourceTitle !== next.sourceTitle ||
      track.sourceHref !== next.sourceHref
    ) {
      track = next;
    }

    if (
      next.hasTrack &&
      (trackChanged || (albumHrefArrived && !lyricsLoading && lyricLines.length === 0))
    ) {
      loadLyricsForCurrentTrack(next);
    } else if (showLyrics) {
      updateActiveLyric(displaySec);
    }
  }

  function requestClose(): void {
    if (closing) return;
    lyricsAbort?.abort();
    lyricsAbort = null;
    closing = true;
    window.clearTimeout(closeTimer);
    closeTimer = window.setTimeout(() => {
      showLyrics = false;
      closing = false;
      rendered = false;
      onClose();
    }, EXIT_MS);
  }

  function toggleLyrics(): void {
    if (showLyrics) {
      showLyrics = false;
      return;
    }
    showLyrics = true;
    lastActiveLyric = -1;
    didInitialLyricScroll = false;
    if (track.hasTrack && lyricsLoadedKey !== track.key && !lyricsLoading) {
      loadLyricsForCurrentTrack(track);
    } else if (lyricsSynced && lyricLines.length > 0) {
      updateActiveLyric(displaySec);
    }
  }

  function skipTo(dir: 1 | -1): void {
    slideDir = dir;
    spotifyControls.skip(dir);
    window.clearTimeout(slideReset);
    slideReset = window.setTimeout(() => (slideDir = 1), 900);
    window.setTimeout(syncState, 120);
  }

  function navigateTo(href: string | null): void {
    if (!href || closing) return;
    const anchor = document.querySelector<HTMLAnchorElement>(`a[href="${CSS.escape(href)}"]`);
    if (anchor) anchor.click();
    else location.assign(href);
    requestClose();
  }

  function onToggleLike(): void {
    const nextLiked = !track.liked;
    spotifyControls.toggleLike();
    if (nextLiked) {
      likeBurst = false;
      window.setTimeout(() => {
        likeBurst = true;
        window.clearTimeout(likeBurstTimer);
        likeBurstTimer = window.setTimeout(() => (likeBurst = false), 500);
      }, 16);
    }
    window.setTimeout(syncState, 100);
  }

  function fractionFromEvent(e: PointerEvent): number {
    if (!scrubTrackEl) return 0;
    const r = scrubTrackEl.getBoundingClientRect();
    return r.width > 0 ? Math.min(1, Math.max(0, (e.clientX - r.left) / r.width)) : 0;
  }

  function onScrubDown(e: PointerEvent): void {
    if (track.durationSec <= 0) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    const f = fractionFromEvent(e);
    dragFrac = f;
    displaySec = f * track.durationSec;
  }

  function onScrubMove(e: PointerEvent): void {
    if (dragFrac === null) return;
    const f = fractionFromEvent(e);
    dragFrac = f;
    displaySec = f * track.durationSec;
  }

  function onScrubUp(): void {
    if (dragFrac === null) return;
    const target = dragFrac * track.durationSec;
    dragFrac = null;
    seekDirect(target);
  }

  function seekDirect(targetSec: number): void {
    if (track.durationSec <= 0) return;
    const clamped = Math.min(track.durationSec, Math.max(0, targetSec));
    displaySec = clamped;
    spotifyControls.seekTo(clamped, track.durationSec);
    if (prevSnapshot) {
      prevSnapshot = { ...prevSnapshot, positionSec: clamped, sampledAtMs: performance.now() };
    }
    track = { ...track, positionSec: clamped, sampledAtMs: performance.now() };
    updateActiveLyric(clamped);
    window.setTimeout(syncState, 150);
  }

  function onScrubKey(e: KeyboardEvent): void {
    const step = e.key === "ArrowRight" ? 5 : e.key === "ArrowLeft" ? -5 : 0;
    if (!step || track.durationSec <= 0) return;
    e.preventDefault();
    seekDirect(displaySec + step);
  }

  function onWindowKey(e: KeyboardEvent): void {
    if (!rendered || closing) return;
    const target = e.target as HTMLElement | null;
    const inInput = !!target?.closest("input, textarea, select, [contenteditable='true']");
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (showLyrics) toggleLyrics();
      else requestClose();
    } else if (e.key === " " && !inInput && !target?.closest("button, a, [role='slider']")) {
      e.preventDefault();
      spotifyControls.togglePlay();
      window.setTimeout(syncState, 80);
    } else if (!inInput && !target?.closest("[role='slider']")) {
      if (e.key === "ArrowRight" && track.durationSec > 0) {
        e.preventDefault();
        seekDirect(displaySec + 5);
      } else if (e.key === "ArrowLeft" && track.durationSec > 0) {
        e.preventDefault();
        seekDirect(displaySec - 5);
      }
    }
  }

  onMount(() => {
    return () => {
      lyricsAbort?.abort();
      window.clearTimeout(slideReset);
      window.clearTimeout(likeBurstTimer);
      window.clearTimeout(closeTimer);
    };
  });

  $effect(() => {
    if (open) {
      untrack(() => {
        window.clearTimeout(closeTimer);
        closing = false;
        rendered = true;
        syncState();
      });
      const interval = window.setInterval(syncState, 80);
      return () => window.clearInterval(interval);
    } else {
      untrack(() => {
        if (rendered && !closing) requestClose();
      });
    }
  });

  const progress = $derived(
    track.durationSec > 0 ? Math.min(1, Math.max(0, displaySec / track.durationSec)) : 0,
  );
  const bgArtUrl = $derived(artSrc ?? track.artworkUrl ?? "");
</script>

<svelte:window onkeydown={onWindowKey} />

{#if rendered}
  <div
    class="spotibai-fs"
    class:is-closing={closing}
    role="dialog"
    aria-modal="true"
    aria-label="Full screen player"
    data-paused={!track.playing || undefined}
    data-lyrics={showLyrics || undefined}
    style:--spotibai-fs-art={bgArtUrl ? `url(${JSON.stringify(bgArtUrl)})` : "none"}
  >
    <div class="spotibai-fs-bg" aria-hidden="true">
      <div class="spotibai-fs-art-bg"></div>
      <div class="spotibai-fs-vignette"></div>
    </div>

    <header class="spotibai-fs-top">
      <button
        type="button"
        class="spotibai-fs-corner"
        aria-label="Close full screen player"
        title="Close (Esc)"
        onclick={requestClose}
      >
        <ChevronDown size={24} strokeWidth={2.2} />
      </button>

      <div class="spotibai-fs-from">
        <span>Playing from</span>
        {#if track.sourceHref}
          <button type="button" onclick={() => navigateTo(track.sourceHref)}>
            {track.sourceTitle}
          </button>
        {:else}
          <strong>{track.sourceTitle}</strong>
        {/if}
      </div>

      <span aria-hidden="true"></span>
    </header>

    <div class="spotibai-fs-stage" data-lyrics={showLyrics || undefined}>
      <section class="spotibai-fs-player" aria-label="Now playing">
        <div class="spotibai-fs-hero">
          <div class="spotibai-fs-cover" class:is-paused={!track.playing}>
            {#if artSrc}
              {#key track.key}
                <div
                  class="spotibai-fs-cover-inner"
                  class:slide-next={slideDir > 0}
                  class:slide-prev={slideDir < 0}
                >
                  <img class="spotibai-fs-glow" src={artSrc} alt="" aria-hidden="true" />
                  <img
                    class="spotibai-fs-img"
                    src={artSrc}
                    alt={track.title ? `${track.title} artwork` : "Album artwork"}
                    onerror={() => {
                      const nextIdx = artCandidateIdx + 1;
                      if (nextIdx < track.artworkCandidates.length) {
                        artCandidateIdx = nextIdx;
                        artSrc = track.artworkCandidates[nextIdx] ?? null;
                      } else {
                        artSrc = null;
                      }
                    }}
                  />
                </div>
              {/key}
            {:else}
              <div class="spotibai-fs-cover-empty" aria-hidden="true">♪</div>
            {/if}
          </div>

          <div class="spotibai-fs-meta">
            {#key track.key}
              <div class="spotibai-fs-meta-inner">
                <div class="spotibai-fs-titles">
                  {#if track.hasTrack}
                    {#if track.albumHref}
                      <button type="button" class="spotibai-fs-title" onclick={() => navigateTo(track.albumHref)}>
                        {track.title}
                      </button>
                    {:else}
                      <div class="spotibai-fs-title">{track.title}</div>
                    {/if}
                    <div class="spotibai-fs-artist">
                      {#if track.artists.length > 0}
                        {#each track.artists as artist, i (`${artist.name}-${i}`)}
                          {#if i > 0}{", "}{/if}
                          {#if artist.href}
                            <button type="button" onclick={() => navigateTo(artist.href)}>{artist.name}</button>
                          {:else}
                            <span>{artist.name}</span>
                          {/if}
                        {/each}
                      {:else if track.artistText}
                        <span>{track.artistText}</span>
                      {/if}
                    </div>
                  {:else}
                    <div class="spotibai-fs-title">Nothing playing</div>
                    <div class="spotibai-fs-artist"><span>Start a song on Spotify</span></div>
                  {/if}
                </div>

                {#if track.hasTrack}
                  <button
                    type="button"
                    class="spotibai-fs-like"
                    class:is-liked={track.liked}
                    class:is-burst={likeBurst}
                    aria-label={track.liked ? "Remove from Liked Songs" : "Save to Liked Songs"}
                    aria-pressed={track.liked}
                    onclick={onToggleLike}
                  >
                    <Heart size={19} fill={track.liked ? "currentColor" : "none"} />
                  </button>
                {/if}
              </div>
            {/key}
          </div>
        </div>

        <div class="spotibai-fs-controls">
          <div class="spotibai-fs-scrub" data-dragging={dragFrac !== null || undefined}>
            <div
              class="spotibai-fs-scrub-hit"
              role="slider"
              tabindex="0"
              aria-label="Seek"
              aria-valuemin={0}
              aria-valuemax={Math.round(track.durationSec)}
              aria-valuenow={Math.round(displaySec)}
              aria-valuetext={`${formatTime(displaySec)} of ${formatTime(track.durationSec)}`}
              onpointerdown={onScrubDown}
              onpointermove={onScrubMove}
              onpointerup={onScrubUp}
              onpointercancel={onScrubUp}
              onkeydown={onScrubKey}
            >
              <div bind:this={scrubTrackEl} class="spotibai-fs-bar" style:--progress={progress}>
                <div class="spotibai-fs-bar-fill"></div>
                <div class="spotibai-fs-bar-thumb"></div>
              </div>
            </div>
            <div class="spotibai-fs-times">
              <span>{formatTime(displaySec)}</span>
              <span class="spotibai-fs-source-chip">Spotify</span>
              <span>-{formatTime(Math.max(0, track.durationSec - displaySec))}</span>
            </div>
          </div>

          <div class="spotibai-fs-transport">
            <button
              type="button"
              class="spotibai-fs-toggle"
              aria-label={track.shuffle ? "Disable shuffle" : "Enable shuffle"}
              aria-pressed={track.shuffle}
              onclick={() => {
                spotifyControls.toggleShuffle();
                window.setTimeout(syncState, 100);
              }}
            >
              <Shuffle size={20} />
            </button>

            <button type="button" class="spotibai-fs-skip" aria-label="Previous" onclick={() => skipTo(-1)}>
              <SkipBack size={28} fill="currentColor" strokeWidth={1.6} />
            </button>

            <button
              type="button"
              class="spotibai-fs-play"
              class:is-playing={track.playing}
              aria-label={track.playing ? "Pause" : "Play"}
              onclick={() => {
                spotifyControls.togglePlay();
                window.setTimeout(syncState, 80);
              }}
            >
              <svg class="spotibai-fs-disc spotibai-fs-disc-round" viewBox="0 0 100 100" aria-hidden="true">
                <circle cx="50" cy="50" r="46" fill="currentColor" />
              </svg>
              <svg class="spotibai-fs-disc spotibai-fs-disc-wavy" viewBox="0 0 100 100" aria-hidden="true">
                <path d={WAVY_DISC_PATH} fill="currentColor" />
              </svg>
              <span class="spotibai-fs-play-icon" data-hidden={track.playing || undefined}>
                <Play size={30} fill="currentColor" class="spotibai-fs-play-offset" />
              </span>
              <span class="spotibai-fs-play-icon" data-hidden={!track.playing || undefined}>
                <Pause size={30} fill="currentColor" />
              </span>
            </button>

            <button type="button" class="spotibai-fs-skip" aria-label="Next" onclick={() => skipTo(1)}>
              <SkipForward size={28} fill="currentColor" strokeWidth={1.6} />
            </button>

            <button
              type="button"
              class="spotibai-fs-toggle"
              aria-label={
                track.repeat === "one"
                  ? "Repeat one"
                  : track.repeat === "all"
                    ? "Repeat all"
                    : "Enable repeat"
              }
              aria-pressed={track.repeat !== "off"}
              onclick={() => {
                spotifyControls.cycleRepeat();
                window.setTimeout(syncState, 100);
              }}
            >
              {#if track.repeat === "one"}
                <Repeat1 size={20} />
              {:else}
                <Repeat size={20} />
              {/if}
            </button>
          </div>
        </div>
      </section>

      <FullscreenLyrics
        {showLyrics}
        {lyricsLoading}
        {lyricsSynced}
        {lyricLines}
        {lyricActiveIndex}
        {lyricMessage}
        bind:lyricsListEl
        onUserScroll={() => (userScrolledLyricsUntil = Date.now() + 4000)}
        onSeekMs={(ms) => {
          userScrolledLyricsUntil = 0;
          seekDirect(ms / 1000);
        }}
      />
    </div>

    <footer class="spotibai-fs-bottom">
      <div class="spotibai-fs-vol">
        <button
          type="button"
          class="spotibai-fs-corner"
          aria-label={track.muted ? "Unmute" : "Mute"}
          onclick={() => {
            spotifyControls.toggleMute();
            window.setTimeout(syncState, 100);
          }}
        >
          {#if track.muted || track.volume === 0}
            <VolumeX size={19} />
          {:else if track.volume < 0.5}
            <Volume1 size={19} />
          {:else}
            <Volume2 size={19} />
          {/if}
        </button>
        <input
          type="range"
          min="0"
          max="1"
          step="0.01"
          value={track.muted ? 0 : track.volume}
          aria-label="Volume"
          oninput={(e) => {
            const v = Number((e.currentTarget as HTMLInputElement).value);
            track = { ...track, volume: v, muted: v === 0 };
            if (prevSnapshot) prevSnapshot = { ...prevSnapshot, volume: v, muted: v === 0 };
            spotifyControls.setVolume(v);
          }}
        />
      </div>

      <button
        type="button"
        class="spotibai-fs-corner spotibai-fs-lyrics-btn"
        aria-label="Spotify lyrics"
        aria-pressed={showLyrics}
        title="Lyrics (Spotify)"
        onclick={toggleLyrics}
      >
        <MessageSquareQuote size={19} />
      </button>
    </footer>
  </div>
{/if}
