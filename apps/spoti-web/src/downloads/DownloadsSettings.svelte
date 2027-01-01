<script lang="ts">
  import { formatBytes, type DownloadQuality, type DownloadsSnapshot } from "./downloadsBridge";
  import { updater } from "../updater/updater.svelte";

  interface Props {
    snapshot: DownloadsSnapshot;
    onUpdate: (patch: {
      quality?: DownloadQuality;
      concurrency?: number;
      saveOpusAsOgg?: boolean;
      wifiOnly?: boolean;
      smartDownloads?: boolean;
      smartDownloadLimit?: number;
    }) => void;
    onClearCache: () => void;
    onSetDownloadsDir: (path: string | null) => void;
  }

  let { snapshot, onUpdate, onClearCache, onSetDownloadsDir }: Props = $props();

  let dirDraft = $state("");
  let editingDir = $state(false);

  const isCustomDir = $derived(
    !!snapshot.defaultDownloadsDir && snapshot.downloadsDir !== snapshot.defaultDownloadsDir,
  );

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

  <label class="toggle-row">
    <input
      type="checkbox"
      checked={!!snapshot.settings.wifiOnly}
      onchange={(e) =>
        onUpdate({ wifiOnly: (e.currentTarget as HTMLInputElement).checked })}
    />
    <span>Wi-Fi only downloads</span>
  </label>

  <div class="setting-group">
    <label class="toggle-row">
      <input
        type="checkbox"
        checked={!!snapshot.settings.smartDownloads}
        onchange={(e) =>
          onUpdate({ smartDownloads: (e.currentTarget as HTMLInputElement).checked })}
      />
      <span>Smart downloads</span>
    </label>
    {#if snapshot.settings.smartDownloads}
      <div class="chip-row">
        {#each [25, 50, 100, 200] as lim (lim)}
          <button
            type="button"
            class="chip"
            class:active={(snapshot.settings.smartDownloadLimit ?? 50) === lim}
            onclick={() => onUpdate({ smartDownloadLimit: lim })}
          >
            {lim} songs
          </button>
        {/each}
      </div>
    {/if}
  </div>

  <div class="setting-group">
    <span class="setting-label">Storage</span>
    <div class="storage-row">
      <span class="storage-meta">
        Downloads: {formatBytes(snapshot.stats.downloadsBytes)} ({snapshot.stats.downloadsCount}) ·
        Cache: {formatBytes(snapshot.stats.cacheBytes)} ({snapshot.stats.cacheCount})
      </span>
      <button
        type="button"
        class="chip"
        disabled={snapshot.stats.cacheCount === 0 && snapshot.stats.cacheBytes === 0}
        onclick={onClearCache}
      >
        Clear cache
      </button>
    </div>
    {#if snapshot.platform === "desktop"}
      {#if editingDir}
        <form
          class="dir-form"
          onsubmit={(e) => {
            e.preventDefault();
            const trimmed = dirDraft.trim();
            if (trimmed) onSetDownloadsDir(trimmed);
            editingDir = false;
          }}
        >
          <input
            type="text"
            class="add-input"
            placeholder="Absolute folder path"
            aria-label="Downloads folder path"
            bind:value={dirDraft}
          />
          <button type="submit" class="chip active">Save</button>
          <button type="button" class="chip" onclick={() => (editingDir = false)}>Cancel</button>
        </form>
      {:else}
        <div class="storage-row">
          <span class="storage-path" title={snapshot.downloadsDir}>{snapshot.downloadsDir}</span>
          <div class="dir-actions">
            <button
              type="button"
              class="chip"
              onclick={() => {
                dirDraft = snapshot.downloadsDir;
                editingDir = true;
              }}
            >
              Change folder
            </button>
            {#if isCustomDir}
              <button type="button" class="chip" onclick={() => onSetDownloadsDir(null)}>
                Reset
              </button>
            {/if}
          </div>
        </div>
      {/if}
    {/if}
  </div>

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
