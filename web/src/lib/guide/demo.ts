// A demo as it plays (tour.py's _play and Api): the actions in order, and the toolkit of a demo's own moves. It draws
// through the Guide (guide.svelte.ts); its time is a Clock's; what it changes goes back by its Stage.

import { SEARCH_FROM } from "../ui/select";
import { Stopped, eased, type Clock } from "./clock";
import { Curve, type GraphPlace } from "./graph";
import type { Thing } from "./shown.svelte";
import type { Guide } from "./guide.svelte";
import type { Action, Demo, MenuRow, NotePlace, Shown, ShownRows, ShownWindow, Target, Where, Words } from "./index";
import { allSeen, boxOf, pagesOf, scrollIntoSight } from "./measure";
import { height, width, type Box, type Point } from "./place";
import { one, Stage } from "./staging";

export const said = (words: Words): string => (typeof words === "function" ? words() : words);

const CLICK = 500;
const REST = 900;
const LETTER_MS = 75;
const GLIDE_MS = 650;
/** a control that isn't there: its place in the demo is this long */
const MISSED_MS = 400;
/** the rows of a long list that a choice shows, round the one it goes to */
const ROWS = 9;

/** The control that an action is about; null: it has none (key, wait, run). */
export function controlOf(a: Action): Target | null {
  if ("at" in a) return a.at;
  if ("click" in a) return a.click;
  if ("type" in a) return a.type;
  if ("drag" in a) return a.drag;
  if ("note" in a) return a.note;
  if ("spot" in a) return a.spot;
  return null;
}

export class Player extends Stage implements Demo {
  #guide: Guide;
  #clock: Clock;
  #curves = new Set<Curve>();

  constructor(guide: Guide, clock: Clock) {
    super();
    this.#guide = guide;
    this.#clock = clock;
  }

  /** The curves follow the graph's scale and its view. */
  drawCurves(): void {
    for (const c of this.#curves) c.draw();
  }

  #live(): Guide {
    if (this.#clock.stopped) throw new Stopped();
    return this.#guide;
  }

  async play(actions: readonly Action[]): Promise<void> {
    let line = -1;
    for (const a of actions) {
      const g = this.#live();
      if (a.say) {
        g.line = ++line;
        g.said = said(a.say);
      }
      if ("wait" in a) await this.wait(a.wait);
      else if ("run" in a) {
        await a.run(this);
      } else if ("key" in a) await this.key(a.key, a.hold);
      else await this.#act(a);
    }
    await this.wait(MISSED_MS);
  }

  async #act(a: Exclude<Action, { wait: number } | { run: unknown } | { key: string }>): Promise<void> {
    const g = this.#live();
    const el = one(controlOf(a));
    if ("spot" in a) {
      const found = [a.spot()].flat().map((f) => one(f as Where));
      if (el) {
        scrollIntoSight(el);
        this.lightOnly(...found);
        g.place(false);
      }
      return this.wait(150);
    }
    if ("note" in a) return this.note(said(a.text), el, a);
    if ("drag" in a) return this.#drag(a, el);
    if (!el) return this.wait(a.hold ?? MISSED_MS);
    // (what the pointer goes to is lit too)
    scrollIntoSight(el);
    if (g.lights(el) === false) this.light(el);
    const types = "type" in a;
    const p = this.point(el, a.x ?? (types ? 0.25 : 0.5), a.y ?? 0.5);
    if (!p) return this.wait(a.hold ?? MISSED_MS);
    await this.move(p, a.ms);
    if (a.ring !== false) this.ring(el);
    if (!("at" in a)) await this.ripple();
    if (types) await this.#letters(el, said(a.text));
    if (a.then) {
      const back = a.then(this);
      if (back instanceof Promise) {
        this.ring(null);
        await back;
      } else if (back) this.undo(back);
    }
    await this.wait(a.hold ?? ("click" in a ? CLICK : REST));
    this.ring(null);
    if (types && !a.keep) this.untype(el);
  }

