// The edits of the EQ shown, shared by the filters editor, the handles and the floating graph: editingOf(eq).
//
// For the other units:
// - editingOf(eq).beginManual = (how) => ... : begins an empty manual EQ and shows it (W6; how: "from EQ graph"). A
//   double-click on the EQ graph with no EQ calls it, then adds its filter.
// - editingOf(eq).undoChanges = fn while the live edit of a profile can be undone, else null (W7): the button Undo
//   changes at the right end of the filters' tools.
// - editingOf(eq).cancel = Cancel's element while a job runs, else null (W6): the floating graph never lies over it.
// - editingOf(eq).adjust = where Adjust the target's window lies over the window's page (px from its top-left, as Rust
//   tells it: adjust-place) while it is open, else null: the floating graph shows then too, clear of it.
// - editingOf(eq).edited: are the filters others than the EQ began with, in any order?

import { untrack } from "svelte";
import { call } from "../../../lib/api";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import { isShown } from "../../../lib/ui/dom";
import { newestLast } from "../../main/newest";
import { words, type MakeEq } from "../layout/eq.svelte";
import type { Box } from "./place";
import { filtersKey, limitOf, NEW_FILTER, scaleTop, type Limit, type Value } from "./values";

const all = new WeakMap<MakeEq, Editing>();

export function editingOf(eq: MakeEq): Editing {
  let editing = all.get(eq);
  if (!editing) all.set(eq, (editing = new Editing(eq)));
  return editing;
}

let manual = 0;
let ids = 0;

export class Editing {
  readonly eq: MakeEq;
  /** The filters the EQ shown began with. */
  began = $state.raw<readonly EqFilter[]>([]);
  /** One more each time the columns hold other filters than before: what is typed in a box then goes. */
  made = $state(0);
  /** The dB at the top of the sliders: it stays while a slider or a handle is held. */
  top = $state(12);

  /** The filters editor, what scrolls its columns, and its Add filter and "Show the graph while you edit". */
  editor = $state.raw<HTMLElement | undefined>();
  strip = $state.raw<HTMLElement | undefined>();
  addButton = $state.raw<HTMLElement | undefined>();
  liveBox = $state.raw<HTMLElement | undefined>();

  /** Show the graph while you edit, and the place you gave it. */
  live = $state(true);
  place = $state.raw<Box | null>(null);

  beginManual: ((how: string) => void) | null = null;
  undoChanges = $state.raw<(() => void) | null>(null);
  cancel = $state.raw<HTMLElement | null>(null);
  adjust = $state.raw<Box | null>(null);

  readonly filters = $derived.by((): readonly EqFilter[] => this.eq.shown?.filters ?? []);
  readonly edited = $derived(filtersKey(this.filters) !== filtersKey(this.began));

  /** The filters, the sliders' top and "edited" as the page draws them: a demo of the Guide's in place of yours. */
  readonly seen = $derived.by((): readonly EqFilter[] => this.eq.onPage.shown?.filters ?? []);
  readonly seenTop = $derived.by(() => {
    const { guided, shown } = this.eq;
    return guided?.eq ? Math.max(scaleTop(this.seen, this.limit("gain")), shown ? this.top : 0) : this.top;
  });
  readonly seenEdited = $derived.by(() => {
    const { guided } = this.eq;
    return guided?.eq ? filtersKey(this.seen) !== filtersKey(guided.run?.result.filters ?? this.began) : this.edited;
  });

  #id: string | undefined;
  #filters: readonly EqFilter[] | undefined;
  /** Each filter's own number: it stays with it through edits and Sort. */
  #ids: number[] = [];
  /** One more when the filters were put there anew: an Undo from before does nothing. */
  #turn = 0;
  #saveLive: (on: boolean) => void;
  #savePlace: (place: Box | null) => void;

  constructor(eq: MakeEq) {
    this.eq = eq;
    const ui = untrack(() => eq.shell.app.ui);
    this.live = ui.live_graph !== false;
    const kept = ui.live_graph_place as unknown;
    if (Array.isArray(kept) && kept.length === 4 && kept.every(Number.isFinite)) {
      const [x, y, w, h] = kept as number[];
      this.place = { x, y, w, h };
    }
    const save = (key: string, value: boolean | number[] | null) =>
      call("app_set_ui", { key, value }).catch((e: unknown) => eq.say(words(e)));
    this.#saveLive = newestLast((on: boolean) => save("live_graph", on), this.live);
    this.#savePlace = newestLast((p: Box | null) => save("live_graph_place", p && [p.x, p.y, p.w, p.h]), this.place);
  }

  limit(value: Value): Limit {
    return limitOf(this.eq.state?.limits ?? {}, value);
  }

