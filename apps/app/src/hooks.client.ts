// Browser dev (no Tauri): serve IPC from in-memory mocks so every screen renders.
import type { ClientInit } from "@sveltejs/kit/hooks";

export const init: ClientInit = async () => {
  if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
    // Dynamic so the mocks and fixtures stay out of production bundles.
    const { installMockIpc } = await import("$lib/ipc/mock");
    installMockIpc();
  }
};
