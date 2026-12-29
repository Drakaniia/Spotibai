import { player } from "./player.svelte";

/** Minutes offered, besides the end of the playing song (same as Opentune). */
export const SLEEP_CHOICES = [15, 30, 45, 60, 90] as const;

class SleepTimer {
  endsAt = $state<number | null>(null);
  endOfSong = $state(false);
  now = $state(Date.now());
  #timeout = 0;
  #tick = 0;

  get active() {
    return this.endsAt !== null || this.endOfSong;
  }

  get label(): string | null {
    if (this.endOfSong) return "At the end of this song";
    if (this.endsAt === null) return null;
    return `${Math.max(1, Math.ceil((this.endsAt - this.now) / 60_000))} min left`;
  }

  set(choice: number | "end" | null) {
    clearTimeout(this.#timeout);
    clearInterval(this.#tick);
    this.endsAt = null;
    this.endOfSong = choice === "end";
    player.holdCrossfade(this.endOfSong);
    if (choice === null || choice === "end") return;
    this.endsAt = Date.now() + choice * 60_000;
    this.now = Date.now();
    this.#tick = window.setInterval(() => (this.now = Date.now()), 15_000);
    this.#timeout = window.setTimeout(() => {
      this.#pause();
      this.set(null);
    }, choice * 60_000);
  }

  /** Called by the audio layer when a song ends; true means "stay paused on the next song". */
  consumeEndOfSong(): boolean {
    if (!this.endOfSong) return false;
    this.set(null);
    return true;
  }

  #pause() {
    if (player.playing) player.toggle();
  }
}

export const sleepTimer = new SleepTimer();
