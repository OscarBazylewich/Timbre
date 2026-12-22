// A stand-in for Rust's tracer session in the page's tests: it answers the 18 commands with the states that the real
// session gives (states.json, which a Rust test keeps the same: studio's tests\trace_window\page_states.rs), and a
// test changes them as the session would. What the session itself decides is tested in Rust.

import type { Args } from "../../src/lib/api/maps";
import { also, called } from "../../src/lib/api/mock";
import type { TraceAnswer } from "../../src/lib/api/types/TraceAnswer.gen";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import type { Step } from "../../src/screens/tracer/tracer.svelte";
import states from "./states.json";

export const STATES = states as unknown as Record<"empty" | "opened" | "traced" | "website", TraceState>;

type Change = Partial<TraceState>;
type Says = Partial<Omit<TraceAnswer, "state">>;
/** What a command does in a test: the state's change, and what the answer says. */
type Does<K extends Step> = (args: Args<K>, state: TraceState) => (Change & { says?: Says }) | void;

const STEPS: Step[] = [
  "trace_load",
  "trace_state",
  "trace_set",
  "trace_line",
  "trace_tool",
  "trace_auto",
  "trace_curve",
  "trace_edit",
  "trace_detect",
  "trace_read_labels",
  "trace_auto_read",
  "trace_add",
  "trace_save_txt",
  "trace_remove_image",
  "trace_sample",
  "trace_keep",
  "trace_put_back",
];

export class Stand {
  state: TraceState;
  /** The pixels of a picture, by its number; none: a list that is no picture (jsdom draws none). */
  pixels: (picture: number) => number[] = () => [0];
  /** The session has these pixels no more: another picture took its place. */
  gone: (picture: number) => unknown = () => false;
  /** The commands answer after this. */
  hold: Promise<void> | null = null;
  #does = new Map<Step, Does<Step>>();
  #waits: (() => void)[] = [];

  constructor(state: TraceState = STATES.empty) {
    this.state = state;
    this.on("trace_remove_image", () => ({
      says: { ask: { title: "Remove image", words: "Remove this image and its traced curves?" } },
    }));
  }

  /** Rust from now on: this. */
  install(): this {
    also({
      trace_picture: ({ picture }) => (this.gone(picture) === false ? this.pixels(picture) : []) as unknown as ArrayBuffer,
      help_hover: null,
      help_open: "in front",
      win_tell: null,
      ...Object.fromEntries(STEPS.map((name) => [name, (args: Args<Step>) => this.#answer(name, args)])),
    });
    return this;
  }

  on<K extends Step>(name: K, does: Does<K>): this {
    this.#does.set(name, does as unknown as Does<Step>);
    return this;
  }

  /** The session changes by itself: a load or a read ends. */
  change(change: Change): void {
    this.state = { ...this.state, ...change, rev: this.state.rev + 1 };
    this.#waits.splice(0).forEach((go) => go());
  }

  async #answer(name: Step, args: Args<Step>): Promise<TraceAnswer> {
    if ("wait" in args && args.wait === this.state.rev) await new Promise<void>((go) => this.#waits.push(go));
    if (this.hold) await this.hold;
    const { says, ...change } = this.#does.get(name)?.(args, this.state) ?? {};
    if (Object.keys(change).length) this.change(change);
    return { state: this.state, boxes: [], bubble: null, ask: null, bad: null, added: false, files: null, ...says };
  }
}

/** The steps the page sent, without its asks for the state and the pixels: [name, its arguments]. */
export function sent(): [string, Record<string, unknown>][] {
  return called()
    .filter((c) => c.name.startsWith("trace_") && c.name !== "trace_state" && c.name !== "trace_picture")
    .map((c) => {
      const { have: _, ...args } = c.args as Record<string, unknown>;
      return [c.name, args];
    });
}
