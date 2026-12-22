// The Guide's engine (1.7.17's ui\tour.py): it goes through the steps of a Guide over the window, all dimmed but what
// the step is about, and plays each step's demo. Make an EQ's steps are in steps\eq, the tracer's in steps\tracer.
//
// WHAT A GUIDE'S STEPS MUST GIVE (steps\eq\start.ts and steps\tracer\start.ts)
//
//   The default function of start.ts gets the page's state (MakeEq, Tracer) and calls openGuide(steps, options):
//     export default (eq: MakeEq): Guide => openGuide(steps(eq), { host: ".make-eq" });
//   Its code, and this one with it, is loaded when a Guide first opens: nothing of the Guide costs before.
//
//   A step (Step): its chapter, title and words; its control or controls (target), lit while it shows; a stand-in (alt)
//   with its own words and demo for when the target doesn't show; `before`, what the step needs to be seen (a tab, a
//   fold, an example), and its demo's actions.
//   - A control is found again each time it is used: give a function, () => named("graph").
//   - With neither the target nor the stand-in on screen the step is skipped, its `before` put back. `ready` only makes
//     its row in the list of steps gray.
//
//   A demo (Action[]): what the pointer does, in order. Each action with `say` is a numbered line in the card. `at`
//   points, `click` clicks (nothing is pressed: `then` shows what the click would do), `type` writes over a field (the
//   field keeps its value), `drag` drags (`set` shows each moment), `note`, `key`, `spot`, `wait`, and `run`: moves of
//   the demo's own with the toolkit (Demo). With Windows' animation effects off nothing plays: each line with a control
//   is a numbered marker on it.
//
// WHAT PUTS THINGS BACK
//
//   A step only shows: nothing is chosen, run, saved, downloaded or sent. Give a control what it would show with
//   stage(), stageWords(), stageTicked() or stageValue() (no event reaches the page), or stage a state of the page that
//   is never saved (eq.staged). Never call what saves (eq.setView, eq.set), nor a command of Rust that writes.
//   - `before` gets a Staging and a demo a Demo: each keeps a stack of undos. They run last first when the step is
//     left, or the demo ends or is stopped: also at Esc, when another step is chosen, when an action throws, when the
//     window goes to the tray or its page goes. One that throws is logged and skipped.
//   - A step that is passed over before its turn comes runs no `before`.
//   - As the main window hides, the Guide ends before the page's state is kept (MakeEq.svelte), so a step may show the
//     other tab (eq.pane): yours is kept.
//   - Register an undo BEFORE the change it takes back, and before any await. (stage() does both; `then` may do a
//     change at once and return its undo.)
//   - stage() puts the old value back only if the staged one is still there: a value the app changed meanwhile stays.
//   - After the end every call of the toolkit throws Stopped, so an async function that was waiting changes nothing
//     more: let it through, don't catch it.
//   - An undo may be async (the tracer's values are Rust's): the next one waits for it, but not when the window hides.
//     Its call to Rust must then be made before its first await.
//
// WHEN A STEP FAILS
//
//   When a step's words, its control or its demo's function throws, the step shows without that part: its card is there,
//   with its title and its buttons. app.log has why. When it is the first step to show, the Guide ends instead, all put
//   back, and guide.onfail runs: who opened the Guide says that it couldn't open (MakeEq.svelte does for Make an EQ;
//   the tracer's start.ts sets its own).
//
// IN A SMALL WINDOW
//
//   Where the card would cover what a demo points at or shows, it is narrower, then without the step's words until the
//   demo ends; a window of the demo is then lower and scrolls, and a kept graph is a smaller picture. Keep a step to
//   five lines or fewer.
//
// THE CHECK: problems(steps) (check.ts) lists what is missing, for the tests. tests\layout\guide\
// guide-demo.test.ts ends a demo at each of its moments in every way and compares the page before and after: do the same
// for each step that stages something (tests\guide\laid.ts has what it needs).

import type { Component } from "svelte";
import type { Values } from "../graph/scales";
import type { GraphPlace } from "./graph";
import type { Box, Point } from "./place";

