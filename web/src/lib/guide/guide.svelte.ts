// A Guide while it shows (tour.py's Tour): which step, what is lit, the demo that plays, the keys, the wheel, and the
// end. Overlay.svelte draws it. What a step may do, and what puts it back: index.ts.

import { flushSync, mount, tick, unmount } from "svelte";
import { on } from "../api/events";
import { fault } from "../api/faults";
import { guideShows } from "../api/focus-ring";
import { isShown } from "../ui/dom";
import { popupOpened, showOnTop } from "../ui/popups";
import "../api/windows.gen";
import { windowLabel } from "../../window-label";
import { Clock, Stopped } from "./clock";
import { controlOf, Player, said } from "./demo";
import { picture } from "./graph";
import type { Action, Found, GuideOptions, NotePlace, Shown, Step, Target } from "./index";
import {
  allSeen,
  boxOf,
  laidOut,
  pageAt,
  pageHiding,
  pagesOf,
  scrollAllIntoSight,
  scrollIntoSight,
  shownOf,
  viewsOf,
  windowSize,
  named,
} from "./measure";
import Overlay from "./Overlay.svelte";
import {
  box,
  disc,
  EDGE,
  grown,
  height,
  holds,
  holesFor,
  meets,
  middle,
  muchLess,
  pageToMarkers,
  placeCard,
  placeShown,
  width,
  type Box,
  type Point,
} from "./place";
import { after, Stage } from "./staging";
import { Thing, type Beside, type What } from "./shown.svelte";

export const SPEEDS = [0.25, 0.5, 1, 2, 4] as const;
export const SPEED_WORDS = ["¼×", "½×", "1×", "2×", "4×"] as const;

const START_MS = 450;
const FOLLOW_MS = 150;
const CARD_MS = 120;
/** Up and Down scroll this far */
const LINE = 60;
/** a window is shown beside the card when this much is left for it */
const SIDE_MIN = 420;
/** the card's height with its line and its buttons only: what a small window leaves for it */
const BRIEF = 200;
/** the pointer heading this near the card moves it away */
const CLEAR = 24;

// (Play all steps and the speed last until the window closes, the owner's answer I4 q15)
const kept = { all: false, speed: 2 };

export interface Typed {
  el: HTMLElement;
  text: string;
  at: Box;
}
export interface Mark {
  n: number;
  at: Point;
}
interface Marker {
  el: HTMLElement;
  x: number;
  y: number;
  n: number;
}
export interface Face {
  step: Step;
  title: string;
  text: string;
  /** the demo's lines; null: a step without a demo */
  lines: string[] | null;
}

interface Prepared {
  els: HTMLElement[];
  /** the step's stand-in */
  alt: boolean;
}

const same = (a: unknown, b: unknown): boolean => JSON.stringify(a) === JSON.stringify(b);

export class Guide {
  readonly steps: readonly Step[];
  readonly options: GuideOptions;
  /** false: Windows' animation effects are off, a demo is numbered markers */
  readonly glide: boolean;
  /** the demos that failed, for the tests */
  readonly errors: string[] = [];
  /** What to do when the Guide can't open (its first step fails): set by who opened it, which says so. The Guide has
   * ended then, and all is back. */
  onfail: (() => void) | null = null;

  open = $state(true);
  i = $state(-1);
  face = $state.raw<Face | null>(null);
  card = $state.raw<Point>({ x: EDGE, y: EDGE });
  listOpen = $state(false);
  all = $state(kept.all);
  speed = $state(kept.speed);

  holes = $state.raw<Box[]>([]);
  playing = $state(false);
  paused = $state(false);
  /** paused by your scrolling */
  away = $state(false);
  /** the demo's line that plays now, and its words of the moment */
  line = $state(-1);
  said = $state("");
  pointer = $state.raw<Point | null>(null);
  ripple = $state<number | null>(null);
  trail = $state.raw<[Point, Point] | null>(null);
  ringed = $state.raw<Box | null>(null);
  typed = $state.raw<Typed[]>([]);
  things = $state.raw<Thing[]>([]);
  marks = $state.raw<Mark[]>([]);

  /** how much smaller the card is, where it would cover what the step is about: 1 narrower, 2 (while a demo plays)
   * without the step's words */
  brief = $state(0);

  root = $state.raw<HTMLElement | null>(null);
  cardEl = $state.raw<HTMLElement | null>(null);
  listEl = $state.raw<HTMLElement | null>(null);

