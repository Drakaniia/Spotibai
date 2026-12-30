<script lang="ts">
  import { Download } from "@lucide/svelte";
  import { parseReleaseNoteLines, updater } from "./updater.svelte";

  const working = $derived(
    updater.status === "downloading" || updater.status === "installing",
  );
  const noteLines = $derived(
    updater.notes ? parseReleaseNoteLines(updater.notes) : [],
  );
  const actionLabel = $derived(
    updater.status === "downloading"
      ? `Downloading… ${updater.progress ?? 0}%`
      : updater.status === "installing"
        ? "Opening installer…"
        : updater.status === "error"
          ? "Try again"
          : "Update",
  );

  function onWindowKeyDown(e: KeyboardEvent) {
    if (updater.promptOpen && e.key === "Escape" && !working) {
      e.stopPropagation();
      updater.dismissPrompt();
    }
  }
</script>

<svelte:window onkeydown={onWindowKeyDown} />

{#if updater.promptOpen}
  <div
    class="sp-upd-backdrop"
    role="dialog"
    aria-modal="true"
    aria-label="Update available"
    tabindex="-1"
  >
    <div class="sp-upd-card">
      <div class="sp-upd-head">
        <Download size={18} class="sp-upd-icon" />
        <h2>Update available</h2>
      </div>
      <p class="sp-upd-sub">
        Spotibai Spotify v{updater.availableVersion} is ready. You have v{updater.currentVersion}.
      </p>

      {#if noteLines.length > 0}
        <div class="sp-upd-notes">
          {#each noteLines as line, i (i)}
            {#if line.length === 0}
              <div class="sp-upd-gap"></div>
            {:else}
              <p>
                {#each line as seg, j (j)}
                  {#if seg.href}
                    <button
                      type="button"
                      class="sp-upd-link"
                      onclick={() => void updater.openReleasePage(seg.href)}
                    >
                      {seg.text}
                    </button>
                  {:else if seg.bold}
                    <strong>{seg.text}</strong>
                  {:else}
                    {seg.text}
                  {/if}
                {/each}
              </p>
            {/if}
          {/each}
        </div>
      {/if}

      {#if working}
        <div class="sp-upd-bar" aria-hidden="true">
          <div
            class="sp-upd-bar-fill"
            style="width: {updater.progress ?? 0}%"
          ></div>
        </div>
      {/if}

      {#if updater.error}
        <p role="alert" class="sp-upd-err">{updater.error}</p>
        <button
          type="button"
          class="sp-upd-link"
          onclick={() => void updater.openReleasePage()}
        >
          Download from GitHub
        </button>
      {/if}

      <div class="sp-upd-actions">
        <button
          type="button"
          class="sp-upd-btn sp-upd-later"
          disabled={working}
          onclick={() => updater.dismissPrompt()}
        >
          Later
        </button>
        <button
          type="button"
          class="sp-upd-btn sp-upd-primary"
          disabled={working}
          onclick={() => void updater.install()}
        >
          {actionLabel}
        </button>
      </div>
    </div>
  </div>
{/if}

<style>
  .sp-upd-backdrop {
    position: fixed;
    inset: 0;
    z-index: 10050;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 16px;
    background: rgb(0 0 0 / 0.62);
    -webkit-backdrop-filter: blur(8px);
    backdrop-filter: blur(8px);
    font-family: var(--spotibai-font, system-ui, sans-serif);
  }

  .sp-upd-card {
    width: 100%;
    max-width: 380px;
    border-radius: 18px;
    border: 1px solid var(--spotibai-line-strong, rgb(255 255 255 / 0.14));
    background: #141210;
    color: var(--spotibai-primary, #f6ede9);
    padding: 20px;
    box-shadow: 0 24px 64px rgb(0 0 0 / 0.55);
    box-sizing: border-box;
  }

  .sp-upd-head {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 10px;
  }

  .sp-upd-head :global(.sp-upd-icon) {
    color: var(--spotibai-green, #1ed760);
    flex: none;
  }

  .sp-upd-head h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 700;
    letter-spacing: -0.015em;
    color: var(--spotibai-primary, #f6ede9);
  }

  .sp-upd-sub {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.45;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.72));
  }

  .sp-upd-notes {
    margin-top: 12px;
    max-height: 168px;
    overflow-y: auto;
    overscroll-behavior: contain;
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 10px 12px;
    border-radius: 12px;
    background: rgb(255 255 255 / 0.04);
    font-size: 12px;
    line-height: 1.45;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.72));
  }

  .sp-upd-notes p {
    margin: 0;
    word-break: break-word;
  }

  .sp-upd-notes strong {
    font-weight: 600;
    color: var(--spotibai-primary, #f6ede9);
  }

  .sp-upd-gap {
    height: 4px;
  }

  .sp-upd-link {
    background: transparent;
    border: 0;
    padding: 0;
    font: inherit;
    font-size: 12px;
    color: var(--spotibai-green, #1ed760);
    text-decoration: underline;
    text-underline-offset: 2px;
    text-align: left;
    word-break: break-all;
    cursor: pointer;
  }

  .sp-upd-bar {
    margin-top: 14px;
    height: 6px;
    border-radius: 999px;
    overflow: hidden;
    background: rgb(255 255 255 / 0.12);
  }

  .sp-upd-bar-fill {
    height: 100%;
    background: var(--spotibai-green, #1ed760);
    transition: width 160ms ease;
  }

  .sp-upd-err {
    margin: 12px 0 6px;
    padding: 8px 10px;
    border-radius: 10px;
    background: rgb(239 68 68 / 0.14);
    color: #fca5a5;
    font-size: 12px;
    line-height: 1.4;
  }

  .sp-upd-actions {
    margin-top: 18px;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }

  .sp-upd-btn {
    border: 0;
    border-radius: 12px;
    padding: 8px 14px;
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    cursor: pointer;
    transition: opacity 120ms ease, color 120ms ease, background-color 120ms ease;
  }

  .sp-upd-btn:disabled {
    opacity: 0.55;
    cursor: default;
  }

  .sp-upd-later {
    background: transparent;
    color: var(--spotibai-secondary, rgb(246 237 233 / 0.72));
  }

  .sp-upd-later:hover:not(:disabled) {
    color: var(--spotibai-primary, #f6ede9);
    background: rgb(255 255 255 / 0.06);
  }

  .sp-upd-primary {
    background: var(--spotibai-green, #1ed760);
    color: var(--spotibai-green-ink, #07190e);
  }

  .sp-upd-primary:hover:not(:disabled) {
    opacity: 0.92;
  }
</style>
