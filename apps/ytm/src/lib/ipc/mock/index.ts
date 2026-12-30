// Browser-dev mock IPC: merges every `handlers/*.ts` registry and installs it via `mockIPC`.
import { mockIPC } from "@tauri-apps/api/mocks";

type Handler = (args: any) => unknown | Promise<unknown>;

const modules = import.meta.glob<{ handlers?: Record<string, Handler> }>(
  "./handlers/*.ts",
  {
    eager: true,
  },
);

export const registry: Record<string, Handler> = {};
for (const mod of Object.values(modules))
  Object.assign(registry, mod.handlers ?? {});

export function installMockIpc(): void {
  const missing = new Set<string>();
  mockIPC(
    async (cmd, args) => {
      const handler = registry[cmd];
      if (!handler) {
        if (!missing.has(cmd)) {
          missing.add(cmd);
          console.warn(`[mock-ipc] no handler for "${cmd}"`);
        }
        throw new Error(`mock IPC: unhandled command ${cmd}`);
      }
      return handler(args ?? {});
    },
    { shouldMockEvents: true },
  );
}