  #busy: Promise<void> = Promise.resolve();
  /** a step has shown */
  #opened = false;
  #turn = 0;
  /** the turn whose step shows */
  #shown = 0;
  #plays = 0;
  #heading = 0;
  #step: Stage | null = null;
  #demo: Player | null = null;
  #last = new Stage();
  #clock: Clock | null = null;
  #actions: readonly Action[] = [];
  #targets: HTMLElement[] = [];
  #spots: HTMLElement[] = [];
  #avoid: (HTMLElement | Box)[] = [];
  /** what the step itself asks to keep free */
  #own: Target | undefined;
  #ring: HTMLElement | null = null;
  #markers: Marker[] = [];
  /** the pointer has left the card, where it starts */
  arrived = false;
  #scrolled = new Map<HTMLElement, number>();
  #startTimer: ReturnType<typeof setTimeout> | undefined;
  #nextTimer: ReturnType<typeof setTimeout> | undefined;
  #cardTimer: ReturnType<typeof setTimeout> | undefined;
  #offs: (() => void)[] = [];
  #had: HTMLElement | null;
  #hadName: string;

  constructor(steps: readonly Step[], options: GuideOptions) {
    this.steps = steps;
    this.options = options;
    this.glide = options.animations ?? !matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (options.onend) this.#last.undo(options.onend);
    const f = options.focus ?? document.activeElement;
    this.#had = f instanceof HTMLElement && f !== document.body ? f : null;
    this.#hadName = this.#had?.dataset.guide ?? "";
    const layer = mount(Overlay, { target: document.body, props: { guide: this } });
    this.#offs.push(() => void unmount(layer));
    flushSync();
    showOnTop(this.root!);
    guideShows(true);
    this.#offs.push(() => guideShows(false), popupOpened(this.root!));
    this.#listen();
    if (steps.length) void this.go(0);
    else void this.end();
  }

