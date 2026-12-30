<script lang="ts">
  import type { DownloadQuality, DownloadsSnapshot } from "./downloadsBridge";

  interface Props {
    snapshot: DownloadsSnapshot;
    onUpdate: (patch: { quality?: DownloadQuality; concurrency?: number; saveOpusAsOgg?: boolean }) => void;
  }

  let { snapshot, onUpdate }: Props = $props();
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
</div>