/** Words, or a function for words of the moment. */
export type Words = string | (() => string);
export type Found = Element | null | undefined;
/** A control or controls, found again at each call. */
export type Target = () => Found | readonly Found[];
/** A control for the toolkit: itself, a function that finds it, or something the demo shows. */
export type Where = Found | Target | Shown;

export interface Step {
  chapter: string;
  title: string;
  text: Words;
  target: Target;
  /** lit when no target shows, with its own words and demo (no demo when it has none) */
  alt?: Target;
  altText?: Words;
  altDemo?: Actions;
  demo?: Actions;
  /** Is what it shows there now? False: a gray row in the list of steps */
  ready?: () => boolean;
  /** makes the step's part of the page show, before it is measured */
  before?: (staging: Staging) => void | Promise<void>;
  /** runs when the step is left, after the undos that `before` registered */
  after?: Undo;
  /** more that the card keeps off */
  avoid?: Target;
  /** the step's own buttons: the Guide ends, then `act` */
  buttons?: { text: string; act: () => void }[];
}

export type Undo = () => void | Promise<void>;
export type Actions = readonly Action[] | (() => readonly Action[]);

interface Said {
  /** the action's line in the card */
  say?: Words;
}
interface Pointed extends Said {
  /** where on the control, 0 to 1 from its left and top (0.5; 0.25 across for `type`) */
  x?: number;
  y?: number;
  /** how long the pointer stays (ms at 1×: 900; a click 500) */
  hold?: number;
  /** how long it goes there (650) */
  ms?: number;
  /** false: no dashed ring round the control */
  ring?: boolean;
  /** what it would do: shows it at once and returns its undo, or plays a demo of its own (async) */
  then?: (demo: Demo) => Undo | void | Promise<void>;
}
export type Action =
  | (Pointed & { at: Target })
  | (Pointed & { click: Target })
  /** keep: the text stays until the demo ends, or untype() */
  | (Pointed & { type: Target; text: Words; keep?: boolean })
  | (Said & {
      drag: Target;
      from: readonly [number, number];
      to: readonly [number, number];
      /** shows a moment of the drag, 0 to 1; `undo` is registered before the first */
      set?: (part: number) => void;
      undo?: Undo;
      /** the card's words of the moment */
      label?: (part: number) => string;
      ms?: number;
      hold?: number;
    })
  | (Said & { note: Target; text: Words; hold?: number; place?: NotePlace })
  | (Said & { key: string; hold?: number })
  | (Said & { spot: Target })
  | (Said & { wait: number })
  | (Said & { run: (demo: Demo) => void | Promise<void> });

export type NotePlace = "under" | "over" | "inside";

/** What puts back what a step or a demo changes. Every call throws Stopped once it has ended. */
export interface Staging {
  readonly ended: boolean;
  undo(fn: Undo): void;
  /** put(value) now; put(what get() gave) at the end, unless the app changed it meanwhile */
  stage<T>(get: () => T, put: (value: T) => void, value: T): void;
  /** the words that a control shows (a drop-down's choice, a button's): the page isn't told */
  stageWords(control: Where, words: string): void;
  /** a tick box or a round button shown on or off: the page isn't told */
  stageTicked(box: Where, on: boolean): void;
  /** what a text box or a slider shows: the page isn't told */
  stageValue(box: Where, value: string): void;
}

/** A thing the demo shows over the page: a list, a menu, a window. */
export interface Shown {
  readonly el: HTMLElement | null;
}
export interface ShownRows extends Shown {
  row(i: number): HTMLElement | null;
  /** the row the pointer is on; -1: none */
  mark(i: number): void;
}
export interface ShownWindow extends Shown {
  /** a control in it, by its data-guide name */
  named(name: string): HTMLElement | null;
}
export interface MenuRow {
  text: string;
  /** the gray words at its right, a tick, a submenu's arrow, not available */
  end?: string;
  checked?: boolean;
  more?: boolean;
  disabled?: boolean;
}
export interface DemoCurve {
  set(vals: Values): void;
  remove(): void;
}
export type Spot = { x?: number; y?: number };

/** A demo's toolkit. Times are ms at 1×; every wait and move follows the speed, Pause and Stop demo. A control that
 * isn't there is waited over (its hold). */
