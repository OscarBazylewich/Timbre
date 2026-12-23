// The tracer's window as its page has it. The tracer itself is Rust's (studio's tracer_session.rs): it stays when
// this window closes, and every step is a command that answers with the window as it is then (`state`). The page keeps
// only what is its own: the view, the pointer, the line selected for the arrow keys, and where the focus goes.
//
// - go() sends the steps one after the other. While a picture loads, the automatic read runs or labels are read, the
//   page asks for the next change (trace_state's `wait`).
// - An answer older than the state shown is dropped (its `rev`).

import { open } from "@tauri-apps/plugin-dialog";
import { tick } from "svelte";
import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import type { Answer, Args } from "../../lib/api/maps";
import type { TraceAnswer } from "../../lib/api/types/TraceAnswer.gen";
import type { TraceBox } from "../../lib/api/types/TraceBox.gen";
import type { TraceSave } from "../../lib/api/types/TraceSave.gen";
import type { TraceState } from "../../lib/api/types/TraceState.gen";
import type { TraceTags } from "../../lib/api/types/TraceTags.gen";
import { say, tell } from "../../lib/ui/bubbles.svelte";
import { isShown } from "../../lib/ui/dom";
import type { LineKey } from "./draw";
import { View } from "./view.svelte";

/** The commands that answer with the window (all of the tracer's but trace_picture). */
export type Step =
  | "trace_load"
  | "trace_state"
  | "trace_set"
  | "trace_line"
  | "trace_tool"
  | "trace_auto"
  | "trace_curve"
  | "trace_edit"
  | "trace_detect"
  | "trace_read_labels"
  | "trace_auto_read"
  | "trace_add"
  | "trace_save_txt"
  | "trace_remove_image"
  | "trace_sample"
  | "trace_keep"
  | "trace_put_back";

export interface GoOptions<K extends Step> {
  /** The button clicked: a "do this first" of the answer points at it. */
  at?: HTMLElement | null;
  /** While the step before still waits to be sent and is of this kind too, its arguments and this step's in one. */
  join?: (before: Args<K>) => Args<K> | null;
}

/** The question of an answer, shown until it is answered. */
export interface Question extends TraceBox {
  yes: string;
  no: string;
  answer: (yes: boolean) => void;
}

/** The picture's pixels, ready to draw (image: null where the page can't make one). */
export interface Pixels {
  number: number;
  image: ImageBitmap | null;
}

/** What a press on the picture began, until it is let go. */
export type Drag =
  | { kind: "pan"; sx: number; sy: number; ox: number; oy: number }
  | { kind: "tap"; x: number; y: number; sx: number; sy: number; ox: number; oy: number }
  | { kind: "line"; line: LineKey }
  | { kind: "draw"; x: number; y: number }
  | { kind: "erase"; x0: number; y0: number; x1: number; y1: number };

const IMAGES = ["png", "jpg", "jpeg", "jfif", "webp", "bmp", "gif", "tif", "tiff"];

/** What the tracer's Guide shows of the side in place of the tracer's own (lib\guide\steps\tracer): never sent. */
export interface Staged {
  /** the tab you had: its part stays on the page, out of sight, with what you typed and the focus's place in it */
  yours: number;
  tab: number;
  /** 3 Save with another type of graph */
  save?: Partial<TraceSave>;
}

interface Job {
  name: Step;
  args: Record<string, unknown>;
  at?: HTMLElement | null;
  removes: boolean;
  done: (a: TraceAnswer | null) => void;
}

function focused(): HTMLElement | null {
  const f = document.activeElement;
  return f instanceof HTMLElement && f !== document.body ? f : null;
}

/** (null in the page's tests: jsdom draws no picture) */
async function bitmap(bytes: Uint8ClampedArray<ArrayBuffer>, width: number, height: number): Promise<ImageBitmap | null> {
  if (typeof createImageBitmap === "undefined") return null;
  return createImageBitmap(new ImageData(bytes, width, height));
}

export class Tracer {
  /** The window as Rust gave it last; null until its first answer. */
  state = $state.raw<TraceState | null>(null);
  /** Each curve's row at each column of the picture (null: not traced there). */
  traces = $state.raw<(number | null)[][]>([]);
  pixels = $state.raw<Pixels | null>(null);
  /** Message boxes to show, one after the other. */
  boxes = $state.raw<TraceBox[]>([]);
  /** Why the window has nothing to show: its first state didn't come. */
  failed = $state("");
  question = $state.raw<Question | null>(null);

