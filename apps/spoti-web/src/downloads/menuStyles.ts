import { CONTEXT_DL_ITEM_ATTR } from "./contextMenu";
import {
  PLAYLIST_DL_BTN_ATTR,
  REPLACED_DL_ATTR,
} from "./playlistDownloadButton";

export const HOST_ID = "spotibai-downloads-host";
export const FS_HOST_ID = "spotibai-fullscreen-host";
export const UPDATE_HOST_ID = "spotibai-update-host";
export const STYLE_ID = "spotibai-downloads-menu-css";
export const MENU_ITEM_ATTR = "data-spotibai-downloads-item";
export const UPDATE_MENU_ATTR = "data-spotibai-update-item";
export const SESSION_MENU_ATTR = "data-spotibai-session-item";
export const INJECTED_MENU_SELECTOR = `button[${MENU_ITEM_ATTR}], button[${UPDATE_MENU_ATTR}], button[${SESSION_MENU_ATTR}], button[${CONTEXT_DL_ITEM_ATTR}]`;

export const MENU_CSS = `
  #${HOST_ID} {
    position: fixed;
    z-index: 9000;
    pointer-events: auto;
  }

  #${HOST_ID}[data-open="false"] {
    pointer-events: none;
  }

  #${HOST_ID}[data-open="false"] .dl-scroll {
    display: none;
  }

  #${HOST_ID}[data-open="true"] .dl-scroll {
    animation: spotibai-panel-in 200ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes spotibai-panel-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  #${HOST_ID}[data-open="false"] .dl-toast {
    position: fixed;
    left: 50%;
    bottom: 92px;
    transform: translateX(-50%);
    z-index: 9500;
    pointer-events: auto;
  }

  @media (max-width: 799px) {
    #${HOST_ID}[data-open="false"] .dl-toast {
      top: calc(var(--spotibai-header, 50px) + 10px);
      bottom: auto;
      max-width: calc(100vw - 24px);
      white-space: normal;
      text-align: center;
    }
  }

  #${HOST_ID}[data-open="false"] .dl-shell {
    display: contents;
  }

  #${HOST_ID} .mini-player {
    pointer-events: auto;
  }

  button[${MENU_ITEM_ATTR}],
  button[${UPDATE_MENU_ATTR}],
  button[${SESSION_MENU_ATTR}] {
    width: 100%;
    border: 0;
    background: transparent;
    color: #f6ede9;
    font-family: inherit;
    font-size: 14px;
    font-weight: 450;
    line-height: 20px;
    padding: 10px 8px 10px 12px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: default;
    text-align: left;
    box-sizing: border-box;
    transition: background-color 100ms ease;
  }

  button[${MENU_ITEM_ATTR}]:hover,
  button[${MENU_ITEM_ATTR}]:focus-visible,
  button[${UPDATE_MENU_ATTR}]:hover,
  button[${UPDATE_MENU_ATTR}]:focus-visible,
  button[${SESSION_MENU_ATTR}]:hover,
  button[${SESSION_MENU_ATTR}]:focus-visible,
  button[${CONTEXT_DL_ITEM_ATTR}]:hover,
  button[${CONTEXT_DL_ITEM_ATTR}]:focus-visible {
    background: rgb(246 237 233 / 0.11);
    color: #f6ede9;
    outline: none;
  }

  button[${UPDATE_MENU_ATTR}][data-ready="true"] {
    color: #1ed760;
    font-weight: 600;
  }

  button[${UPDATE_MENU_ATTR}]:disabled {
    opacity: 0.65;
  }

  .spotibai-upd-ver {
    font-size: 11px;
    opacity: 0.6;
    font-variant-numeric: tabular-nums;
  }

  /* Match Spotify Mobile Web's full-screen settings drawer typography & spacing */
  [data-spotibai-mobile-drawer="true"] button[${MENU_ITEM_ATTR}],
  [data-spotibai-mobile-drawer="true"] button[${UPDATE_MENU_ATTR}] {
    font-size: 20px;
    font-weight: 700;
    line-height: 1.3;
    letter-spacing: -0.015em;
    padding: 8px 0;
    border-radius: 8px;
    color: #f6ede9;
  }

  [data-spotibai-mobile-drawer="true"] button[${UPDATE_MENU_ATTR}][data-ready="true"] {
    color: #1ed760;
  }

  [data-spotibai-mobile-drawer="true"] .spotibai-upd-ver {
    font-size: 12px;
    font-weight: 600;
    padding: 3px 8px;
    border-radius: 999px;
    background: rgb(246 237 233 / 0.08);
    color: rgb(246 237 233 / 0.72);
    opacity: 1;
  }

  [data-spotibai-mobile-drawer="true"] .spotibai-dl-menu-badge {
    font-size: 12px;
    padding: 4px 9px;
  }

  button[${CONTEXT_DL_ITEM_ATTR}] {
    width: 100%;
    border: 0;
    background: transparent;
    color: #f6ede9;
    font-family: inherit;
    font-size: 14px;
    font-weight: 450;
    line-height: 20px;
    padding: 10px 8px 10px 12px;
    border-radius: 6px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    cursor: default;
    text-align: left;
    box-sizing: border-box;
    transition: background-color 100ms ease;
  }

  .spotibai-ctx-dl-left {
    display: flex;
    align-items: center;
    gap: 12px;
    min-width: 0;
  }

  .spotibai-dl-menu-badge {
    font-size: 11px;
    font-weight: 700;
    line-height: 1;
    padding: 3px 7px;
    border-radius: 9999px;
    background: #1ed760;
    color: #07190e;
  }

  [${REPLACED_DL_ATTR}="true"] {
    display: none !important;
  }

  button[${PLAYLIST_DL_BTN_ATTR}] {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    padding: 0;
    margin: 0;
    border: 0;
    border-radius: 9999px;
    background: transparent;
    color: rgb(255 255 255 / 0.7);
    cursor: pointer;
    flex-shrink: 0;
    transition: color 120ms ease, transform 120ms ease, opacity 120ms ease;
  }

  button[${PLAYLIST_DL_BTN_ATTR}]:hover,
  button[${PLAYLIST_DL_BTN_ATTR}]:focus-visible {
    color: #ffffff;
    transform: scale(1.04);
    outline: none;
  }

  button[${PLAYLIST_DL_BTN_ATTR}][data-state="busy"] {
    color: #1ed760;
    opacity: 0.75;
    cursor: progress;
  }

  button[${PLAYLIST_DL_BTN_ATTR}][data-state="done"] {
    color: #1ed760;
  }

  /* ---- Desktop-style Floating Profile Tooltip (Android mobile web) ---- */
  #spotibai-profile-tooltip {
    position: fixed;
    z-index: 9600;
    min-width: 212px;
    max-width: calc(100vw - 24px);
    padding: 6px;
    border-radius: 12px;
    border: 1px solid rgb(246 237 233 / 0.14);
    background: rgb(28 24 22 / 0.96);
    -webkit-backdrop-filter: saturate(180%) blur(26px);
    backdrop-filter: saturate(180%) blur(26px);
    box-shadow: 0 18px 44px rgb(0 0 0 / 0.62), inset 0 1px 0 rgb(255 255 255 / 0.06);
    display: none;
    flex-direction: column;
    gap: 2px;
    transform-origin: top right;
    box-sizing: border-box;
    font-family: var(--spotibai-font, "Spotibai DM Sans", system-ui, sans-serif);
  }

  #spotibai-profile-tooltip[data-open="true"] {
    display: flex;
    animation: spotibai-tip-pop 140ms cubic-bezier(0.22, 1, 0.36, 1) both;
  }

  @keyframes spotibai-tip-pop {
    from {
      opacity: 0;
      transform: translateY(-4px) scale(0.96);
    }
    to {
      opacity: 1;
      transform: translateY(0) scale(1);
    }
  }

  #spotibai-profile-tooltip .spotibai-tip-item {
    width: 100%;
    min-height: 40px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: #f6ede9;
    font-family: inherit;
    font-size: 14px;
    font-weight: 500;
    line-height: 20px;
    padding: 9px 10px;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    text-align: left;
    cursor: pointer;
    box-sizing: border-box;
    -webkit-tap-highlight-color: transparent;
    transition: background-color 110ms ease;
  }

  #spotibai-profile-tooltip .spotibai-tip-item:hover,
  #spotibai-profile-tooltip .spotibai-tip-item:focus-visible,
  #spotibai-profile-tooltip .spotibai-tip-item:active {
    background: rgb(246 237 233 / 0.11);
    outline: none;
  }

  #spotibai-profile-tooltip .spotibai-tip-left {
    display: flex;
    align-items: center;
    gap: 11px;
    min-width: 0;
  }

  #spotibai-profile-tooltip .spotibai-tip-left svg {
    width: 16px;
    height: 16px;
    flex-shrink: 0;
    color: rgb(246 237 233 / 0.72);
  }

  #spotibai-profile-tooltip .spotibai-tip-sep {
    height: 1px;
    margin: 4px 6px;
    background: rgb(246 237 233 / 0.1);
  }

  /* ---- Restyled Spotify 3-Dots Menu -> Compact Floating Tooltip ---- */
  [data-spotibai-drawer-proxy="true"] {
    position: fixed !important;
    left: -9999px !important;
    opacity: 0 !important;
    pointer-events: none !important;
  }

  [data-spotibai-tooltip-backdrop="true"] {
    background: rgb(0 0 0 / 0.36) !important;
    backdrop-filter: none !important;
    -webkit-backdrop-filter: none !important;
  }

  [data-spotibai-floating-tooltip="true"] {
    position: fixed !important;
    inset-block-end: auto !important;
    margin: 0 !important;
    padding: 6px !important;
    height: auto !important;
    max-height: min(65dvh, 460px) !important;
    overflow-y: auto !important;
    border-radius: 14px !important;
    border: 1px solid rgb(246 237 233 / 0.14) !important;
    background: rgb(28 24 22 / 0.96) !important;
    -webkit-backdrop-filter: saturate(180%) blur(26px) !important;
    backdrop-filter: saturate(180%) blur(26px) !important;
    box-shadow: 0 18px 44px rgb(0 0 0 / 0.64), inset 0 1px 0 rgb(255 255 255 / 0.06) !important;
    transform: none !important;
    animation: spotibai-tip-pop 140ms cubic-bezier(0.22, 1, 0.36, 1) both !important;
    z-index: 9550 !important;
  }

  [data-spotibai-floating-tooltip="true"] [role="menuitem"],
  [data-spotibai-floating-tooltip="true"] ul li > :is(button, a) {
    min-height: 40px !important;
    padding: 8px 10px !important;
    border-radius: 8px !important;
    font-size: 14px !important;
    color: #f6ede9 !important;
  }

  [data-spotibai-floating-tooltip="true"] [role="menuitem"]:active,
  [data-spotibai-floating-tooltip="true"] ul li > :is(button, a):active {
    background: rgb(246 237 233 / 0.11) !important;
  }
`;
