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

  // Plain non-reactive snapshots prevent $effect dependency cycles.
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
    if (nextIdx !== lyricActiveIndex) {
      lyricActiveIndex = nextIdx;
    }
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
        const lineEl = lyricsListEl?.querySelector<HTMLElement>(
          `[data-lyric-index="${nextIdx}"]`,
        );
        lineEl?.scrollIntoView({
          behavior: instant ? "instant" : "smooth",
          block: "center",
        });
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
    lyricActiveIndex = res.synced
      ? findActiveSyncedLine(res.lines, displaySec * 1000)
      : -1;
    if (showLyrics && res.synced && lyricActiveIndex >= 0) {
      updateActiveLyric(displaySec);
    }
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

    // Prefetch lyrics while fullscreen is open so opening the lyrics drawer is instant.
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
    const anchor = document.querySelector<HTMLAnchorElement>(
      `a[href="${CSS.escape(href)}"]`,
    );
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
      prevSnapshot = {
        ...prevSnapshot,
        positionSec: clamped,
        sampledAtMs: performance.now(),
      };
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

  // React to external open/close changes with animated mount/unmount.
  $effect(() => {
    if (open) {
      untrack(() => {
        window.clearTimeout(closeTimer);
        closing = false;
        rendered = true;
        syncState();
      });
      // 80ms tick keeps scrubber and synced lyrics responsive without rAF churn.
      const interval = window.setInterval(syncState, 80);
      return () => window.clearInterval(interval);
    } else {
      untrack(() => {
        if (rendered && !closing) {
          requestClose();
        }
      });
    }
  });

  const progress = $derived(
    track.durationSec > 0
      ? Math.min(1, Math.max(0, displaySec / track.durationSec))
      : 0,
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

    <!-- Single exit button on the left side; empty right slot keeps heading centered -->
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
                      <button
                        type="button"
                        class="spotibai-fs-title"
                        onclick={() => navigateTo(track.albumHref)}
                      >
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
                            <button
                              type="button"
                              onclick={() => navigateTo(artist.href)}
                            >
                              {artist.name}
                            </button>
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
              <div
                bind:this={scrubTrackEl}
                class="spotibai-fs-bar"
                style:--progress={progress}
              >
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

            <button
              type="button"
              class="spotibai-fs-skip"
              aria-label="Previous"
              onclick={() => skipTo(-1)}
            >
              <SkipBack size={28} fill="currentColor" strokeWidth={1.6} />
            </button>

            <!-- Pure CSS rotating wavy circle (matches apps/ytm MorphPlayButton with zero JS rAF loop) -->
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

            <button
              type="button"
              class="spotibai-fs-skip"
              aria-label="Next"
              onclick={() => skipTo(1)}
            >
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
              onwheel={() => (userScrolledLyricsUntil = Date.now() + 4000)}
              ontouchmove={() => (userScrolledLyricsUntil = Date.now() + 4000)}
            >
              {#each lyricLines as line, idx (line.id)}
                {#if lyricsSynced}
                  <button
                    type="button"
                    data-lyric-index={idx}
                    class="spotibai-fs-lyric-line"
                    class:is-active={idx === lyricActiveIndex}
                    class:is-past={lyricActiveIndex >= 0 && idx < lyricActiveIndex}
                    onclick={() => {
                      userScrolledLyricsUntil = 0;
                      seekDirect(line.startTimeMs / 1000);
                    }}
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

<style>
  .spotibai-fs {
    position: fixed;
    inset: 0;
    z-index: 2147483640;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    isolation: isolate;
    background: #141211;
    color: var(--spotibai-primary, #f6ede9);
    font-family: var(--spotibai-font, "Spotibai DM Sans", system-ui, sans-serif);
    --art: min(84vw, calc(100dvh - 340px), 420px);
    animation: spotibai-fs-enter 260ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  .spotibai-fs.is-closing {
    pointer-events: none;
    animation: spotibai-fs-exit 260ms cubic-bezier(0.4, 0, 1, 1) forwards;
  }

  .spotibai-fs :where(*, *::before, *::after) {
    box-sizing: border-box;
  }

  /* Use :where() so component button styles always beat the reset. */
  .spotibai-fs :where(button) {
    font-family: inherit;
    border: 0;
    background: none;
    color: inherit;
    cursor: pointer;
    padding: 0;
    -webkit-tap-highlight-color: transparent;
    touch-action: manipulation;
  }

  .spotibai-fs :is(button, [role="slider"], input[type="range"]):focus-visible {
    outline: 2px solid var(--spotibai-green, #1ed760);
    outline-offset: 2px;
  }

  @keyframes spotibai-fs-enter {
    from {
      opacity: 0;
      transform: translateY(24px) scale(0.985);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  @keyframes spotibai-fs-exit {
    from {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
    to {
      opacity: 0;
      transform: translateY(32px) scale(0.975);
    }
  }

  /* ---- Lightweight GPU-Composited Artwork Backdrop ---- */
  .spotibai-fs-bg {
    position: absolute;
    inset: 0;
    z-index: -1;
    background: linear-gradient(155deg, #221d1b, #11100f);
    overflow: hidden;
  }
  .spotibai-fs-art-bg {
    position: absolute;
    inset: -14%;
    background: var(--spotibai-fs-art) center / cover no-repeat;
    filter: blur(80px) saturate(1.48) brightness(0.48);
    transform: translateZ(0);
    opacity: 0.92;
  }
  .spotibai-fs-vignette {
    position: absolute;
    inset: 0;
    background:
      radial-gradient(circle at 50% 40%, rgb(0 0 0 / 0.06), rgb(0 0 0 / 0.56) 85%),
      linear-gradient(180deg, rgb(0 0 0 / 0.28), transparent 22%, transparent 72%, rgb(0 0 0 / 0.42));
  }

  /* ---- Top Bar ---- */
  .spotibai-fs-top {
    display: grid;
    grid-template-columns: 44px minmax(0, 1fr) 44px;
    align-items: center;
    padding: max(20px, env(safe-area-inset-top, 0px)) clamp(18px, 3vw, 32px) 8px;
    gap: 12px;
    flex: none;
  }
  .spotibai-fs-from {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    min-width: 0;
    gap: 2px;
  }
  .spotibai-fs-from span {
    font-size: 11px;
    font-weight: 500;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .spotibai-fs-from button,
  .spotibai-fs-from strong {
    max-width: min(56vw, 440px);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: 650;
    color: var(--spotibai-primary, #f6ede9);
  }
  .spotibai-fs-from button:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .spotibai-fs-corner {
    position: relative;
    width: 38px;
    height: 38px;
    border-radius: 999px;
    display: inline-grid;
    place-items: center;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
    transition: background-color 140ms ease, color 140ms ease, transform 120ms ease;
  }
  .spotibai-fs-corner:hover {
    background: rgb(246 237 233 / 0.1);
    color: var(--spotibai-primary, #f6ede9);
  }
  .spotibai-fs-corner:active {
    transform: scale(0.92);
  }
  .spotibai-fs-lyrics-btn[aria-pressed="true"] {
    color: var(--spotibai-primary, #f6ede9);
    background: rgb(246 237 233 / 0.14);
  }
  .spotibai-fs-lyrics-btn[aria-pressed="true"]::after {
    content: "";
    position: absolute;
    bottom: 4px;
    width: 4px;
    height: 4px;
    border-radius: 999px;
    background: var(--spotibai-green, #1ed760);
  }

  /* ---- Main Stage ---- */
  .spotibai-fs-stage {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 8px 24px 12px;
    gap: 0;
    transition: gap 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .spotibai-fs-stage[data-lyrics="true"] {
    gap: clamp(28px, 4.5vw, 58px);
  }

  .spotibai-fs-player {
    display: flex;
    flex-direction: column;
    min-width: 0;
    flex: 0 1 var(--art);
    width: var(--art);
    transition:
      flex-basis 420ms cubic-bezier(0.22, 1, 0.36, 1),
      width 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-player {
    flex-basis: clamp(300px, 38vw, 410px);
    width: clamp(300px, 38vw, 410px);
  }
  .spotibai-fs-hero {
    display: contents;
  }

  .spotibai-fs-cover {
    position: relative;
    width: 100%;
    aspect-ratio: 1;
    border-radius: 28px;
    transition: scale 380ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .spotibai-fs-cover.is-paused {
    scale: 0.92;
  }
  .spotibai-fs-cover-inner {
    position: relative;
    width: 100%;
    height: 100%;
    border-radius: inherit;
  }
  .spotibai-fs-cover-inner.slide-next {
    animation: spotibai-fs-slide-in 280ms cubic-bezier(0.2, 0, 0, 1) both;
    --slide-from: 20%;
  }
  .spotibai-fs-cover-inner.slide-prev {
    animation: spotibai-fs-slide-in 280ms cubic-bezier(0.2, 0, 0, 1) both;
    --slide-from: -20%;
  }
  @keyframes spotibai-fs-slide-in {
    from {
      opacity: 0;
      translate: var(--slide-from, 20%) 0;
    }
  }
  .spotibai-fs-glow {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
    transform: translateY(12px) scale(0.96);
    filter: blur(28px) saturate(1.8);
    opacity: 0.42;
    z-index: -1;
    pointer-events: none;
  }
  .spotibai-fs-img {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 100%;
    border-radius: inherit;
    object-fit: cover;
    display: block;
    background: rgb(255 255 255 / 0.08);
    box-shadow:
      0 18px 48px rgb(0 0 0 / 0.44),
      inset 0 0 0 1px rgb(255 255 255 / 0.12);
  }
  .spotibai-fs-cover-empty {
    width: 100%;
    height: 100%;
    border-radius: inherit;
    display: grid;
    place-items: center;
    font-size: 72px;
    color: var(--spotibai-tertiary, rgb(246 237 233 / 0.44));
    background: rgb(246 237 233 / 0.06);
    border: 1px solid rgb(246 237 233 / 0.1);
  }

  /* ---- Metadata ---- */
  .spotibai-fs-meta {
    margin-top: clamp(20px, 3vh, 30px);
    min-width: 0;
  }
  .spotibai-fs-meta-inner {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
    animation: spotibai-fs-swap 240ms cubic-bezier(0.2, 0, 0, 1) both;
  }
  @keyframes spotibai-fs-swap {
    from {
      opacity: 0;
      translate: 0 6px;
    }
  }
  .spotibai-fs-titles {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .spotibai-fs-title {
    display: block;
    width: fit-content;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 20px;
    line-height: 25px;
    font-weight: 650;
    letter-spacing: -0.02em;
    color: var(--spotibai-primary, #f6ede9);
    text-align: left;
  }
  button.spotibai-fs-title:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .spotibai-fs-artist {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 16px;
    line-height: 21px;
    font-weight: 500;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .spotibai-fs-artist button:hover {
    color: var(--spotibai-primary, #f6ede9);
    text-decoration: underline;
    text-underline-offset: 3px;
  }

  .spotibai-fs-like {
    flex: none;
    width: 38px;
    height: 38px;
    border-radius: 999px;
    background: rgb(246 237 233 / 0.1);
    color: var(--spotibai-primary, #f6ede9);
    display: grid;
    place-items: center;
    transition: background-color 140ms ease, color 140ms ease, transform 120ms ease;
  }
  .spotibai-fs-like:hover {
    background: rgb(246 237 233 / 0.18);
  }
  .spotibai-fs-like:active {
    transform: scale(0.9);
  }
  .spotibai-fs-like.is-liked {
    color: var(--spotibai-green, #1ed760);
  }
  .spotibai-fs-like.is-burst :global(svg) {
    animation: spotibai-fs-pop 420ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  @keyframes spotibai-fs-pop {
    0% { scale: 0.5; }
    55% { scale: 1.25; }
    100% { scale: 1; }
  }

  /* ---- Clean Flat Progress Bar ---- */
  .spotibai-fs-controls {
    min-width: 0;
  }
  .spotibai-fs-scrub {
    margin-top: 14px;
  }
  .spotibai-fs-scrub-hit {
    height: 24px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;
  }
  .spotibai-fs-bar {
    position: relative;
    width: 100%;
    height: 4px;
    border-radius: 999px;
    background: rgb(246 237 233 / 0.18);
    transition: height 140ms ease;
  }
  .spotibai-fs-scrub-hit:hover .spotibai-fs-bar,
  .spotibai-fs-scrub[data-dragging] .spotibai-fs-bar {
    height: 7px;
  }
  .spotibai-fs-bar-fill {
    position: absolute;
    inset-block: 0;
    left: 0;
    width: calc(var(--progress, 0) * 100%);
    border-radius: inherit;
    background: rgb(246 237 233 / 0.85);
    transition: background-color 120ms ease;
  }
  .spotibai-fs-scrub-hit:hover .spotibai-fs-bar-fill,
  .spotibai-fs-scrub[data-dragging] .spotibai-fs-bar-fill {
    background: var(--spotibai-green, #1ed760);
  }
  .spotibai-fs-bar-thumb {
    position: absolute;
    top: 50%;
    left: calc(var(--progress, 0) * 100%);
    width: 12px;
    height: 12px;
    border-radius: 999px;
    background: var(--spotibai-primary, #f6ede9);
    box-shadow: 0 2px 8px rgb(0 0 0 / 0.4);
    transform: translate(-50%, -50%) scale(0);
    transition: transform 140ms ease;
    pointer-events: none;
  }
  .spotibai-fs-scrub-hit:hover .spotibai-fs-bar-thumb,
  .spotibai-fs-scrub[data-dragging] .spotibai-fs-bar-thumb {
    transform: translate(-50%, -50%) scale(1);
  }

  .spotibai-fs-times {
    display: grid;
    grid-template-columns: 1fr auto 1fr;
    align-items: center;
    margin-top: 2px;
    font-size: 11.5px;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }
  .spotibai-fs-times > :last-child {
    text-align: right;
  }
  .spotibai-fs-source-chip {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    padding: 2px 8px;
    border-radius: 999px;
    background: rgb(246 237 233 / 0.08);
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
  }

  /* ---- Transport Row + Rotating Wavy Circle ---- */
  .spotibai-fs-transport {
    margin: clamp(10px, 1.8vh, 18px) auto 0;
    width: min(100%, 315px);
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .spotibai-fs-toggle,
  .spotibai-fs-skip {
    position: relative;
    display: grid;
    place-items: center;
    border-radius: 999px;
    transition: background-color 120ms ease, color 120ms ease, transform 110ms ease;
  }
  .spotibai-fs-toggle {
    width: 38px;
    height: 38px;
    color: var(--spotibai-tertiary, rgb(246 237 233 / 0.48));
  }
  .spotibai-fs-toggle:hover {
    color: var(--spotibai-primary, #f6ede9);
    background: rgb(246 237 233 / 0.08);
  }
  .spotibai-fs-toggle[aria-pressed="true"] {
    color: var(--spotibai-primary, #f6ede9);
  }
  .spotibai-fs-toggle[aria-pressed="true"]::after {
    content: "";
    position: absolute;
    bottom: 2px;
    width: 4px;
    height: 4px;
    border-radius: 999px;
    background: var(--spotibai-green, #1ed760);
  }
  .spotibai-fs-skip {
    width: 48px;
    height: 48px;
    color: var(--spotibai-primary, #f6ede9);
  }
  .spotibai-fs-skip:hover {
    background: rgb(246 237 233 / 0.08);
  }
  .spotibai-fs-toggle:active,
  .spotibai-fs-skip:active {
    transform: scale(0.9);
  }

  .spotibai-fs-play {
    position: relative;
    width: 68px;
    height: 68px;
    display: grid;
    place-items: center;
    border-radius: 999px;
    color: var(--spotibai-green, #1ed760);
    filter: drop-shadow(0 8px 22px rgb(30 215 96 / 0.3));
    transition: transform 150ms cubic-bezier(0.22, 1, 0.36, 1), filter 150ms ease;
  }
  .spotibai-fs-play:hover {
    filter: brightness(1.08) drop-shadow(0 10px 26px rgb(30 215 96 / 0.38));
    transform: scale(1.04);
  }
  .spotibai-fs-play:active {
    transform: scale(0.92);
  }
  .spotibai-fs-disc {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    transition: opacity 240ms ease, scale 260ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .spotibai-fs-disc-round {
    opacity: 1;
    scale: 1;
  }
  .spotibai-fs-disc-wavy {
    opacity: 0;
    scale: 0.92;
    animation: spotibai-fs-turn 14s linear infinite paused;
  }
  .spotibai-fs-play.is-playing .spotibai-fs-disc-round {
    opacity: 0;
    scale: 0.92;
  }
  .spotibai-fs-play.is-playing .spotibai-fs-disc-wavy {
    opacity: 1;
    scale: 1;
    animation-play-state: running;
  }
  @keyframes spotibai-fs-turn {
    to {
      rotate: 360deg;
    }
  }
  .spotibai-fs-play-icon {
    position: absolute;
    display: grid;
    place-items: center;
    color: var(--spotibai-green-ink, #07190e);
    transition:
      opacity 200ms ease,
      scale 260ms cubic-bezier(0.22, 1, 0.36, 1),
      rotate 260ms cubic-bezier(0.22, 1, 0.36, 1);
  }
  .spotibai-fs-play-icon[data-hidden] {
    opacity: 0;
    scale: 0.6;
    rotate: -36deg;
  }
  .spotibai-fs-play :global(.spotibai-fs-play-offset) {
    transform: translateX(2px);
  }

  /* ---- Spotify Lyrics Side Panel ---- */
  .spotibai-fs-lyrics {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    height: min(68dvh, 560px);
    padding: 4px 0;
    overflow: hidden;
    flex: 0 0 0px;
    max-width: 0px;
    opacity: 0;
    transform: translate3d(28px, 0, 0) scale(0.985);
    pointer-events: none;
    visibility: hidden;
    transition:
      flex-basis 420ms cubic-bezier(0.22, 1, 0.36, 1),
      max-width 420ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 260ms cubic-bezier(0.22, 1, 0.36, 1),
      transform 400ms cubic-bezier(0.22, 1, 0.36, 1),
      visibility 0ms linear 420ms;
  }
  .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-lyrics {
    flex: 0 1 clamp(300px, 42vw, 500px);
    max-width: 500px;
    opacity: 1;
    transform: translate3d(0, 0, 0) scale(1);
    pointer-events: auto;
    visibility: visible;
    transition:
      flex-basis 420ms cubic-bezier(0.22, 1, 0.36, 1),
      max-width 420ms cubic-bezier(0.22, 1, 0.36, 1),
      opacity 320ms cubic-bezier(0.22, 1, 0.36, 1) 80ms,
      transform 420ms cubic-bezier(0.22, 1, 0.36, 1) 30ms,
      visibility 0ms linear 0ms;
  }
  /* Fixed inner width prevents lyric lines from re-wrapping while the panel slides open/closed. */
  .spotibai-fs-lyrics-inner {
    flex: 1;
    min-height: 0;
    width: clamp(300px, 42vw, 500px);
    display: flex;
    flex-direction: column;
  }
  .spotibai-fs-side-empty {
    font-size: 15px;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.62));
    margin: 0;
  }

  .spotibai-fs-lyrics-list {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 36px 8px 96px 2px;
    mask-image: linear-gradient(
      180deg,
      transparent 0%,
      #000 12%,
      #000 84%,
      transparent 100%
    );
    scrollbar-width: none;
  }
  .spotibai-fs-lyrics-list::-webkit-scrollbar {
    display: none;
  }
  .spotibai-fs-lyric-line {
    margin: 0;
    text-align: left;
    font-size: clamp(22px, 2.5vw, 30px);
    line-height: 1.28;
    font-weight: 700;
    letter-spacing: -0.025em;
    color: rgb(246 237 233 / 0.42);
    transform-origin: left center;
    transition: color 180ms ease, transform 220ms cubic-bezier(0.22, 1, 0.36, 1), opacity 180ms ease;
  }
  button.spotibai-fs-lyric-line:hover {
    color: rgb(246 237 233 / 0.78);
  }
  .spotibai-fs-lyric-line.is-past {
    color: rgb(246 237 233 / 0.3);
  }
  .spotibai-fs-lyric-line.is-active {
    color: #fff;
    transform: scale(1.03);
  }
  .spotibai-fs-lyric-line.is-unsynced {
    color: rgb(246 237 233 / 0.88);
    cursor: default;
  }

  /* ---- Bottom Corner Controls ---- */
  .spotibai-fs-bottom {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 4px clamp(18px, 3vw, 32px) max(18px, env(safe-area-inset-bottom, 0px));
    flex: none;
  }
  .spotibai-fs-vol {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .spotibai-fs-vol input[type="range"] {
    width: 96px;
    height: 4px;
    accent-color: var(--spotibai-green, #1ed760);
    cursor: pointer;
    opacity: 0.8;
    transition: opacity 140ms ease;
  }
  .spotibai-fs-vol:hover input[type="range"] {
    opacity: 1;
  }

  /* ---- Responsive Mobile Layout ---- */
  @media (max-width: 799px), (hover: none) {
    .spotibai-fs-bar-thumb {
      transform: translate(-50%, -50%) scale(0.85);
    }
  }

  @media (max-width: 799px) {
    .spotibai-fs {
      --art: clamp(150px, min(80vw, calc(100dvh - 350px)), 420px);
    }
    .spotibai-fs-top {
      padding: calc(14px + env(safe-area-inset-top, 0px)) clamp(14px, 3vw, 24px) 6px;
    }
    .spotibai-fs-corner,
    .spotibai-fs-like,
    .spotibai-fs-toggle {
      width: 44px;
      height: 44px;
    }
    .spotibai-fs-stage {
      padding: 4px 18px 8px;
    }
    .spotibai-fs-meta {
      margin-top: clamp(14px, 2.4vh, 24px);
    }
    .spotibai-fs-title {
      font-size: clamp(18px, 5vw, 21px);
    }
    .spotibai-fs-scrub {
      margin-top: 10px;
    }
    .spotibai-fs-scrub-hit {
      height: 36px;
    }
    .spotibai-fs-bottom {
      padding: 4px clamp(14px, 3vw, 24px) max(14px, env(safe-area-inset-bottom, 0px));
    }
    .spotibai-fs-lyrics {
      display: none;
    }
    .spotibai-fs-stage[data-lyrics="true"] {
      display: grid;
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: auto minmax(0, 1fr) auto;
      gap: 12px;
      align-items: stretch;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-player {
      display: contents;
      width: auto;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-hero {
      grid-row: 1;
      display: flex;
      align-items: center;
      gap: 12px;
      min-width: 0;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-cover {
      width: 56px;
      flex: none;
      border-radius: 12px;
      scale: 1 !important;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-meta {
      margin-top: 0;
      flex: 1;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-lyrics {
      grid-row: 2;
      display: flex;
      flex: none;
      max-width: none;
      width: auto;
      height: auto;
      opacity: 1;
      transform: none;
      visibility: visible;
      pointer-events: auto;
      transition: none;
      animation: spotibai-fs-swap 280ms cubic-bezier(0.22, 1, 0.36, 1) both;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-lyrics-inner {
      width: 100%;
    }
    .spotibai-fs-lyrics-list {
      padding: 16px 4px 48px 2px;
      gap: 12px;
    }
    .spotibai-fs-stage[data-lyrics="true"] .spotibai-fs-controls {
      grid-row: 3;
    }
    .spotibai-fs-lyric-line {
      font-size: clamp(18px, 5vw, 22px);
    }
    .spotibai-fs-vol input[type="range"] {
      display: none;
    }
  }

  @media (max-width: 360px) {
    .spotibai-fs-stage {
      padding-inline: 14px;
    }
    .spotibai-fs-play {
      width: 60px;
      height: 60px;
    }
    .spotibai-fs-skip {
      width: 44px;
      height: 44px;
    }
  }

  @media (max-height: 620px) and (max-width: 799px) {
    .spotibai-fs {
      --art: clamp(120px, calc(100dvh - 305px), 240px);
    }
    .spotibai-fs-top {
      padding-top: calc(8px + env(safe-area-inset-top, 0px));
      padding-bottom: 2px;
    }
    .spotibai-fs-meta {
      margin-top: 10px;
    }
    .spotibai-fs-scrub {
      margin-top: 6px;
    }
    .spotibai-fs-transport {
      margin-top: 6px;
    }
    .spotibai-fs-play {
      width: 58px;
      height: 58px;
    }
    .spotibai-fs-bottom {
      padding-bottom: max(8px, env(safe-area-inset-bottom, 0px));
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .spotibai-fs,
    .spotibai-fs.is-closing,
    .spotibai-fs-stage,
    .spotibai-fs-player,
    .spotibai-fs-cover,
    .spotibai-fs-cover-inner,
    .spotibai-fs-meta-inner,
    .spotibai-fs-like.is-burst :global(svg),
    .spotibai-fs-lyrics,
    .spotibai-fs-play,
    .spotibai-fs-disc,
    .spotibai-fs-disc-wavy,
    .spotibai-fs-play-icon,
    .spotibai-fs-bar,
    .spotibai-fs-bar-thumb,
    .spotibai-fs-lyric-line {
      animation: none !important;
      transition: none !important;
    }
  }
</style>
