import { api, type CastSnapshot, type CastTarget } from "$lib/ipc";

const INITIAL: CastSnapshot = {
  scanning: false,
  connecting: false,
  devices: [],
  active: null,
  status: { state: "idle", positionMs: 0, volume: 1, mediaId: null },
  error: null,
};

class CastStore {
  snapshot = $state<CastSnapshot>(INITIAL);
  sheetOpen = $state(false);
  private initialized = false;

  get active() {
    return this.snapshot.active;
  }

  get connected() {
    return this.snapshot.active !== null;
  }

  async init() {
    if (this.initialized) return;
    this.initialized = true;
    try {
      this.snapshot = await api.castGetState();
      await api.onCastState((snap) => {
        this.snapshot = snap;
      });
    } catch {
      // Ignore when backend cast state is unavailable.
    }
  }

  openSheet() {
    this.sheetOpen = true;
    void this.scan();
  }

  closeSheet() {
    this.sheetOpen = false;
  }

  async scan() {
    try {
      await api.castScan();
    } catch (e) {
      this.snapshot = { ...this.snapshot, scanning: false, error: String(e) };
    }
  }

  async connect(target: CastTarget) {
    try {
      this.snapshot = await api.castConnect(target);
    } catch (e) {
      this.snapshot = { ...this.snapshot, connecting: false, error: String(e) };
    }
  }

  async disconnect() {
    try {
      this.snapshot = await api.castDisconnect();
    } catch (e) {
      this.snapshot = { ...this.snapshot, error: String(e) };
    }
  }

  async setVolume(level: number) {
    const clamped = Math.max(0, Math.min(1, level));
    this.snapshot = {
      ...this.snapshot,
      status: { ...this.snapshot.status, volume: clamped },
    };
    try {
      await api.castSetVolume(clamped);
    } catch {
      // Ignore transient remote volume failures.
    }
  }
}

export const cast = new CastStore();