  /** While the Guide shows. */
  staged = $state.raw<Staged | null>(null);
  /** The tab in sight: 0, 1 or 2. */
  readonly tab = $derived(this.staged?.tab ?? this.state?.tab ?? 0);

  readonly view = new View();
  drag = $state.raw<Drag | null>(null);
  /** Space is held: the pointer moves the picture. */
  space = $state(false);
  /** The line that the arrow keys move: the last one pressed. */
  selected = $state<LineKey | null>(null);
  /** The line under the pointer. */
  pointed = $state<LineKey | null>(null);

  readonly hasPicture = $derived(Boolean(this.state?.picture));
  /** A picture loads or the automatic read runs: the picture, the side and Guide take no input. */
  readonly busy = $derived(Boolean(this.state?.busy));

  /** The controls the focus goes to, set by the parts that draw them. */
  stage: HTMLElement | null = null;
  openTop: HTMLElement | null = null;
  openDrop: HTMLElement | null = null;
  removeButton: HTMLElement | null = null;

  #queue: Job[] = [];
  #sending = false;
  #waiting = false;
  #over = false;
  #coming: { number: number; pixels: Promise<Pixels | null> } | null = null;

  // ---------------------------------------------------------------- the window's page

  /** The page opens. */
  async start(): Promise<void> {
    await this.go("trace_state", { opened: true });
    // (a control that has the focus before the state comes keeps it)
    if (this.#over || !this.state || focused()) return;
    if (this.hasPicture) await this.#focusPicture();
    else await this.#focusOpen(null);
  }

  stop(): void {
    this.#over = true;
  }

  /** What changed while another window was in front: a picture from Make an EQ or a website, the targets. */
  refresh(): void {
    if (this.state) void this.go("trace_state", {});
  }

  /** How often each setting was put back to its default by a click ("all": Revert to defaults): what was typed in its
   * box goes then (TypedBox's `back`). */
  #backs = $state.raw<Partial<Record<keyof TraceTags | "all", number>>>({});

  backs(of: keyof TraceTags): number {
    return (this.#backs[of] ?? 0) + (this.#backs.all ?? 0);
  }

  toDefault(of: keyof TraceTags | "all"): void {
    this.#backs = { ...this.#backs, [of]: (this.#backs[of] ?? 0) + 1 };
    void this.go("trace_set", { what: "default", value: of });
  }

  // ---------------------------------------------------------------- the steps

  /** A step: Rust does it after the ones before it, and the page shows the window as it is then. Its answer; null
   * when it failed (its words then show in a box). */
  go<K extends Step>(name: K, args: Omit<Args<K>, "have">, options: GoOptions<K> = {}): Promise<TraceAnswer | null> {
    const last = this.#queue.at(-1);
    if (options.join && last?.name === name) {
      const both = options.join(last.args as Args<K>);
      if (both) {
        last.args = both as Record<string, unknown>;
        return Promise.resolve(null);
      }
    }
    if (name === "trace_load") this.#loadStarts();
    const removes = name === "trace_remove_image" && (args as { yes?: boolean }).yes !== false;
    return new Promise((done) => {
      this.#queue.push({ name, args: args as Record<string, unknown>, at: options.at, removes, done });
      void this.#send();
    });
  }

  async #send(): Promise<void> {
    if (this.#sending) return;
    this.#sending = true;
    for (let job = this.#queue.shift(); job && !this.#over; job = this.#queue.shift()) {
      let a: TraceAnswer | null = null;
      try {
        a = await this.#call(job.name, job.args);
        await this.#take(a, job);
      } catch (e) {
        const { words } = studioError(e, job.name);
        // (no box over an empty window: once closed, nothing would say why it is empty)
        if (this.state) this.#say([{ title: "Trace", words }]);
        else this.failed = words;
      }
      job.done(a);
    }
    this.#sending = false;
  }

  #call(name: Step, args: Record<string, unknown>): Promise<TraceAnswer> {
    const have = this.state?.traces_rev;
    return call(name, (have === undefined ? args : { ...args, have }) as Args<Step>) as Promise<Answer<Step>>;
  }

  /** The changes that no step of this page brings: a load, a read. */
  async #follow(): Promise<void> {
    if (this.#waiting) return;
    this.#waiting = true;
    try {
      while (!this.#over && this.state && (this.state.busy || this.state.reading_labels)) {
        await this.#take(await this.#call("trace_state", { wait: this.state.rev }));
      }
    } catch (e) {
      if (!this.#over) this.#say([{ title: "Trace", words: studioError(e, "trace_state").words }]);
    } finally {
      this.#waiting = false;
    }
  }

  async #take(a: TraceAnswer, job?: Job): Promise<void> {
    if (this.#over) return;
    this.#say(a.boxes);
    await this.#show(a.state, job);
    if (a.bubble) tell(job?.at ?? null, a.bubble);
    void this.#follow();
  }

  #say(boxes: TraceBox[]): void {
    if (boxes.length) this.boxes = [...this.boxes, ...boxes];
  }

  /** The Guide couldn't open: Make an EQ says it of its own in the same words (lib\guide\MakeEq.svelte). */
  noGuide(): void {
    say(`Couldn't open the Guide. Check ${this.state?.log || "app.log"} for details.`);
  }

  boxRead(): void {
    this.boxes = this.boxes.slice(1);
  }

  async #show(next: TraceState, job?: Job): Promise<void> {
    if (next.rev < (this.state?.rev ?? 0)) return;
    if (next.picture && next.picture !== this.pixels?.number) {
      // (the picture before stays in sight until the new one can be drawn)
      const pixels = await this.#pixels(next);
      if (this.#over || next.rev < (this.state?.rev ?? 0)) return;
      if (!pixels) {
        // (another picture took its place meanwhile: the state that has it)
        void this.go("trace_state", {});
        return;
      }
      this.#draws(pixels);
    } else if (!next.picture) this.#draws(null);
    const before = this.state;
    const moves = this.#focusBefore(before, next);
    if (next.picture !== (before?.picture ?? 0)) {
      this.drag = this.selected = this.pointed = null;
      this.view.picture(next.width, next.height);
    }
    if (next.traces) this.traces = next.traces;
    this.state = next;
    if (before) await this.#focusAfter(before, next, moves, job);
  }

  #draws(pixels: Pixels | null): void {
    const before = this.pixels?.image;
    if (pixels === this.pixels) return;
    this.pixels = pixels;
    // (a large picture's memory goes at once, not when the engine next cleans up)
    before?.close();
  }