  async #drag(a: Extract<Action, { drag: Target }>, el: HTMLElement | null): Promise<void> {
    const g = this.#live();
    if (el) scrollIntoSight(el);
    if (el && g.lights(el) === false) this.light(el);
    const from = this.point(el, ...a.from);
    const to = this.point(el, ...a.to);
    if (!from || !to) return this.wait(a.hold ?? MISSED_MS);
    await this.move(from);
    this.ring(el);
    if (a.undo) this.undo(a.undo);
    await this.move(to, a.ms ?? 900, (part) => {
      g.trail = [from, g.pointer!];
      a.set?.(part);
      if (a.label) g.said = a.label(part);
    });
    await this.wait(a.hold ?? CLICK);
    g.trail = null;
    this.ring(null);
  }

  // ---------------------------------------------------------------- the pointer
  wait(ms: number): Promise<void> {
    return this.#clock.wait(ms);
  }

  async move(to: Point | null, ms = GLIDE_MS, also?: (part: number) => void): Promise<void> {
    if (!to) return;
    const g = this.#live();
    g.clearWay(to);
    const from = g.pointer ?? to;
    await this.#clock.frames(ms, (part) => {
      const k = eased(part);
      g.pointer = { x: from.x + (to.x - from.x) * k, y: from.y + (to.y - from.y) * k };
      also?.(part);
    });
    g.arrived = true;
  }

  moveTo(to: Where, o: { x?: number; y?: number; ms?: number } = {}): Promise<void> {
    return this.move(this.point(to, o.x, o.y), o.ms);
  }

  async ripple(): Promise<void> {
    const g = this.#live();
    await this.#clock.frames(420, (part) => (g.ripple = part));
    g.ripple = null;
  }

  async at(on: Where, o: { x?: number; y?: number; hold?: number; say?: string } = {}): Promise<void> {
    if (o.say !== undefined) this.say(o.say);
    const p = this.point(on, o.x, o.y);
    if (!p) return this.wait(o.hold ?? 700);
    await this.move(p);
    this.ring(on);
    await this.wait(o.hold ?? 700);
    this.ring(null);
  }

  async click(on: Where, o: { x?: number; y?: number; hold?: number } = {}): Promise<void> {
    const p = this.point(on, o.x, o.y);
    if (!p) return this.wait(o.hold ?? 300);
    await this.move(p);
    this.ring(on);
    await this.ripple();
    await this.wait(o.hold ?? 300);
    this.ring(null);
  }

  async type(over: Where, text: string, o: { keep?: boolean; hold?: number; x?: number } = {}): Promise<void> {
    const el = one(over);
    const p = this.point(el, o.x ?? 0.25);
    if (!el || !p) return this.wait(o.hold ?? CLICK);
    await this.move(p);
    await this.ripple();
    await this.#letters(el, text);
    await this.wait(o.hold ?? CLICK);
    if (!o.keep) this.untype(el);
  }

  async #letters(el: HTMLElement, text: string): Promise<void> {
    const g = this.#live();
    const all = [...text];
    for (let n = 0; n <= all.length; n++) {
      g.write(el, all.slice(0, n).join(""));
      if (n < all.length) await this.wait(LETTER_MS);
    }
  }

  untype(over: Where): void {
    this.#live().write(one(over), null);
  }

  tween(ms: number, fn: (part: number) => void): Promise<void> {
    return this.#clock.frames(ms, (part) => fn(eased(part)));
  }

  point(on: Where, x = 0.5, y = 0.5): Point | null {
    const g = this.#live();
    const el = one(on);
    if (!el) return null;
    scrollIntoSight(el);
    g.follow();
    const b = boxOf(el);
    return width(b) < 2 || height(b) < 2 ? null : { x: b.left + width(b) * x, y: b.top + height(b) * y };
  }

  // ---------------------------------------------------------------- the card and the light
  say(words: string): void {
    this.#live().said = words;
  }
  ring(round: Where): void {
    this.#live().ring(one(round));
  }
  light(...controls: Where[]): void {
    const g = this.#live();
    g.light([...g.spots, ...controls.map(one)]);
  }
  lightOnly(...controls: Where[]): void {
    this.#live().light(controls.map(one));
  }
  keepClear(what: Where | Box): void {
    this.#live().keepClear(what && typeof what === "object" && "left" in what ? what : one(what as Where));
  }

  // ---------------------------------------------------------------- what the demo shows
  async note(text: string, near?: Where, o: { hold?: number; place?: NotePlace } = {}): Promise<void> {
    const g = this.#live();
    const el = one(near);
    if (el) scrollIntoSight(el);
    const note = g.show({ kind: "note", text }, el, { place: o.place });
    await this.wait(o.hold ?? 1400);
    g.drop(note);
  }

  async key(cap: string, hold = REST): Promise<void> {
    const g = this.#live();
    const key = g.show({ kind: "key", text: cap });
    await this.wait(hold);
    g.drop(key);
  }

  file(name: string): Shown {
    return this.#live().show({ kind: "file", text: name });
  }

  list(
    under: Where,
    rows: readonly string[],
    { chosen = -1, long = rows.length > SEARCH_FROM, search }: { chosen?: number; long?: boolean; search?: string } = {},
  ): ShownRows {
    const items = rows.map((text) => ({ text }));
    return this.#live().show({ kind: "list", rows: items, chosen, long, search }, one(under), { gap: 2 });
  }

  menu(under: Where, rows: readonly (MenuRow | null)[]): ShownRows {
    return this.#live().show({ kind: "menu", rows }, one(under), { gap: 2 });
  }

  async row(of: ShownRows, i: number, o: { hold?: number; click?: boolean } = {}): Promise<void> {
    await this.moveTo(of.row(i), { x: 0.3, ms: 420 });
    of.mark(i);
    await this.wait(o.hold ?? 350);
    if (!o.click) return;
    await this.ripple();
    await this.wait(200);
  }

  async choose(box: Where, items: readonly string[], chosen: number, to: number): Promise<void> {
    if (!items.length || to < 0) return this.wait(300);
    const from = Math.max(0, Math.min(to - Math.floor(ROWS / 2), items.length - ROWS));
    const rows = items.slice(from, from + ROWS);
    const list = this.list(box, rows, { chosen: chosen - from, long: items.length > SEARCH_FROM });
    await this.wait(250);
    const last = to - from;
    let i = chosen >= from && chosen < from + rows.length ? chosen - from : 0;
    for (; ; i += Math.sign(last - i)) {
      await this.moveTo(list.row(i), { x: 0.3, ms: 220 });
      list.mark(i);
      await this.wait(90);
      if (i === last) break;
    }
    await this.ripple();
    await this.wait(150);
    this.close(list);
    this.stageWords(box, items[to]);
    await this.wait(300);
  }

  window(...[part, props, o]: Parameters<Demo["window"]>): ShownWindow {
    const { near, ...size } = o;
    return this.#live().show({ kind: "window", part, props, ...size }, one(near));
  }

  close(shown: Shown): void {
    this.#live().drop(shown as Thing);
  }

  // ---------------------------------------------------------------- the graph
  async keepGraph(graph: GraphPlace, control?: Where): Promise<void> {
    const g = this.#live();
    const plot = graph.el();
    const keep = one(control);
    if (!plot) return this.wait(250);
    if (keep) scrollIntoSight(keep);
    if (!keep || !(allSeen(plot, 2) && allSeen(keep, 2))) {
      scrollIntoSight(plot, 10);
      if (keep) scrollIntoSight(keep);
    }
    g.follow();
    if (allSeen(plot, 2) && (!keep || allSeen(keep, 2))) {
      const lit = [...g.spots];
      this.light(plot);
      g.place();
      if (!g.covers(plot)) return this.wait(200);
      // (a small window: the card has room beside a smaller picture of the graph only)
      g.light(lit);
    }
    const kept = g.show({ kind: "picture", source: plot, page: pagesOf(plot)[0]?.[0] ?? null });
    if (keep) g.under(kept, keep);
    this.light(kept.el);
    await this.wait(250);
  }

  curve(on: GraphPlace, o: ConstructorParameters<typeof Curve>[1]): Curve | null {
    this.#live();
    if (!on.f().length || !on.el()) return null;
    const curve = new Curve(on, o);
    this.#curves.add(curve);
    this.undo(() => {
      this.#curves.delete(curve);
      curve.remove();
    });
    return curve;
  }

  async morph(curve: Curve | null, from: readonly (number | null)[], to: readonly (number | null)[], ms = 1300) {
    if (!curve) return this.wait(ms);
    await this.tween(ms, (part) =>
      curve.set(from.map((v, i) => (v === null || to[i] === null ? null : v + ((to[i] ?? v) - v) * part))),
    );
  }
}
