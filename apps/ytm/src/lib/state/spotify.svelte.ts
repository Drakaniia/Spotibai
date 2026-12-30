import { api, type SpotifyAccount } from "$lib/ipc";

class SpotifyStore {
  account = $state<SpotifyAccount | null>(null);
  loaded = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  #revision = 0;

  async init() {
    await api
      .onSpotifyAccountChanged((account) => {
        this.#revision += 1;
        this.account = account;
        this.error = account.error;
      })
      .catch(() => {});
    await this.refresh();
  }

  async refresh() {
    if (this.busy) return;
    await this.#update(api.spotifyAccount);
  }

  async connect() {
    await this.#update(api.spotifyConnect);
  }

  async cancel() {
    await this.#update(api.spotifyCancel);
  }

  async disconnect() {
    await this.#update(api.spotifyDisconnect);
  }

  async #update(action: () => Promise<SpotifyAccount>) {
    this.busy = true;
    this.error = null;
    const revision = this.#revision;
    try {
      const account = await action();
      if (revision === this.#revision) {
        this.account = account;
        this.error = account.error;
      }
    } catch (error) {
      if (revision === this.#revision) this.error = String(error);
    } finally {
      this.loaded = true;
      this.busy = false;
    }
  }
}

export const spotify = new SpotifyStore();