  /** The pixels of the state's picture; null when Rust no longer has them. */
  #pixels({ picture: number, width, height }: TraceState): Promise<Pixels | null> {
    if (this.#coming?.number !== number) {
      const pixels = call("trace_picture", { picture: number }).then(async (data) => {
        // (Rust sends an ArrayBuffer; a stand-in's answer goes through JSON, so it gives a list of numbers)
        const bytes = data instanceof ArrayBuffer ? new Uint8ClampedArray(data) : Uint8ClampedArray.from(data);
        return bytes.length ? { number, image: await bitmap(bytes, width, height) } : null;
      });
      this.#coming = { number, pixels };
      pixels.catch(() => (this.#coming = null));
    }
    return this.#coming.pixels;
  }

  // ---------------------------------------------------------------- the top row

  /** Open image: Windows' file window, from your user folder. */
  async choose(): Promise<void> {
    const path = await open({
      title: "A graph to trace",
      defaultPath: this.state?.home || undefined,
      filters: [
        { name: "Images", extensions: IMAGES },
        { name: "All files", extensions: ["*"] },
      ],
    });
    if (path) await this.load({ from: "file", path });
  }

  /** A picture opened, pasted or dropped; the question first when traced curves that aren't added or saved would go. */
  async load(args: Omit<Args<"trace_load">, "have" | "yes">): Promise<void> {
    const had = focused();
    const a = await this.go("trace_load", args);
    if (!a?.ask) return;
    const yes = await this.ask(a.ask);
    await tick();
    if (had && isShown(had)) this.#focus(had);
    if (yes) await this.go("trace_load", { ...args, yes: true });
  }

  /** A yes or no question, over the window. */
  ask(box: TraceBox, yes = "Yes", no = "No"): Promise<boolean> {
    return new Promise((resolve) => {
      this.question = {
        ...box,
        yes,
        no,
        answer: (v) => {
          this.question = null;
          resolve(v);
        },
      };
    });
  }

  /** Remove image: a picture that loads is dropped first, then the question when curves would go with it. */
  async remove(): Promise<void> {
    const had = focused();
    const dropped = this.state?.busy === "load" && had !== this.removeButton;
    const a = await this.go("trace_remove_image", {});
    if (a?.ask) {
      const yes = await this.ask(a.ask);
      await tick();
      if (had && isShown(had)) this.#focus(had);
      if (!yes) {
        const read = this.state?.busy === "read";
        await this.go("trace_remove_image", { yes: false });
        // (an automatic read that ended meanwhile went in now: its end placed the focus)
        if (read && !this.busy) return;
        if (dropped) await this.#focusAfterLoad();
        else this.#chosen = null;
        return;
      }
      await this.go("trace_remove_image", { yes: true });
    }
    if (!this.hasPicture) await this.#focusOpen(had);
  }

  // ---------------------------------------------------------------- the focus
  //
  // The picture gets it with each new picture, at the end of an automatic read and when the window opens, so the keys
  // act on it; but Open image or Remove image keeps it when you went there while a picture loaded or a read ran.

  /** The control you went to while the window was busy, and the load it was in (0: a read). */
  #chosen: { el: HTMLElement; load: number } | null = null;
  #loads = 0;
  /** The control with the focus when the load began. */
  #kept: HTMLElement | null = null;
  /** A load that a step of this page began, not seen in a state yet. */
  #begun = false;
  #placing = false;

  #focus(el: HTMLElement | null | undefined): void {
    this.#placing = true;
    el?.focus({ preventScroll: true });
    this.#placing = false;
  }

