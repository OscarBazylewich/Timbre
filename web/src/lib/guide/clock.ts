// A demo's time: its waits and its moves, all faster or slower with the speed, held by Pause, and over at once when the
// demo ends.

/** What a demo's code gets when the demo has ended: let it through. */
export class Stopped extends Error {
  constructor() {
    super("The demo has ended");
    this.name = "Stopped";
  }
}

interface Run {
  start: () => void;
  hold: () => void;
  stop: () => void;
}

export class Clock {
  #speed: number;
  #runs = new Set<Run>();
  #held = false;
  #stopped = false;
  #begun: (() => void) | undefined;

  /** begun: each time a wait or a move begins */
  constructor(speed = 1, begun?: () => void) {
    this.#speed = speed;
    this.#begun = begun;
  }

  get stopped(): boolean {
    return this.#stopped;
  }
  get held(): boolean {
    return this.#held;
  }

  set speed(to: number) {
    const runs = this.#held ? [] : [...this.#runs];
    for (const r of runs) r.hold();
    this.#speed = to;
    for (const r of runs) r.start();
  }

  hold(): void {
    if (this.#held || this.#stopped) return;
    this.#held = true;
    for (const r of this.#runs) r.hold();
  }

  go(): void {
    if (!this.#held || this.#stopped) return;
    this.#held = false;
    for (const r of [...this.#runs]) r.start();
  }

  stop(): void {
    if (this.#stopped) return;
    this.#stopped = true;
    for (const r of [...this.#runs]) r.stop();
    this.#runs.clear();
  }

  wait(ms: number): Promise<void> {
    let left = ms;
    let since = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    return this.#run((done) => ({
      start: () => {
        since = performance.now();
        timer = setTimeout(done, Math.max(0, left / this.#speed));
      },
      hold: () => {
        clearTimeout(timer);
        left -= (performance.now() - since) * this.#speed;
      },
    }));
  }

  /** fn(0 to 1) once a frame, for `ms`. */
  frames(ms: number, fn: (part: number) => void): Promise<void> {
    let gone = 0;
    let since = 0;
    let next = 0;
    return this.#run((done, failed) => {
      const step = () => {
        const now = performance.now();
        gone += (now - since) * this.#speed;
        since = now;
        const part = ms > 0 ? Math.min(1, gone / ms) : 1;
        try {
          fn(part);
        } catch (e) {
          failed(e);
          return;
        }
        // (fn may have ended the demo, or paused it)
        if (part >= 1) done();
        else if (!this.#stopped && !this.#held) next = requestAnimationFrame(step);
      };
      return {
        start: () => {
          since = performance.now();
          next = requestAnimationFrame(step);
        },
        hold: () => cancelAnimationFrame(next),
      };
    });
  }

  #run(make: (done: () => void, failed: (e: unknown) => void) => Omit<Run, "stop">): Promise<void> {
    this.#begun?.();
    if (this.#stopped) return Promise.reject(new Stopped());
    return new Promise<void>((resolve, reject) => {
      const over = (then: () => void) => {
        this.#runs.delete(run);
        then();
      };
      const part = make(
        () => over(resolve),
        (e) => over(() => reject(e)),
      );
      const run: Run = {
        ...part,
        stop: () => {
          part.hold();
          reject(new Stopped());
        },
      };
      this.#runs.add(run);
      if (!this.#held) run.start();
    });
  }
}

/** Slow at both ends. */
export const eased = (p: number): number => (p < 0.5 ? 2 * p * p : 1 - (2 - 2 * p) ** 2 / 2);
