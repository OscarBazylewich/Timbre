// The EQs made in this session (1.7.17's session_runs): each calculation and each EQ made by hand, the one shown, and
// its result shown. runsOf(eq) is the page's one list, for this unit and for Your result:
// - runs.list, the oldest first (EQs that you made shows it the newest first); runs.run and runs.result: what is
//   shown; runs.orig and runs.edited: its filters as they began, and whether eq.shown's differ;
// - runs.show(run) puts a run on the page, runs.show(null) none: the run that leaves keeps its edited filters.
//   runs.select(id) puts another result of the run shown there, without the edits, which its message's Undo brings back;
// - runs.close(): Close on an EQ made by hand, back to what was shown when it began;
// - runs.ownName: the File name typed in Your result ("" for the one made by itself): a copy keeps it, and another
//   run shown empties it;
// - runs.onHistory: called when a calculated EQ is first shown, which is when History gets its entry.
//
// The names given to eq.showEq are the ones the live edit of a profile works with (rust\studio\src\live.rs): the same
// each time an EQ is shown again with its edits; "#<n>" more for a result shown again without them; and
// "profile:<id>:<n>" for an EQ begun from a profile.

import { untrack } from "svelte";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { JsonValue } from "../../../lib/api/types/JsonValue.gen";
import type { RunPayload } from "../../../lib/api/types/RunPayload.gen";
import type { MakeEq } from "../layout/eq.svelte";

export interface Result {
  id: number;
  filters: readonly EqFilter[];
  /** an EQ made by hand: its filters as it began */
  start?: readonly EqFilter[];
  n_filters: number;
  rms: number | null;
  max_boost: number;
  [more: string]: unknown;
}

export interface Run {
  key: string;
  /** its way: modeName's keys. An EQ of History can have one of the website's two */
  mode: string;
  /** its number in "#3" */
  n: number;
  results: readonly Result[];
  pick: number;
  best: number;
  seconds: number;
  settings: Record<string, unknown>;
  pick_case?: string | null;
  ear_db?: number | null;
  /** what it was made for: none for an EQ made by hand without files */
  device?: string;
  target_name?: string;
  target_file?: string;
  meas_files?: readonly string[];
  /** an EQ made by hand: where it began ("from KZ.txt"), its name there, its profile, and what was left out of it */
  source?: string;
  source_name?: string;
  profile?: string | null;
  left_out?: readonly string[];
  /** the result shown last, and its name for eq.showEq */
  selected?: number;
  shownId?: string;
  /** how often each result was shown without edits */
  showings?: Readonly<Record<number, number>>;
  /** its edited filters while another run is shown */
  edit?: readonly EqFilter[];
  /** an EQ of History shown again: "Monday 14:05", and its entry's base */
  when?: string;
  history?: string;
  /** never shown yet: History has no entry of it */
  historyDue?: boolean;
}

/** An EQ made by hand, before it is one. */
export interface Begun {
  filters: readonly Partial<EqFilter>[];
  source: string;
  name?: string;
  profile?: string | null;
  leftOut?: readonly string[];
}

const MODES: Readonly<Record<string, string>> = {
  site_single: "Website AutoEQ",
  site_sweep: "Website best settings",
  best_fit: "Best fit",
  autoeq: "AutoEq",
  manual: "Manual",
};
export const modeName = (mode: string): string => MODES[mode] ?? mode;

const KEPT_RUNS = 20;

/** Filters as the page has them: one switched off in a file or a copy stays off. */
const whole = (filters: readonly Partial<EqFilter>[]): EqFilter[] =>
  filters.map((f) => ({
    enabled: f.enabled !== false,
    type: f.type || "PK",
    freq: f.freq ?? 0,
    gain: f.gain ?? 0,
    q: f.q ?? 1,
  }));

/** The same filters in another order (after Sort) are the same EQ. */
export const filtersKey = (filters: readonly EqFilter[]): string =>
  filters
    .map((f) => [f.enabled !== false, f.type, f.freq, f.gain, f.q].join(" "))
    .sort()
    .join("\n");

interface Kept {
  list: Run[];
  shown: string | null;
  count: number;
  before: { key: string; back: string | null } | null;
}