  /** You went to Open image or Remove image (a click, Tab). */
  went(el: HTMLElement): void {
    if (this.#placing || !this.busy) return;
    this.#chosen = { el, load: this.state?.busy === "load" ? this.#loads : 0 };
  }

  #loadStarts(): void {
    if (this.state?.busy !== "load") this.#kept = focused();
    this.#loads++;
    this.#begun = true;
  }

  /** Before the page shows `next`: a load or a read that begins takes the focus off what takes no input then. */
  #focusBefore(before: TraceState | null, next: TraceState): { chosen: HTMLElement | null } {
    if (!before) return { chosen: null };
    if (next.busy === "load" && before.busy !== "load" && !this.#begun) this.#loadStarts();
    this.#begun = false;
    const chosen = this.#chosen?.load && this.#chosen.load === this.#loads && before.busy === "load" ? this.#chosen.el : null;
    if (next.busy && !before.busy) this.#chosen = null;
    return { chosen };
  }

  async #focusAfter(before: TraceState, next: TraceState, { chosen }: { chosen: HTMLElement | null }, job?: Job) {
    if (next.picture !== before.picture) {
      if (!next.picture) {
        if (!job?.removes) await this.#focusOpen(focused());
        return;
      }
      this.#chosen = chosen && { el: chosen, load: this.#loads };
      await this.#focusPicture();
      // (the read of a website's picture follows its load at once: one wait for you)
      if (next.busy === "read" && chosen && focused() === chosen) this.#chosen = { el: chosen, load: 0 };
      return;
    }
    if (job?.removes) return;
    if (before.busy === "read" && !next.busy) await this.#focusPicture();
    else if (next.busy !== "load" && (before.busy === "load" || job?.name === "trace_load")) await this.#focusAfterLoad();
    else if (next.busy && !before.busy && !this.#usable(focused())) this.#focus(this.stage);
  }

  /** The controls that stay on while the window is busy. */
  #usable(el: HTMLElement | null): boolean {
    return el !== null && (el === this.openTop || el === this.removeButton || el === this.stage);
  }

  async #focusPicture(): Promise<void> {
    await tick();
    const chosen = this.#chosen;
    this.#chosen = null;
    const f = focused();
    if (f && f === chosen?.el && isShown(f)) return;
    if (this.stage && isShown(this.stage)) this.#focus(this.stage);
  }

  /** After a load that changed nothing: the control that had the focus as it began keeps it. */
  async #focusAfterLoad(): Promise<void> {
    await tick();
    const had = this.#kept;
    this.#kept = null;
    const f = focused();
    if (f && f === had && f !== this.stage && isShown(f)) {
      if (!this.busy) this.#chosen = null;
      return;
    }
    if (!this.busy) await this.#focusPicture();
  }

  /** With no picture: Open image, unless a control you went to (`had`) still shows and has it. */
  async #focusOpen(had: HTMLElement | null): Promise<void> {
    await tick();
    if (had && had === focused() && isShown(had) && had !== this.stage) return;
    this.#focus(isShown(this.openTop) ? this.openTop : this.openDrop);
  }
}
