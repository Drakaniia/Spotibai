import { api, type AccountProfile, type AuthState } from "$lib/ipc";

export class AuthStore {
  signedIn = $state(false);
  account = $state<AccountProfile | null>(null);
  loginInProgress = $state(false);
  loaded = $state(false);
  busy = $state(false);
  error = $state<string | null>(null);
  #listening = false;

  #apply(state: AuthState) {
    this.signedIn = state.signedIn;
    this.account = state.account;
    this.loginInProgress = state.loginInProgress;
    this.error = state.error;
    this.loaded = true;
  }

  async init() {
    if (!this.#listening) {
      this.#listening = true;
      try {
        await api.onAuthChanged((state) => {
          this.#apply(state);
        });
      } catch {
        // Running in plain browser preview without Tauri runtime.
      }
    }
    try {
      this.#apply(await api.authGetState());
    } catch {
      this.loaded = true;
    }
  }

  async openLogin() {
    this.busy = true;
    this.error = null;
    try {
      this.#apply(await api.authOpenLogin());
    } catch (e) {
      this.loginInProgress = false;
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  async checkLogin() {
    this.busy = true;
    try {
      this.#apply(await api.authCheckLogin());
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  async cancelLogin() {
    this.busy = true;
    try {
      this.#apply(await api.authCancelLogin());
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }

  async signOut() {
    this.busy = true;
    this.error = null;
    try {
      this.#apply(await api.authSignOut());
    } catch (e) {
      this.error = String(e);
    } finally {
      this.busy = false;
    }
  }
}

export const auth = new AuthStore();