  // ---------------------------------------------------------------- the window under it
  #listen(): void {
    const listen = (at: EventTarget, name: string, fn: (e: never) => void, o: AddEventListenerOptions = {}) => {
      at.addEventListener(name, fn as EventListener, o);
      this.#offs.push(() => at.removeEventListener(name, fn as EventListener, o));
    };
    // (in the capture phase: no key reaches the page's own shortcuts)
    listen(window, "keydown", (e: KeyboardEvent) => this.#key(e), { capture: true });
    listen(window, "keyup", (e: KeyboardEvent) => this.#mine(e) && e.stopImmediatePropagation(), { capture: true });
    listen(document, "focusin", (e: FocusEvent) => this.#keepFocus(e.target));
    listen(window, "resize", () => this.#resized());
    listen(window, "scroll", () => this.follow(), { capture: true, passive: true });
    listen(matchMedia("(prefers-color-scheme: dark)"), "change", () => (this.listOpen = false));
    listen(matchMedia("(forced-colors: active)"), "change", () => (this.listOpen = false));
    // (the main window goes to the tray, or the page goes: the page made again doesn't have what a step staged. The main
    // window's shell ends the Guide before it keeps its page's state: MakeEq.svelte)
    if (windowLabel() === "main") this.#offs.push(on("window-hiding", () => this.end(true)));
    listen(window, "pagehide", () => this.end(true));
    const timer = setInterval(() => {
      if (!isShown(document.querySelector(this.options.host))) void this.end();
      else this.follow();
    }, FOLLOW_MS);
    this.#offs.push(() => clearInterval(timer));
  }

  /** All as when it opens at this size: the card with its words again, where there is room for them now. */
  #resized(): void {
    this.brief = 0;
    flushSync();
    for (const t of this.things) {
      if (t.what.kind === "picture") this.#framePicture(t);
      else if (t.at && t.el) {
        // (a message at its old place has the width that is left there)
        t.at = null;
        this.#size(t);
        flushSync();
        this.#put(t);
      }
    }
    flushSync();
    this.follow();
    this.place();
  }

  // ---------------------------------------------------------------- the steps
  /** Step i, or the nearest that shows; what the one before staged goes back first. */
  go(i: number): Promise<void> {
    if (!this.open || i < 0 || i >= this.steps.length) return this.#busy;
    const way = i >= this.i ? 1 : -1;
    const turn = ++this.#turn;
    this.#heading = i;
    const left = this.#leave();
    this.#busy = Promise.all([this.#busy, left])
      .then(() => this.#show(i, way, turn))
      .catch(async (e: unknown) => {
        fault("The Guide couldn't show a step", e);
        if (turn !== this.#turn || !this.open) return;
        const opened = this.#opened;
        await this.end();
        if (!opened) this.onfail?.();
      });
    return this.#busy;
  }

  /** What a step's own function gives; undefined when it fails: the step then shows without it. Before any step has
   * shown, the Guide doesn't open (go). */
  #given<T>(s: Step, get: () => T): T | undefined {
    try {
      return get();
    } catch (e) {
      if (!this.#opened) throw e;
      this.#failed(s, e);
    }
  }

  next(): void {
    if (this.#heading + 1 < this.steps.length) void this.go(this.#heading + 1);
    else if (this.#heading === this.i) void this.end();
  }
  back(): void {
    void this.go(this.#heading - 1);
  }
  get last(): boolean {
    return this.i === this.steps.length - 1;
  }
  /** When every step asked for shows (the tests wait for it). */
  get settled(): Promise<void> {
    return this.#busy;
  }

  /** Is the step asked for still being made ready? The card and #actions are the last one's until then. */
  get #changing(): boolean {
    return this.#shown !== this.#turn;
  }

  #leave(now = false): Promise<void> | void {
    clearTimeout(this.#nextTimer);
    this.listOpen = false;
    const step = this.#step;
    step?.shut();
    return after(this.#stop(now), () => step?.putBack(now));
  }

  /** The step's `before`, then its controls, or its stand-in's (none when finding them fails); null (put back) when
   * neither shows. */
  async #prepare(k: number, turn: number): Promise<Prepared | null> {
    const s = this.steps[k];
    const stage = (this.#step = new Stage());
    if (s.after) stage.undo(s.after);
    try {
      await s.before?.(stage);
    } catch (e) {
      if (!(e instanceof Stopped)) this.#failed(s, e);
    }
    if (turn !== this.#turn) return null;
    await tick();
    await laidOut();
    if (turn !== this.#turn) return null;
    const shown = (of: Target | undefined) => (of ? this.#given(s, () => shownOf(of())) : []);
    const els = shown(s.target);
    if (els?.length) return { els, alt: false };
    const alt = shown(s.alt);
    if (alt?.length) return { els: alt, alt: true };
    if (!els || !alt) return { els: [], alt: false };
    await stage.putBack();
    return null;
  }

  async #show(i: number, way: number, turn: number): Promise<void> {
    // (another step was chosen, or the Guide ended, while this one waited for its turn: its `before` must not run,
    // because nothing would put it back)
    if (turn !== this.#turn || !this.open) return;
    let k = i;
    let found: Prepared | null = null;
    for (; !found && k >= 0 && k < this.steps.length; k += way) {
      found = await this.#prepare(k, turn);
      if (turn !== this.#turn) return;
      if (found) break;
    }
    // (none that way: the nearest the other way)
    if (!found) {
      for (k = i - way; k >= 0 && k < this.steps.length; k -= way) {
        found = await this.#prepare(k, turn);
        if (turn !== this.#turn) return;
        if (found) break;
      }
    }
    if (!found) return void this.end();
    const s = this.steps[k];
    const demo = found.alt ? s.altDemo : s.demo;
    const words = found.alt && s.altText !== undefined ? s.altText : s.text;
    const face: Face = { step: s, title: s.title, text: this.#given(s, () => said(words)) ?? "", lines: null };
    const actions = this.#given(s, () => {
      const all = (typeof demo === "function" ? demo() : demo) ?? [];
      if (all.length) face.lines = all.filter((a) => a.say).map((a) => said(a.say!));
      return all;
    });
    this.#own = this.#given(s, () => (s.avoid && shownOf(s.avoid()), s.avoid));
    this.i = this.#heading = k;
    this.#targets = found.els;
    this.#spots = [...found.els];
    this.#avoid = [];
    scrollAllIntoSight(found.els);
    this.#actions = actions ?? [];
    this.face = face;
    this.#shown = turn;
    flushSync();
    this.follow();
    this.place(false);
    this.focus();
    this.#opened = true;
    if (this.#actions.length) {
      this.#startTimer = setTimeout(() => !this.playing && this.play(), START_MS / SPEEDS[this.speed]);
    } else this.#planNext();
  }

  #failed(s: Step, e: unknown): void {
    this.errors.push(`${s.title}: ${e instanceof Error ? `${e.name}: ${e.message}` : String(e)}`);
    fault(`The Guide's step "${s.title}" failed`, e);
  }

  /** Is the step's part there now? (its row in the list of steps) */
  ready(s: Step): boolean {
    try {
      return s.ready?.() ?? true;
    } catch {
      return false;
    }
  }

  // ---------------------------------------------------------------- Play all steps, the speed
  setAll(on: boolean): void {
    this.all = kept.all = on;
    clearTimeout(this.#nextTimer);
    if (!on) return;
    this.listOpen = false;
    this.focus();
    if (this.playing || this.#changing) return;
    if (this.#actions.length) this.play();
    else this.#planNext();
  }

  setSpeed(n: number): void {
    this.speed = kept.speed = n;
    if (this.#clock) this.#clock.speed = SPEEDS[n];
  }

  /** Play all steps: the next one after the time to read this one. */
  #planNext(ms?: number): void {
    if (!this.all || this.last || !this.face) return;
    const words = this.face.text.split(/\s+/).length;
    clearTimeout(this.#nextTimer);
    this.#nextTimer = setTimeout(
      () => this.all && void this.go(this.i + 1),
      (ms ?? Math.max(2600, 1200 + 200 * words)) / SPEEDS[this.speed],
    );
  }

  // ---------------------------------------------------------------- the demo
  /** The step's demo from its start, or its markers. (A step still being made ready starts its own.) */
  play(): void {
    if (!this.open || this.#changing || !this.#actions.length) return;
    clearTimeout(this.#nextTimer);
    const left = this.#stop();
    const play = this.#plays;
    void after(left, () => {
      if (play !== this.#plays || !this.open) return;
      if (this.glide) this.#run();
      else this.#showMarkers();
    });
  }

  #run(): void {
    const clock = (this.#clock = new Clock(SPEEDS[this.speed], this.options.onmoment));
    const demo = (this.#demo = new Player(this, clock));
    this.playing = true;
    if (!this.pointer) {
      this.arrived = false;
      this.pointer = middle(this.#cardBox());
    }
    const over = () => {
      if (clock.stopped) return;
      const left = this.#stop();
      const play = this.#plays;
      void after(left, () => {
        // (R, or another step, while an undo was waited for)
        if (play !== this.#plays || !this.open) return;
        const first = shownOf(this.#targets)[0];
        if (first) scrollIntoSight(first);
        this.follow();
        this.place();
        this.#planNext(900);
      });
    };
    demo.play(this.#actions).then(over, (e: unknown) => {
      if (clock.stopped) return;
      if (!(e instanceof Stopped)) this.#failed(this.steps[this.i], e);
      over();
    });
  }

  /** The card's Stop demo; before the demo has started, it doesn't start by itself. */
  stopDemo(): void {
    const left = this.#stop();
    const play = this.#plays;
    void after(left, () => {
      if (play !== this.#plays) return;
      flushSync();
      this.place();
      this.#planNext(900);
    });
  }

  /** The demo over (or not to start), and all it showed put back. */
  #stop(now = false): Promise<void> | void {
    clearTimeout(this.#startTimer);
    this.#plays++;
    this.#clock?.stop();
    const back = this.#demo?.putBack(now);
    for (const t of this.things) t.fit = null;
    this.things = [];
    this.#markers = [];
    this.#scrolled.clear();
    this.#ring = null;
    this.playing = this.paused = this.away = false;
    this.line = -1;
    this.brief = 0;
    this.said = "";
    this.ripple = this.trail = null;
    this.typed = [];
    this.#spots = [...this.#targets];
    this.#avoid = [];
    this.follow();
    return back;
  }

  pause(): void {
    if (!this.playing) return;
    if (!this.paused) {
      this.paused = true;
      this.#clock!.hold();
      return;
    }
    for (const [part, to] of this.#scrolled) part.scrollTop = to;
    this.#scrolled.clear();
    this.paused = this.away = false;
    this.follow();
    this.#clock!.go();
  }

  /** You scroll the page under the Guide: a demo waits. */
  #scroll(part: HTMLElement | null, by: number): void {
    if (!part) return;
    if (this.playing) {
      if (!this.#scrolled.has(part)) this.#scrolled.set(part, part.scrollTop);
      if (!this.paused) {
        this.paused = this.away = true;
        this.#clock!.hold();
      }
    }
    part.scrollTop += by;
    this.follow();
  }

  // ---------------------------------------------------------------- what the demo draws (demo.ts)
  get spots(): readonly HTMLElement[] {
    return this.#spots;
  }
  light(els: readonly (HTMLElement | null)[]): void {
    this.#spots = [...new Set(els.filter((el) => el !== null))];
    this.follow();
    this.place();
  }
  /** Is a control lit (null: it is in what the demo shows, or nothing is lit)? */
  lights(el: HTMLElement): boolean | null {
    if (!this.#spots.length || this.root?.contains(el)) return null;
    return this.#spots.some((s) => s.contains(el));
  }
  ring(el: HTMLElement | null): void {
    this.#ring = el;
    this.follow();
  }
  /** Words over a field; null: gone. */
  write(el: HTMLElement | null, text: string | null): void {
    if (!el) return;
    const rest = this.typed.filter((t) => t.el !== el);
    this.typed = text === null ? rest : [...rest, { el, text, at: boxOf(el) }];
  }
  keepClear(what: HTMLElement | Box | null): void {
    if (!what) return;
    this.#avoid.push(what);
    this.place();
  }
  /** The card off the place that the pointer goes to, at once. */
  clearWay(to: Point): void {
    if (!meets(grown(this.#cardBox(), CLEAR), { left: to.x, top: to.y, right: to.x, bottom: to.y })) return;
    this.#avoid.push(box(to.x - 70, to.y - 50, 140, 100));
    this.place(false);
  }

  show(what: What, near: HTMLElement | null = null, beside: Beside = {}): Thing {
    const t = new Thing(what, near, beside);
    this.#size(t);
    this.things = [...this.things, t];
    flushSync();
    if (what.kind === "picture") {
      this.#framePicture(t);
      flushSync();
      const live = picture(what.source, t.el!);
      t.fit = live.fit;
      this.#demo!.undo(live.end);
    } else if (what.kind !== "key" && what.kind !== "file") {
      this.#put(t);
      flushSync();
      this.#avoid.push(t.el!);
      this.place();
    }
    this.follow();
    return t;
  }

  /** How wide and high it may be in the window as it is now. */
  #size(t: Thing): void {
    const { what, near } = t;
    if (what.kind === "window") {
      const win = windowSize();
      const room = win.width - (this.cardEl?.offsetWidth ?? 0) - 48;
      t.side = room >= SIDE_MIN;
      t.width = Math.min(what.width, t.side ? room : win.width - 40);
      t.height = what.height;
      t.most = t.side ? undefined : Math.max(200, win.height - BRIEF - 3 * EDGE);
    } else if (what.kind === "list" && isShown(near)) t.width = near.getBoundingClientRect().width;
  }

  /** Its place, by its size and its control. */
  #put(t: Thing): void {
    const by = isShown(t.near) ? boxOf(t.near) : null;
    const size = t.el!.getBoundingClientRect();
    if (t.what.kind === "note") {
      const [at, win] = [this.#noteAt(size, by, t.beside.place ?? "under"), windowSize()];
      // (its control may be out of sight in a window made smaller)
      const held = (v: number, room: number) => Math.max(EDGE, Math.min(v, room - EDGE));
      t.at = { x: held(at.x, win.width - size.width), y: held(at.y, win.height - size.height) };
    } else t.at = placeShown(size, by, windowSize(), { side: t.side, gap: t.side ? 4 : (t.beside.gap ?? 3) });
    // (the card goes under it)
    if (t.most) t.at = { x: t.at.x, y: EDGE };
  }

  #noteAt(size: { width: number; height: number }, near: Box | null, place: NotePlace): Point {
    const win = windowSize();
    if (!near) return { x: (win.width - size.width) / 2, y: win.height - size.height - 60 };
    // (inside: at the right, the names of a graph are at its left)
    if (place === "inside") return { x: near.right - size.width - 14, y: near.top + 12 };
    const under = near.bottom + EDGE;
    if (place === "under" && under + size.height < win.height - EDGE) return { x: near.left, y: under };
    return { x: near.left, y: near.top - EDGE - size.height };
  }

  drop(shown: Shown): void {
    const el = shown.el;
    this.things = this.things.filter((t) => t !== shown);
    if (el) {
      this.#avoid = this.#avoid.filter((a) => a !== el);
      this.#spots = this.#spots.filter((s) => s !== el && !el.contains(s));
      if (this.#ring && el.contains(this.#ring)) this.#ring = null;
    }
    this.follow();
  }

  /** A demo's window whose parts came to need more room (a list that fills) stays in the window, and the card off it (Things.svelte). */
  grew(t: Thing): void {
    if (!this.open || !t.at || !t.el) return;
    const h = t.el.offsetHeight;
    const y = Math.max(EDGE, Math.min(t.at.y, windowSize().height - EDGE - h));
    if (y !== t.at.y) t.at = { x: t.at.x, y };
    flushSync();
    this.follow();
    this.place();
  }

  /** A kept graph at the top of its page, as wide as it. */
  #framePicture(t: Thing): void {
    if (t.what.kind !== "picture") return;
    const { source, page } = t.what;
    const win = windowSize();
    const view = page ? boxOf(page) : box(0, 0, win.width, win.height);
    t.width = Math.max(1, width(view) - 24);
    t.height = Math.min((source.offsetHeight * t.width) / Math.max(1, source.offsetWidth), win.height * 0.42);
    t.at = { x: view.left + 12, y: view.top + 8 };
    t.height = Math.max(100, Math.min(t.height, win.height - t.at.y - BRIEF - 3 * EDGE));
    flushSync();
    t.fit?.();
  }

  /** The control's page scrolled so that it is in sight under a kept graph (when the graph is over that page). */
  under(kept: Thing, control: HTMLElement): void {
    const [page] = pagesOf(control)[0] ?? [];
    if (!page || !kept.el) return;
    const over = kept.el.getBoundingClientRect();
    const view = page.getBoundingClientRect();
    if (over.right <= view.left || over.left >= view.right) return;
    page.scrollTop += control.getBoundingClientRect().top - (over.bottom + 14);
    this.follow();
  }

  // ---------------------------------------------------------------- the markers
  #showMarkers(): void {
    scrollAllIntoSight(shownOf(this.#targets));
    this.#markers = [];
    let n = 0;
    const pages = new Map<HTMLElement, Marker[]>();
    for (const a of this.#actions) {
      if (!a.say) continue;
      n++;
      const [el] = shownOf(controlOf(a)?.() as Found);
      if (!el) continue;
      const { x = 0.5, y = 0.5 } = a as { x?: number; y?: number };
      const m = { el, x, y, n };
      this.#markers.push(m);
      const page = pagesOf(el)[0]?.[0];
      if (page) pages.set(page, [...(pages.get(page) ?? []), m]);
    }
    for (const [page, marks] of pages) this.#pageTo(page, marks);
    this.follow();
    this.place(false);
    if (this.all) this.#planNext(2600 + 1200 * this.#markers.length);
  }

  #pageTo(page: HTMLElement, marks: Marker[]): void {
    const win = windowSize();
    let view = boxOf(page);
    view = { ...view, top: Math.max(0, view.top), bottom: Math.min(win.height, view.bottom) };
    const controls = marks.flatMap(({ el, x, y }) => {
      const r = el.getBoundingClientRect();
      let [top, bottom] = [r.top, r.bottom];
      for (const [part, inner] of viewsOf(el)) {
        if (part === page) break;
        [top, bottom] = [Math.max(top, inner.top), Math.min(bottom, inner.bottom)];
      }
      const [left, right] = [Math.max(r.left, view.left), Math.min(r.right, view.right)];
      const mark = disc({ x: left + (right - left) * x, y: 0 });
      const drawn = bottom - top >= 2 && right - left >= 2 && mark.left >= view.left && mark.right <= view.right;
      return drawn ? [{ top, height: bottom - top, y }] : [];
    });
    const lit = shownOf(this.#spots)
      .filter((el) => page.contains(el))
      .map((el) => {
        const r = el.getBoundingClientRect();
        const wide = Math.max(0, Math.min(r.right, view.right) - Math.max(r.left, view.left));
        return { top: r.top, height: r.height, width: wide };
      });
    const most = page.scrollHeight - page.clientHeight;
    const to = pageToMarkers({ view, at: Math.round(page.scrollTop), most, marks: controls, lit });
    if (to !== null) page.scrollTop = to;
  }

  /** The markers in sight, whole; the card isn't counted. */
  #inSight(): Mark[] {
    const { width: w, height: h } = windowSize();
    return this.#markers.flatMap(({ el, x, y, n }) => {
      if (!isShown(el)) return [];
      const b = boxOf(el);
      if (width(b) < 2 || height(b) < 2) return [];
      const at = { x: b.left + width(b) * x, y: b.top + height(b) * y };
      const mark = disc(at);
      const whole = holds(box(0, 0, w, h), mark) && viewsOf(el).every(([, view]) => holds(view, mark));
      return whole ? [{ n, at }] : [];
    });
  }

  // ---------------------------------------------------------------- where things are
  /** What is lit, ringed, typed over and marked, measured again; the card placed again when that moved. */
  follow(): void {
    if (!this.open) return;
    const holes = holesFor(shownOf(this.#spots).map(boxOf), windowSize());
    const ringed = this.#ring && isShown(this.#ring) ? grown(boxOf(this.#ring), 3) : null;
    if (!same(ringed, this.ringed)) this.ringed = ringed;
    const typed = this.typed.map((t) => ({ ...t, at: boxOf(t.el) }));
    if (typed.some((t, n) => !same(t.at, this.typed[n].at))) this.typed = typed;
    if (!same(holes, this.holes)) {
      this.holes = holes;
      this.#placeSoon();
    }
    this.#demo?.drawCurves();
    this.mark();
  }

  /** The markers drawn: those that the card and the open list of steps leave free. */
  mark(): void {
    if (!this.#markers.length && !this.marks.length) return;
    const over = [this.#cardBox()];
    if (this.listOpen && this.listEl) over.push(this.#boxHere(this.listEl));
    const marks = this.#inSight().filter((m) => !over.some((o) => meets(o, disc(m.at))));
    if (!same(marks, this.marks)) this.marks = marks;
  }

  #boxHere(el: HTMLElement): Box {
    const { left, top, right, bottom } = el.getBoundingClientRect();
    return { left, top, right, bottom };
  }

  #cardBox(): Box {
    return box(this.card.x, this.card.y, this.cardEl?.offsetWidth ?? 0, this.cardEl?.offsetHeight ?? 0);
  }

  #placeSoon(): void {
    clearTimeout(this.#cardTimer);
    this.#cardTimer = setTimeout(() => this.open && this.place(), CARD_MS);
  }

  /** The card where it covers least; `stay`: where it is while that is as good. */
  place(stay = true): void {
    if (!this.open || !this.cardEl || !this.face) return;
    const card = this.cardEl;
    const [off, markers] = [this.#keepOff(), this.#inSight().map((m) => m.at)];
    const best = () =>
      placeCard({
        card: { width: card.offsetWidth, height: card.offsetHeight },
        win: windowSize(),
        lit: this.holes,
        ...off,
        pointer: this.playing && this.arrived ? this.pointer : null,
        markers,
        now: stay ? this.card : null,
      });
    let { cost, ...to } = best();
    // (it stays smaller until the demo, or the step, ends, or the window is resized)
    let is = this.brief;
    for (let smaller = is + 1; cost > 0 && smaller <= (this.playing ? 2 : 1); smaller++) {
      this.brief = smaller;
      flushSync();
      const { cost: less, ...there } = best();
      if (muchLess(less, cost)) [cost, to, is] = [less, there, smaller];
    }
    if (this.brief !== is) {
      this.brief = is;
      flushSync();
    }
    if (!same(to, this.card)) {
      this.card = to;
      this.listOpen = false;
    }
    this.mark();
  }

  /** Does the card lie over some of a control? */
  covers(el: HTMLElement): boolean {
    return meets(this.#cardBox(), boxOf(el));
  }

  /** What the card keeps off: what the demo uses (`avoid`), then the step's own; the last of them, and a window, 8
   * times. */
  #keepOff(): { avoid: [Box, number][]; own: Box[] } {
    const avoid: [Box, number][] = [];
    let own: Box[] = [];
    for (const a of this.#avoid) {
      if (!(a instanceof HTMLElement)) avoid.push([a, 1]);
      else if (isShown(a)) {
        const shown = this.things.find((t) => t.el === a);
        avoid.push([boxOf(a), shown?.what.kind === "window" ? 8 : 1]);
      }
    }
    if (this.#own) {
      try {
        own = shownOf(this.#own()).map(boxOf);
      } catch (e) {
        this.#own = undefined;
        this.#failed(this.steps[this.i], e);
      }
    }
    const last = own.pop();
    if (last) avoid.push([last, 8]);
    else if (avoid.length) avoid[avoid.length - 1][1] = 8;
    return { avoid, own };
  }

  // ---------------------------------------------------------------- the keys, the wheel, the focus
  /** Is a key the Guide's? Not Help's F1, not Alt+F4, not one for a dialog that opened over the Guide. */
  #mine(e: KeyboardEvent): boolean {
    if (!this.open || e.key === "F1" || (e.altKey && e.key === "F4")) return false;
    return !this.#dialogOver();
  }
  #dialogOver(): boolean {
    return [...document.querySelectorAll("dialog[open]")].some((d) => !this.root?.contains(d) && d.matches(":modal"));
  }

  #key(e: KeyboardEvent): void {
    if (!this.#mine(e)) return;
    e.stopImmediatePropagation();
    const on = document.activeElement;
    // (its own press or change is a control's default: only the page doesn't hear of the key)
    const pressed = on instanceof HTMLButtonElement && this.root?.contains(on) && (e.key === "Enter" || e.key === " ");
    if (pressed) return;
    const chord = e.ctrlKey || e.altKey || e.metaKey;
    if (this.listOpen && this.listEl && !chord) {
      if (e.key === "Escape") this.closeList();
      else if (e.key === "Tab") this.#tab(this.listEl, e.shiftKey);
      else if (on instanceof HTMLInputElement) return;
      else this.onlistkey?.(e.key);
      e.preventDefault();
      return;
    }
    e.preventDefault();
    if (chord) return;
    const page = () => {
      const under = this.holes[0] ? pageAt(middle(this.holes[0]), this.root, this.#windows()) : null;
      const [first] = shownOf(this.#targets);
      return under ?? (first ? pageHiding(first) : null);
    };
    const down = (by: (part: HTMLElement) => number) => {
      const part = page();
      if (part) this.#scroll(part, by(part));
    };
    switch (e.key) {
      case "Escape":
        void this.end();
        break;
      case "ArrowRight":
      case "Enter":
      case " ":
        if (!e.repeat || e.key === "ArrowRight") this.next();
        break;
      case "ArrowLeft":
        this.back();
        break;
      case "Tab":
        if (this.cardEl) this.#tab(this.cardEl, e.shiftKey);
        break;
      case "PageDown":
        down((p) => p.clientHeight);
        break;
      case "PageUp":
        down((p) => -p.clientHeight);
        break;
      case "ArrowDown":
        down(() => LINE);
        break;
      case "ArrowUp":
        down(() => -LINE);
        break;
      default:
        if (e.key.toLowerCase() === "r") this.play();
        else if (e.key.toLowerCase() === "p") this.pause();
    }
  }
  /** The open list of steps takes the other keys (StepList.svelte). */
  onlistkey: ((key: string) => void) | null = null;

  /** Tab goes round the Guide's own controls, by way of the Guide itself (its keys then press nothing). */
  #tab(within: HTMLElement, back: boolean): void {
    const stops = [...within.querySelectorAll<HTMLElement>("button, input, [tabindex='0']")].filter(
      (el) => isShown(el) && !(el as HTMLButtonElement).disabled,
    );
    const at = stops.indexOf(document.activeElement as HTMLElement);
    const to = back ? (at < 0 ? stops.length - 1 : at - 1) : at + 1;
    if (stops[to]) stops[to].focus();
    else if (within === this.cardEl) this.focus();
    else stops[back ? stops.length - 1 : 0]?.focus();
  }

  focus(): void {
    this.root?.focus({ preventScroll: true });
  }

  #keepFocus(to: EventTarget | null): void {
    if (!this.open || !(to instanceof Node) || this.root?.contains(to) || this.#dialogOver()) return;
    this.focus();
  }

  #windows(): (HTMLElement | null)[] {
    return this.things.filter((t) => t.scrolls).map((t) => t.el);
  }

  wheel(e: WheelEvent): void {
    const on = e.target as Element;
    const long = on.closest?.("[data-scrolls]");
    if (this.listEl?.contains(on) || (long && long.scrollHeight > long.clientHeight + 1)) return;
    e.preventDefault();
    const lines = e.deltaMode === WheelEvent.DOM_DELTA_LINE ? 20 : e.deltaMode === WheelEvent.DOM_DELTA_PAGE ? 400 : 1;
    if (e.deltaY) this.#scroll(pageAt({ x: e.clientX, y: e.clientY }, this.root, this.#windows()), e.deltaY * lines);
  }

  openList(): void {
    this.listOpen = true;
    flushSync();
    this.mark();
  }
  closeList(): void {
    if (!this.listOpen) return;
    this.listOpen = false;
    this.mark();
    this.focus();
  }

  // ---------------------------------------------------------------- the end
  /** The Guide ends: all put back, then the focus where it was. `now`: the window goes, nothing is waited for. */
  end(now = false): Promise<void> | void {
    if (!this.open) {
      // (the end still waits for an undo, and the window goes)
      if (now) {
        void this.#leave(true);
        void this.#last.putBack(true);
      }
      return;
    }
    this.#turn++;
    const left = this.#leave(now);
    this.open = false;
    clearTimeout(this.#cardTimer);
    for (const off of this.#offs.splice(0)) off();
    return after(left, () =>
      after(this.#last.putBack(now), () => {
        if (!now) this.#giveFocus();
      }),
    );
  }

  /** A step's own button: the Guide ends, then it acts. */
  press(act: () => void): void {
    void after(this.end(), act);
  }

  /** The focus to the control that had it when it is there, on and wholly in sight, else to the first such control of
   * the Guide's part of the page, else of the window. Nothing scrolls. */
  #giveFocus(): void {
    const usable = (el: Element | null): el is HTMLElement =>
      isShown(el) && el.tabIndex >= 0 && !(el as HTMLButtonElement).disabled && !el.closest("[inert], [aria-disabled='true']") && allSeen(el, 0.5);
    const first = (root: Element | null) =>
      [...(root?.querySelectorAll("button, input, select, textarea, summary, a[href], [tabindex]") ?? [])].find(usable);
    // (a control that a step took away is made again: another element with its name)
    const again = this.#hadName && !this.#had?.isConnected ? named(this.#hadName) : null;
    const had = [this.#had, again].find(usable);
    const to = had ?? (first(document.querySelector(this.options.host)) ?? first(document.body));
    to?.focus({ preventScroll: true });
  }
}

/** The Guide over the window, at its first step that shows. */
export function openGuide(steps: readonly Step[], options: GuideOptions): Guide {
  return new Guide(steps, options);
}
