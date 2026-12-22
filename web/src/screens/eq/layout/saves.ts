// What Make an EQ saves goes to Rust in the moment it changes, one call at a time and the newest last: 1.7.17 waited
// 0.4 s, and here a restart doesn't ask the page first (a quit does, for a second at most: settings\saves.ts), so a
// change that still waited would be lost. Only while the page asks for what another window saved do they wait for that
// answer (eq.svelte.ts' reload): sent before it, the page's older settings would go over the other window's. While a
// save is on its way the changes after it go together in the next one.

const busy = new Set<Promise<unknown>>();

/** When nothing of Make an EQ is on its way to a file any more: for what restarts the app, or opens a window that
 * reads the saved settings. */
export async function savesDone(): Promise<void> {
  while (busy.size) await Promise.allSettled(busy);
}

/** `send` sends what is to be saved as it is then. Each call answers with a save that began after it. */
export class Saves<Answer> {
  #send: () => Promise<Answer>;
  #now: Promise<Answer> | null = null;
  #next: Promise<Answer> | null = null;

  constructor(send: () => Promise<Answer>) {
    this.#send = send;
  }

  /** The save that ends last of those asked for; null when all are done. */
  get busy(): Promise<Answer> | null {
    return this.#next ?? this.#now;
  }

  save(): Promise<Answer> {
    if (this.#next) return this.#next;
    if (!this.#now) return this.#start();
    this.#next = this.#now.then(
      () => this.#start(),
      () => this.#start(),
    );
    return this.#next;
  }

  #start(): Promise<Answer> {
    this.#next = null;
    const now = this.#send();
    this.#now = now;
    busy.add(now);
    const end = () => {
      busy.delete(now);
      if (this.#now === now) this.#now = null;
    };
    now.then(end, end);
    return now;
  }
}