export class Runs {
  readonly eq: MakeEq;
  list = $state.raw<readonly Run[]>([]);
  run = $state.raw<Run | null>(null);
  onHistory: ((run: Run) => void) | null = null;
  ownName = $state("");

  readonly result = $derived(this.run?.results.find((r) => r.id === this.run?.selected) ?? null);
  readonly orig = $derived<readonly EqFilter[]>(this.result?.start ?? this.result?.filters ?? []);
  readonly edited = $derived.by(() => {
    const { shown } = this.eq;
    return this.run !== null && shown !== null && filtersKey(shown.filters) !== filtersKey(this.orig);
  });

  #count = 0;
  /** The last EQ begun by hand, and the run shown when it was: what its Close goes back to. */
  #before: Kept["before"] = null;

  constructor(eq: MakeEq) {
    this.eq = eq;
    const kept = untrack(() => eq.shell.kept("eq-runs")) as unknown as Kept | undefined;
    if (!kept) return;
    this.list = kept.list;
    this.#count = kept.count;
    this.#before = kept.before;
    const run = this.list.find((r) => r.key === kept.shown);
    if (run) this.#put(run);
  }

  /** What the page keeps while its web view is gone. */
  kept(): JsonValue {
    const list = this.run ? this.#left(this.run) : this.list;
    const kept = { list, shown: this.run?.key ?? null, count: this.#count, before: this.#before };
    return kept as unknown as JsonValue;
  }

  // ---------------------------------------------------------------- the list

  /** `run` as the newest; with KEPT_RUNS there already, the oldest goes that isn't shown and has no edits. */
  #keep(run: Run): void {
    const rest = this.list.filter((r) => r.key !== run.key);
    while (rest.length >= KEPT_RUNS) {
      const at = rest.findIndex((r) => r.key !== this.run?.key && !r.edit);
      rest.splice(Math.max(at, 0), 1);
    }
    this.list = [...rest, run];
  }

