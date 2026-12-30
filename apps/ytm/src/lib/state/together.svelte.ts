import { api, type RoomView } from "$lib/ipc";

const NAME_KEY = "spotibai:together-name";
const ASK_KEY = "spotibai:together-ask";

function readStorage(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

function writeStorage(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    // Ignore storage failures.
  }
}

export function formatRoomCode(raw: string): string {
  return raw.match(/.{4}/g)?.join("-") ?? raw;
}

class TogetherState {
  view = $state<RoomView | null>(null);
  notice = $state<{ text: string; at: number } | null>(null);
  busy = $state(false);
  error = $state<string | null>(null);
  #initialized = false;

  get active(): boolean {
    return this.view !== null && this.view.phase !== "ended";
  }

  get savedName(): string {
    return readStorage(NAME_KEY) ?? "";
  }

  get savedAskToJoin(): boolean {
    return readStorage(ASK_KEY) !== "false";
  }

  async init() {
    if (this.#initialized) return;
    this.#initialized = true;
    try {
      await Promise.all([
        api.onTogetherState((v) => {
          this.view = v;
        }),
        api.onTogetherNotice((text) => {
          this.notice = { text, at: Date.now() };
        }),
      ]);
      this.view = await api.togetherGetState();
    } catch {
      this.#initialized = false;
    }
  }

  async createRoom(name: string) {
    this.busy = true;
    this.error = null;
    const clean = name.trim();
    if (clean) writeStorage(NAME_KEY, clean);
    try {
      this.view = await api.togetherCreateRoom(
        clean || "Listener",
        this.savedAskToJoin,
      );
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  async joinRoom(code: string, name: string) {
    this.busy = true;
    this.error = null;
    const clean = name.trim();
    if (clean) writeStorage(NAME_KEY, clean);
    try {
      this.view = await api.togetherJoinRoom(code, clean || "Listener");
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  async leaveRoom() {
    this.error = null;
    await api.togetherLeaveRoom();
    this.view = null;
  }

  approve(id: string) {
    void api.togetherApprove(id);
  }

  reject(id: string) {
    void api.togetherReject(id);
  }

  removeMember(id: string) {
    void api.togetherRemoveMember(id);
  }

  setAskToJoin(on: boolean) {
    writeStorage(ASK_KEY, String(on));
    void api.togetherSetAskToJoin(on);
  }

  setOpen(on: boolean) {
    void api.togetherSetOpen(on);
  }

  sendChat(text: string) {
    const trimmed = text.trim();
    if (!trimmed) return;
    void api.togetherSendChat(trimmed);
  }
}

export const together = new TogetherState();