export interface Demo extends Staging {
  wait(ms: number): Promise<void>;
  /** the pointer to a place in the window; also(part) on the way */
  move(to: Point | null, ms?: number, also?: (part: number) => void): Promise<void>;
  /** to a control, scrolled into sight */
  moveTo(to: Where, o?: Spot & { ms?: number }): Promise<void>;
  /** to a control, ringed while the pointer is on it (700) */
  at(on: Where, o?: Spot & { hold?: number; say?: string }): Promise<void>;
  /** the same with a click's ripple (300) */
  click(on: Where, o?: Spot & { hold?: number }): Promise<void>;
  ripple(): Promise<void>;
  type(over: Where, text: string, o?: { keep?: boolean; hold?: number; x?: number }): Promise<void>;
  untype(over: Where): void;
  /** fn(0 to 1, eased) at each frame */
  tween(ms: number, fn: (part: number) => void): Promise<void>;
  /** where on a control the pointer would go, scrolled into sight; null: it doesn't show */
  point(on: Where, x?: number, y?: number): Point | null;

  /** the card's words of the moment, in place of the action's line */
  say(words: string): void;
  ring(round: Where): void;
  /** more is lit; only this is lit */
  light(...controls: Where[]): void;
  lightOnly(...controls: Where[]): void;
  /** the card keeps off it */
  keepClear(what: Where | Box): void;

  /** a message as the app shows one, for `hold` (1400) */
  note(text: string, near?: Where, o?: { hold?: number; place?: NotePlace }): Promise<void>;
  /** a key's cap beside the pointer (900) */
  key(cap: string, hold?: number): Promise<void>;
  /** a file's name held by the pointer, until close() */
  file(name: string): Shown;

  /** a drop-down's open list under its box; past 15 rows it has its search box (`search`: words typed in it) */
  list(under: Where, rows: readonly string[], o?: { chosen?: number; long?: boolean; search?: string }): ShownRows;
  menu(under: Where, rows: readonly (MenuRow | null)[]): ShownRows;
  /** the pointer to a row, then its click when `click` */
  row(of: ShownRows, i: number, o?: { hold?: number; click?: boolean }): Promise<void>;
  /** a whole choice: the list opens, the pointer goes down to a row and clicks, the box shows it (staged) */
  choose(box: Where, items: readonly string[], chosen: number, to: number): Promise<void>;
  /** a window of the app in a frame, only looked at, beside the card: a new one, made for the demo. A window whose
   * part fills it (height: 100%) needs its height */
  window<P extends Record<string, unknown>>(
    part: Component<P>,
    props: P,
    o: { title: string; width: number; height?: number; near?: Where },
  ): ShownWindow;
  close(shown: Shown): void;

  /** the graph and a control in sight together: scrolled there, or a live picture of the graph over the control */
  keepGraph(graph: GraphPlace, control?: Where): Promise<void>;
  /** a curve (dB, at the graph's frequencies) with its name in the names' line, until the demo ends */
  curve(on: GraphPlace, o: { vals: Values; name?: string; colour: string; width?: number; dash?: string }): DemoCurve | null;
  morph(curve: DemoCurve | null, from: Values, to: Values, ms?: number): Promise<void>;
}

export interface GuideOptions {
  /** the page's part that the Guide is about (its selector): the focus goes there at the end, and the Guide ends when
   * it no longer shows */
  host: string;
  /** runs at the end, after the last step is put back (as an undo: "What puts things back") */
  onend?: Undo;
  /** what had the focus, when that isn't what has it now */
  focus?: HTMLElement | null;
  /** true: demos play; false: markers. Left out: as Windows' animation effects (prefers-reduced-motion) */
  animations?: boolean;
  /** (tests) each time a demo starts to wait or to move */
  onmoment?: () => void;
}

export { problems, type Problem } from "./check";
export { eqGraph, type GraphPlace } from "./graph";
export { Guide, openGuide } from "./guide.svelte";
export { named } from "./measure";
export { Stopped } from "./clock";
export type { Box, Point } from "./place";
export { fill } from "./words";
