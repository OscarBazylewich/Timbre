// The boxes of one page that only say something (1.7.17's QMessageBox with OK): one at a time, in order.

export interface Box {
  words: string;
  title: string;
}

class Boxes {
  #waiting = $state.raw<readonly Box[]>([]);

  /** The box shown now. */
  get shown(): Box | undefined {
    return this.#waiting[0];
  }

  say(words: string, title = "AutoEQ Studio"): void {
    this.#waiting = [...this.#waiting, { words, title }];
  }

  closed(): void {
    this.#waiting = this.#waiting.slice(1);
  }

  clear(): void {
    this.#waiting = [];
  }
}

export const boxes = new Boxes();