  /** Called as the EQ shown changes, and before each edit: another EQ, or filters put there by another part, begins
   * anew. */
  follow(): void {
    untrack(() => {
      const shown = this.eq.shown;
      if (shown?.id !== this.#id) {
        this.#id = shown?.id;
        this.began = shown?.began ?? shown?.filters ?? [];
      }
      if (shown?.filters === this.#filters) return;
      this.#filters = shown?.filters;
      this.#ids = this.filters.map(() => ++ids);
      this.#turn++;
      this.#madeAgain();
    });
  }

  #madeAgain(): void {
    this.made++;
    this.top = scaleTop(this.filters, this.limit("gain"));
  }

  /** Other filters in the columns. The focus stays on the control of its name; when that filter is gone, on the last
   * filter's, or on Add filter. */
  #give(filters: readonly EqFilter[], own: number[], sameEq = false): void {
    const [, control, n] = /^(filter-[a-z-]+):(\d+)$/.exec(this.#focused()?.dataset.guide ?? "") ?? [];
    if (control && Number(n) > filters.length) {
      const next = this.editor?.querySelector<HTMLElement>(`[data-guide="${control}:${filters.length}"]`);
      (next ?? this.addButton)?.focus({ preventScroll: true });
    }
    [this.#filters, this.#ids] = [filters, own];
    if (sameEq) this.eq.showEq({ ...this.eq.shown!, filters });
    else this.eq.edit(filters);
    this.#madeAgain();
  }

  #focused(): HTMLElement | null {
    const at = document.activeElement;
    return at instanceof HTMLElement && this.editor?.contains(at) ? at : null;
  }

  /** A step of an edit of filter `i`: only what shows that filter is drawn again. */
  change(i: number, part: Partial<EqFilter>): void {
    this.follow();
    const now = this.filters[i];
    if (!now || Object.entries(part).every(([key, v]) => now[key as keyof EqFilter] === v)) return;
    this.#filters = this.filters.with(i, { ...now, ...part });
    this.eq.edit(this.#filters);
  }

  /** After an edit: a gain past the sliders' scale makes the scale taller. */
  fit(): void {
    if (this.filters.some((f) => Math.abs(f.gain) > this.top)) this.top = scaleTop(this.filters, this.limit("gain"));
  }

  add(filter: EqFilter = NEW_FILTER): void {
    this.follow();
    if (this.eq.shown) this.#give([...this.filters, { ...filter }], [...this.#ids, ++ids]);
  }

  /** A double-click on the EQ graph: a filter there; with no EQ, a manual EQ begins with it. */
  addFromGraph(filter: EqFilter): void {
    if (!this.eq.shown) {
      if (this.beginManual) this.beginManual("from EQ graph");
      else this.eq.showEq({ id: `manual#${++manual}`, filters: [] });
    }
    this.add(filter);
  }

  /** Filter `i` off the list, said with Undo: back after the filter that was before it, wherever that is by then. */
  remove(i: number): void {
    this.follow();
    const [gone, id, before] = [this.filters[i], this.#ids[i], this.#ids[i - 1]];
    if (!gone) return;
    const turn = this.#turn;
    this.#give(this.filters.toSpliced(i, 1), this.#ids.toSpliced(i, 1));
    const undo = () => {
      this.follow();
      if (this.#turn !== turn) return;
      const at = before === undefined ? 0 : this.#ids.indexOf(before) + 1 || this.#ids.length;
      this.#give(this.filters.toSpliced(at, 0, gone), this.#ids.toSpliced(at, 0, id));
    };
    this.eq.say(`Removed filter ${i + 1}`, { undo });
  }

  /** The whole column of filter `i` in sight beside the dB, while the filters show. Sideways only, so the page stays
   * where it is; not when it is whole already, or the columns would jump at each press of a handle. To the left end,
   * which the floating graph covers the least. */
  reveal(i: number): void {
    const { strip } = this;
    const [labels, column] = [strip?.querySelector(".labels"), strip?.querySelectorAll(".column")[i]];
    if (!strip || !labels || !column || !isShown(strip)) return;
    const [from, to] = [labels.getBoundingClientRect().right, strip.getBoundingClientRect().right];
    const { left, right } = column.getBoundingClientRect();
    if (left < from - 0.5 || right > to + 0.5) strip.scrollLeft += left - from;
  }

  sort(): void {
    this.follow();
    const order = this.filters.map((f, i) => ({ f, id: this.#ids[i] })).sort((a, b) => a.f.freq - b.f.freq);
    if (!order.some(({ f }, i) => f !== this.filters[i])) return;
    // (the same EQ in another order: written into no profile, unless that has edits already)
    this.#give(order.map((o) => o.f), order.map((o) => o.id), !this.undoChanges);
  }

  undoAll(): void {
    this.follow();
    this.#turn++;
    this.#give(this.began, this.began.map(() => ++ids));
  }

  // ---------------------------------------------------------------- the floating graph

  setLive(on: boolean): void {
    this.live = on;
    this.#saveLive(on);
  }

  /** null: the app's own place and size. */
  setPlace(place: Box | null): void {
    this.place = place;
    this.#savePlace(place);
  }
}