  #replace(run: Run): void {
    this.list = this.list.map((r) => (r.key === run.key ? run : r));
  }

  /** The list with the run that leaves the page as it stays in it. */
  #left(run: Run): readonly Run[] {
    const shown = this.eq.shown?.filters;
    if (!shown) return this.list;
    let now = run;
    if (run.mode === "manual") {
      const n = shown.filter((f) => f.enabled).length;
      now = { ...run, results: run.results.map((r) => ({ ...r, filters: shown, n_filters: n })) };
    } else if (this.edited) now = { ...run, edit: shown };
    return this.list.map((r) => (r.key === now.key ? now : r));
  }

  /** A calculation's end. An EQ being made by hand (`hand`: on Manual) stays on the page, and the new one waits in
   * the list. */
  finished(payload: RunPayload, hand: boolean): { run: Run; shown: boolean } {
    const n = ++this.#count;
    const run: Run = { ...(payload as unknown as Run), mode: "best_fit", key: `run:${n}`, n };
    const shown = this.run;
    if (hand && shown?.mode === "manual") {
      this.#keep({ ...run, historyDue: true });
      this.#keep(shown);
      return { run, shown: false };
    }
    this.#keep({ ...run, historyDue: true });
    this.show(run);
    return { run, shown: true };
  }

  /** An EQ made by hand from these filters, shown; for the measurement and the target in use, if any. */
  begin({ filters, source, name = "", profile = null, leftOut = [] }: Begun): Run {
    const { eq } = this;
    const n = ++this.#count;
    const start = whole(filters);
    const run: Run = {
      key: `run:${n}`,
      mode: "manual",
      n,
      results: [{ id: 1, filters: start, start, n_filters: start.filter((f) => f.enabled).length, rms: null, max_boost: 0 }],
      pick: 1,
      best: 1,
      seconds: 0,
      settings: {},
      source,
      source_name: name,
      profile,
      left_out: leftOut,
      ...(eq.curves && {
        device: eq.curves.name,
        target_name: eq.curves.target_name,
        target_file: eq.inputs.active_target,
        meas_files: eq.inputs.measurements.filter((m) => m.included).map((m) => m.name),
      }),
    };
    this.#before = { key: run.key, back: this.run?.key ?? null };
    this.#keep(run);
    this.show(run);
    return run;
  }

  /** An EQ of History, shown as one of the session's. */
  again(kept: Omit<Run, "key" | "n">): void {
    const n = ++this.#count;
    const run: Run = { ...kept, key: `run:${n}`, n };
    this.#keep(run);
    this.show(run);
  }

  // ---------------------------------------------------------------- what is shown

  show(run: Run | null): void {
    this.ownName = "";
    if (this.run) this.list = this.#left(this.run);
    if (!run) {
      this.run = null;
      this.eq.showEq(null);
      return;
    }
    const now = this.list.find((r) => r.key === run.key) ?? run;
    if (now.edit) this.#put(now);
    else this.#showResult(now, now.selected ?? now.pick);
    if (!now.historyDue) return;
    this.#change({ historyDue: undefined });
    this.onHistory?.(this.run!);
  }

  /** Another result of the calculated EQ shown, without the edits made to this one: Undo brings them back. */
  select(id: number): void {
    const { run } = this;
    if (run?.results.some((r) => r.id === id)) this.#leaveEdits(() => this.#showResult(run, id));
  }

  /** `go` puts another result of the run shown on the page: the edits that this removes come back with Undo. */
  #leaveEdits(go: () => void): void {
    const { run, edited } = this;
    const edit = edited ? this.eq.shown?.filters : undefined;
    go();
    if (run && edit) this.eq.say("Edits removed", { undo: () => this.#editsBack({ ...run, edit }) });
  }

  /** The result that `was` shows, with its edits, in whatever its run is by now. */
  #editsBack({ key, selected, shownId, edit }: Run): void {
    if (this.run && this.run.key !== key) {
      this.ownName = "";
      this.list = this.#left(this.run);
    }
    const now = this.list.find((r) => r.key === key);
    if (!now) return;
    const back = () => this.#put({ ...now, selected, shownId, edit });
    // (the result that it takes the place of can have edits of its own by then)
    if (this.run?.key === key) this.#leaveEdits(back);
    else back();
  }

  #change(changes: Partial<Run>): void {
    this.run = { ...this.run!, ...changes };
    this.#replace(this.run);
  }

  #showResult(run: Run, id: number): void {
    const n = (run.showings?.[id] ?? 0) + 1;
    const again = n > 1 ? `#${n}` : "";
    const name = run.profile ? `profile:${run.profile}:${run.n}` : `${run.key}:${id}`;
    this.#put({
      ...run,
      selected: id,
      shownId: run.mode === "manual" ? name : name + again,
      showings: { ...run.showings, [id]: n },
      edit: undefined,
    });
  }

  /** A run on the page as it was left: its result, its name and its edited filters. */
  #put(run: Run): void {
    const result = run.results.find((r) => r.id === run.selected);
    this.run = { ...run, edit: undefined };
    this.#replace(this.run);
    const began = run.edit && run.mode !== "manual" ? { began: whole(result?.filters ?? []) } : {};
    this.eq.showEq({ id: run.shownId ?? run.key, filters: whole(run.edit ?? result?.filters ?? []), ...began });
  }

  // ---------------------------------------------------------------- Close

  /** Close, on an EQ made by hand: back to the run shown when it began, else the last one. Edited, it stays in the
   * list; empty, it goes; as it began, it goes with Undo. */
  close(): void {
    const run = this.run;
    if (run?.mode !== "manual") return;
    const at = this.list.findIndex((r) => r.key === run.key);
    const had = !!this.eq.shown?.filters.length;
    const dropped = !had || !this.edited;
    const others = this.list.filter((r) => r.key !== run.key);
    const back = this.#before?.key === run.key ? others.find((r) => r.key === this.#before?.back) : undefined;
    this.show(back ?? others.at(-1) ?? null);
    if (!dropped) return;
    this.list = this.list.filter((r) => r.key !== run.key);
    if (!had) return;
    this.eq.say(`Closed “#${run.n} · ${MODES.manual}”`, { undo: () => this.putBack(run, at) });
  }

  /** A run taken off the list, back at its place and shown. */
  putBack(run: Run, at: number): void {
    this.list = [...this.list.slice(0, at), run, ...this.list.slice(at)];
    this.show(run);
  }
}

const all = new WeakMap<MakeEq, Runs>();

export function runsOf(eq: MakeEq): Runs {
  let runs = all.get(eq);
  if (!runs) all.set(eq, (runs = new Runs(eq)));
  return runs;
}
