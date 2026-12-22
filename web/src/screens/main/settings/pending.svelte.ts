// A setting shown as you put it while Rust saves it, one save at a time and the newest last. When Rust has answered
// (saved it, or said why not), what the app has shows again.

export class Pending<T> {
  /** What you put, until Rust has answered (undefined: what the app has counts). */
  now = $state.raw<T>();
  #newest = 0;
  #last: Promise<unknown> = Promise.resolve();

  /** `send` says itself what went wrong; `after` brings in what the app has now. */
  async set(value: T, send: () => Promise<unknown>, after: () => Promise<unknown>): Promise<void> {
    this.now = value;
    const mine = ++this.#newest;
    const newest = () => mine === this.#newest;
    this.#last = this.#last.then(() => (newest() ? send() : undefined));
    await this.#last;
    if (!newest()) return;
    await after();
    if (newest()) this.now = undefined;
  }
}
