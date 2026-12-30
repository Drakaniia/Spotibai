<script lang="ts">
  interface Props {
    maximized: boolean;
    hasNav: boolean;
    barHeight: number;
    onAction: (action: "min" | "max" | "close") => void;
  }

  let { maximized, hasNav, barHeight, onAction }: Props = $props();
</script>

<div
  id="spotibai-win-controls"
  class:has-nav={hasNav}
  style:--spotibai-bar-h="{barHeight}px"
  aria-label="Window controls"
>
  <button
    type="button"
    data-spotibai-action="min"
    aria-label="Minimize"
    title="Minimize"
    onclick={(e) => {
      e.preventDefault();
      e.stopPropagation();
      onAction("min");
    }}
  >
    <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" shape-rendering="crispEdges">
      <path d="M1 6h10" />
    </svg>
  </button>

  <button
    type="button"
    data-spotibai-action="max"
    aria-label={maximized ? "Restore" : "Maximize"}
    title={maximized ? "Restore" : "Maximize"}
    onclick={(e) => {
      e.preventDefault();
      e.stopPropagation();
      onAction("max");
    }}
  >
    {#if maximized}
      <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" shape-rendering="crispEdges">
        <rect x="1.5" y="3.5" width="7" height="7" />
        <path d="M3.5 3.5V1.5h7v7H8.5" />
      </svg>
    {:else}
      <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.15" shape-rendering="crispEdges">
        <rect x="1.5" y="1.5" width="9" height="9" />
      </svg>
    {/if}
  </button>

  <button
    type="button"
    data-spotibai-action="close"
    aria-label="Close"
    title="Close"
    onclick={(e) => {
      e.preventDefault();
      e.stopPropagation();
      onAction("close");
    }}
  >
    <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.2">
      <path d="M2 2l8 8M10 2l-8 8" />
    </svg>
  </button>
</div>

<style>
  #spotibai-win-controls {
    position: fixed;
    top: 0;
    right: 0;
    z-index: 2147483647;
    display: flex;
    align-items: stretch;
    height: var(--spotibai-bar-h, 32px);
    pointer-events: auto;
    user-select: none;
    -webkit-user-select: none;
  }

  #spotibai-win-controls.has-nav::before {
    content: "";
    align-self: center;
    width: 1px;
    height: 16px;
    margin-right: 4px;
    background: rgb(246 237 233 / 0.12);
    pointer-events: none;
  }

  #spotibai-win-controls button {
    appearance: none;
    border: 0;
    margin: 0;
    padding: 0;
    width: 40px;
    height: 100%;
    background: transparent;
    color: rgb(246 237 233 / 0.62);
    display: inline-flex;
    align-items: center;
    justify-content: center;
    cursor: default;
    transition: background-color 120ms ease, color 120ms ease;
  }

  #spotibai-win-controls button:hover {
    background: rgb(246 237 233 / 0.08);
    color: #f6ede9;
  }

  #spotibai-win-controls button:active {
    background: rgb(246 237 233 / 0.14);
  }

  #spotibai-win-controls button[data-spotibai-action="close"]:hover {
    background: #e81123;
    color: #ffffff;
  }

  #spotibai-win-controls button[data-spotibai-action="close"]:active {
    background: #c50f1f;
  }

  #spotibai-win-controls button:focus-visible {
    outline: 1px solid rgba(255, 255, 255, 0.6);
    outline-offset: -2px;
  }

  #spotibai-win-controls svg {
    width: 11px;
    height: 11px;
    display: block;
    pointer-events: none;
  }

  @media (max-width: 480px) {
    #spotibai-win-controls button {
      width: 36px;
    }
    #spotibai-win-controls.has-nav::before {
      margin-right: 2px;
    }
  }
</style>
