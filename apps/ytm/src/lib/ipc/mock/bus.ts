// Browser-dev event bus: pushes events to `listen()` subscribers through the mocked event plugin.
import { emit as tauriEmit } from "@tauri-apps/api/event";

export function emit(event: string, payload: unknown): void {
  void tauriEmit(event, payload);
}
