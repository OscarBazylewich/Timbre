// A calculation of Rust's as the page follows it: its progress, its end, and one that was begun before this page was
// made (the window closed to the tray meanwhile). One at a time.

import { call, on } from "../../../lib/api";
import type { RunArgs } from "../../../lib/api/types/RunArgs.gen";
import type { RunEnded } from "../../../lib/api/types/RunEnded.gen";
import type { RunPayload } from "../../../lib/api/types/RunPayload.gen";
import type { RunState } from "../../../lib/api/types/RunState.gen";

export type End = { status: "done"; result: RunPayload } | { status: "cancelled" } | { status: "error"; message: string };

const lineOf = ({ message, elapsed }: Pick<RunState, "message" | "elapsed">): string =>
  message + (elapsed ? ` · ${Math.round(elapsed)} s` : "");

export class Job {
  running = $state(false);
  done = $state(0);
  total = $state(1);
  /** The gray line under the buttons, which also says how the last one ended. */
  line = $state("");
  /** The last calculation whose end the page has had. */
  seen: number;

  #ended: (end: End) => void;
  #id: number | null = null;
  /** The newest end told: it can come before the answer that says which calculation it is of. */
  #last: RunEnded | null = null;
  #offs: (() => void)[];
  #gone = false;

  constructor(seen: number, ended: (end: End) => void) {
    this.seen = seen;
    this.#ended = ended;
    this.#offs = [
      on("run-progress", (p) => {
        if (this.running && p.id === this.#id) this.#show(p);
      }),
      on("run-ended", (e) => {
        this.#last = e;
        if (this.running && e.id === this.#id) void this.#end(e);
      }),
    ];
  }

  end(): void {
    this.#gone = true;
    for (const off of this.#offs) off();
  }

  #show(state: Pick<RunState, "done" | "total" | "message" | "elapsed">): void {
    this.done = state.done;
    this.total = Math.max(1, state.total);
    this.line = lineOf(state);
  }

  /** Throws with the words of why it can't begin. */
  async start(args: RunArgs): Promise<void> {
    const { id } = await call("run_start", args);
    this.#follow(id, { done: 0, total: 1, message: "In progress…", elapsed: null });
  }

  #follow(id: number, state: Pick<RunState, "done" | "total" | "message" | "elapsed">): void {
    if (this.#gone) return;
    this.#id = id;
    this.running = true;
    this.#show(state);
    if (this.#last?.id === id) void this.#end(this.#last);
  }

  /** The calculation there is as the page opens: it goes on here, or its end is told now. */
  async resume(): Promise<void> {
    const state = await call("run_state");
    const { id, status } = state;
    if (this.#gone || this.running || id === null || id <= this.seen) return;
    if (status === "running") this.#follow(id, state);
    else await this.#end({ id, status, message: state.message }, state);
  }

  async cancel(): Promise<void> {
    await call("run_cancel");
  }

  async #end({ id, status, message }: RunEnded, known?: RunState): Promise<void> {
    if (id <= this.seen) return;
    this.seen = id;
    let end: End = status === "cancelled" ? { status } : { status: "error", message };
    if (status === "done") {
      try {
        const { result } = known ?? (await call("run_state"));
        if (result) end = { status, result };
      } catch {
        // (said as a calculation with no result is)
      }
    }
    if (this.#gone) return;
    this.running = false;
    this.line = end.status === "done" ? `Done in ${end.result.seconds} s` : end.status === "cancelled" ? "Canceled" : "";
    this.#ended(end);
  }
}
