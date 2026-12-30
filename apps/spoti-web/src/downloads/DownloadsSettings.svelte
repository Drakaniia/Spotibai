<script lang="ts">
  import type { DownloadQuality, DownloadsSnapshot } from "./downloadsBridge";
  import { updater } from "../updater/updater.svelte";

  interface Props {
    snapshot: DownloadsSnapshot;
    onUpdate: (patch: { quality?: DownloadQuality; concurrency?: number; saveOpusAsOgg?: boolean }) => void;
  }

  let { snapshot, onUpdate }: Props = $props();

  const updateStatusText = $derived.by(() => {
    switch (updater.status) {
      case "checking":
        return "Checking for updates…";
      case "up-to-date":
        return "Up to date";
      case "available":
        return `Update available: v${updater.availableVersion}`;
      case "downloading":
        return `Downloading v${updater.availableVersion}…${updater.progress !== null ? ` ${updater.progress}%` : ""}`;
      case "ready":
        return `v${updater.availableVersion} ready to install`;
      case "installing":
        return "Installing update…";
      case "error":
        return "Update failed";
      default:
        return null;
    }
  });
</script>

<div class="dl-settings">
  <div class="setting-group">
    <span class="setting-label">Audio quality</span>
    <div class="chip-row">
      {#each ["low", "medium", "high", "highest"] as q (q)}
        <button
          type="button"
          class="chip"
          class:active={snapshot.settings.quality === q}
          onclick={() => onUpdate({ quality: q as DownloadQuality })}
        >
          {q === "low" ? "Low (96k)" : q === "medium" ? "Medium (160k)" : q === "high" ? "High (256k)" : "Highest"}
        </button>
      {/each}
    </div>
  </div>

  <div class="setting-group">
    <span class="setting-label">Concurrent downloads</span>
    <div class="chip-row">
      {#each [1, 2, 3, 4, 5, 6] as n (n)}
        <button
          type="button"
          class="chip"
          class:active={snapshot.concurrency === n}
          onclick={() => onUpdate({ concurrency: n })}
        >
          {n}
        </button>
      {/each}
    </div>
  </div>

  <label class="toggle-row">
    <input
      type="checkbox"
      checked={snapshot.settings.saveOpusAsOgg}
      onchange={(e) =>
        onUpdate({ saveOpusAsOgg: (e.currentTarget as HTMLInputElement).checked })}
    />
    <span>Save Opus streams as <code>.ogg</code></span>
  </label>

  <div class="setting-group">
    <span class="setting-label">App updates</span>
    <div class="chip-row" style="align-items: center; justify-content: space-between; width: 100%; gap: 8px;">
      <span style="font-size: 12.5px; opacity: 0.78;">
        v{updater.currentVersion}{#if updateStatusText} · {updateStatusText}{/if}
      </span>
      {#if updater.supported}
        {#if updater.status === "available" || updater.status === "ready"}
          <button
            type="button"
            class="chip active"
            onclick={() => {
              updater.openPrompt();
              void updater.install();
            }}
          >
            Update
          </button>
        {:else if updater.status === "downloading" || updater.status === "installing"}
          <button type="button" class="chip" disabled>
            {updater.status === "downloading" ? "Downloading…" : "Installing…"}
          </button>
        {:else}
          <button
            type="button"
            class="chip"
            disabled={updater.status === "checking"}
            onclick={() => {
              void updater.check(false).then((found) => {
                if (found) updater.openPrompt();
              });
            }}
          >
            {updater.status === "checking" ? "Checking…" : "Check for updates"}
          </button>
        {/if}
      {/if}
    </div>
    {#if updater.error}
      <p role="alert" style="margin: 4px 0 0; font-size: 12px; color: #fca5a5;">{updater.error}</p>
    {/if}
  </div>
</div>
