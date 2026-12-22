// What the steps show on the page in place of yours (eq.guided, screens\eq\layout\guided.ts) and the example EQ of the
// steps about a result, worked out by Rust from your files. Rust is only asked: eq_example_filters, eq_numbers and
// eq_preview keep nothing. eq_curves does: Rust counts every EQ's numbers on the curves last asked for, so a step never
// asks for others as the page does (rigDemo in demos.ts).

import { flushSync } from "svelte";
import type { EqFilter } from "../../../api/types/EqFilter.gen";
import { call } from "../../../api";
import { fault } from "../../../api/faults";
import type { GraphViews } from "../../../api/types/GraphViews.gen";
import type { Values } from "../../../graph/scales";
import type { Guided } from "../../../../screens/eq/layout/guided";
import type { MakeEq } from "../../../../screens/eq/layout/eq.svelte";
import { stem } from "../../../../screens/eq/layout/files";
import type { Result, Run } from "../../../../screens/eq/method/runs.svelte";
import { DATA } from "../../../help";
import { eqGraph, fill, type Demo, type Staging, type Where } from "../../index";

type Example = Required<Pick<Guided, "eq" | "run">>;

const [LINE] = DATA.guide.demo_words.stage_result.lines ?? [];
const db = (v: unknown): number => (typeof v === "number" ? v : 0);

/** The start of the names of what a demo edits. */
const EDITED = "guide#";
let ids = 0;

export class Show {
  readonly eq: MakeEq;
  #example: { of: unknown; made: Promise<Example | null> } | null = null;
  /** The numbers of a demo's filters, asked for one at a time, the newest last. */
  #asking = false;

  constructor(eq: MakeEq) {
    this.eq = eq;
  }

  /** `more` in place of yours, until the step or the demo ends. */
  stage(staging: Staging, more: Guided): void {
    const { eq } = this;
    const was = eq.guided;
    staging.undo(() => {
      eq.guided = was;
    });
    this.now(more);
  }

  /** The same, for one more moment of what stage() began. */
  now(more: Guided): void {
    this.eq.guided = { ...this.eq.guided, ...more };
    flushSync();
  }

  views(staging: Staging, more: Partial<GraphViews>): void {
    const { eq } = this;
    staging.stage(
      () => eq.staged,
      (v) => (eq.staged = v),
      { ...eq.staged, ...more },
    );
    flushSync();
  }

  // ---------------------------------------------------------------- the example

  get isExample(): boolean {
    return this.eq.guided?.run?.line !== undefined;
  }

  /** An EQ from your files for the steps about a result (null: no curves, or Rust found none). */
  example(): Promise<Example | null> {
    const { curves } = this.eq;
    if (this.#example?.of !== curves) {
      const made = this.#make().catch((e: unknown) => {
        fault("The Guide couldn't make its example", e);
        return null;
      });
      this.#example = { of: curves, made };
    }
    return this.#example!.made;
  }

  async #make(): Promise<Example | null> {
    const { curves, settings } = this.eq;
    if (!curves) return null;
    const all = (await call("eq_example_filters", { settings })).map((f) => ({ ...f, enabled: true }));
    if (!all.length) return null;
    // (fewer filters too, for Number of filters: without the smallest ones)
    const least = all.toSorted((a, b) => Math.abs(a.gain) - Math.abs(b.gain));
    const sets = [0, 2, 4].filter((gone) => gone < all.length).map((gone) => all.filter((f) => !least.slice(0, gone).includes(f)));
    const numbers = await Promise.all(sets.map((filters) => call("eq_numbers", { filters, settings })));
    const [n] = numbers;
    const limit = db(this.eq.setting("scoring.ear_db")) || 0.25;
    const results = sets.map(
      (filters, id): Result => ({
        id, filters, n_filters: filters.length, rms: numbers[id].rms, max_boost: numbers[id].max_boost,
        layout: this.eq.setting("best_fit.layout"), q_max: 5, gain_max: 6, ear: numbers[id].ear, ear_at: numbers[id].ear_at,
      }),
    );
    const run: Run = {
      key: "guide", mode: "best_fit", n: 1, results, pick: 0, best: 0, seconds: 0, settings: {},
      device: curves.name, target_name: curves.target_name,
      // (the line under the numbers only when it is true of the example: "Couldn't match" would be about its rough
      // filters, not your IEM)
      pick_case: n.ear !== null && n.ear <= limit ? "target" : null,
      ear_db: limit,
    };
    return { eq: { shown: { id: "guide", filters: all }, numbers: n }, run: { run, result: results[0], line: LINE as string } };
  }

  /** A step about a result: your EQ, or the example while there is none. */
  result(more: Guided = {}) {
    return async (staging: Staging): Promise<void> => {
      this.stage(staging, { pane: "result", ...more });
      if (this.eq.shown) return;
      const example = await this.example();
      if (example && !staging.ended) this.stage(staging, example);
    };
  }

  /** An EQ made by hand with no filters, as Add filter begins it. */
  manual(staging: Staging): void {
    const { curves } = this.eq;
    const result: Result = { id: 0, filters: [], start: [], n_filters: 0, rms: null, max_boost: 0 };
    const run: Run = {
      key: "guide", mode: "manual", n: 1, results: [result], pick: 0, best: 0, seconds: 0, settings: {}, source: "from scratch",
      device: curves?.name, target_name: curves?.target_name,
    };
    this.stage(staging, { pane: "result", filtersOpen: true, eq: { shown: { id: "guide", filters: [] }, numbers: null }, run: { run, result } });
  }

  // ---------------------------------------------------------------- an edit

  /** The filters shown changed as an edit does it, for a demo: call begin() first; each `filters` after it. */
  begin(staging: Staging): (filters: readonly EqFilter[]) => void {
    const { shown, numbers } = this.eq.onPage;
    const id = `${EDITED}${++ids}`;
    this.stage(staging, { eq: { shown: { ...shown, id, filters: shown?.filters ?? [] }, numbers } });
    return (filters) => {
      if (staging.ended) return;
      this.now({ eq: { shown: { ...this.eq.onPage.shown!, id, filters }, numbers: this.eq.onPage.numbers } });
      void this.#count();
    };
  }

  async #count(): Promise<void> {
    if (this.#asking) return;
    this.#asking = true;
    const { eq } = this;
    try {
      let counted: readonly EqFilter[] | null = null;
      // (the page can show something else by the time that Rust answers)
      const now = () => (eq.guided?.eq?.shown.id.startsWith(EDITED) ? eq.guided.eq.shown : null);
      while (now() && now()!.filters !== counted) {
        const shown = now()!;
        counted = shown.filters;
        const numbers = await call("eq_numbers", { filters: [...shown.filters], settings: eq.settings });
        if (now()) this.now({ eq: { shown: now()!, numbers } });
      }
    } catch (e) {
      fault("The Guide couldn't count its filters", e);
    } finally {
      this.#asking = false;
    }
  }

  // ---------------------------------------------------------------- the graph

  /** Your measurement changes to it with the EQ (yours, or the example). */
  async withEq(demo: Demo): Promise<boolean> {
    const { curves } = this.eq;
    if (!curves) return false;
    const eq = this.eq.onPage.numbers?.with_eq ?? (await this.example())?.eq.numbers?.with_eq;
    if (!eq) return false;
    const name = demoCurve("Calculate", "run_demo");
    const curve = demo.curve(eqGraph(this.eq), { vals: curves.meas, name, colour: "var(--g-with)", width: 2.6 });
    await demo.morph(curve, curves.meas, eq, 1500);
    return true;
  }

  /** A curve chosen in a demo on the graph: from yours to it, with `keep` in sight. */
  async curve(demo: Demo, key: "target" | "meas", vals: Values | null, label: string, keep: Where): Promise<void> {
    const { curves } = this.eq;
    if (!curves || !vals || vals.length !== curves.f.length) return demo.wait(500);
    const graph = eqGraph(this.eq);
    await demo.keepGraph(graph, keep);
    const [now, target] = [curves[key], key === "target"];
    const to = target ? vals : levelled(curves.f, vals, now);
    const words = DATA.guide.demo_words.show_on_graph;
    const values = { label, 'key == "target"': target };
    const curve = demo.curve(graph, {
      vals: now,
      name: fill(words.curves![0], values),
      colour: target ? "var(--g-tgt)" : "var(--g-meas)",
      width: 2.6,
      dash: target ? "5 3" : undefined,
    });
    await demo.morph(curve, now, to, 1300);
    await demo.note(fill(words.notes![0], values), graph.el(), { hold: 1500, place: "inside" });
  }

  /** A file of yours as the graph would show it (null: it can't be read). */
  async file(kind: "target" | "measurement", names: string[], name: string): Promise<Values | null> {
    try {
      const answer = await call("eq_preview", { src: "app", kind, names, name, settings: this.eq.settings });
      return "vals" in answer ? answer.vals : null;
    } catch (e) {
      fault(`The Guide couldn't read ${stem(name)}`, e);
      return null;
    }
  }
}

const demoCurve = (title: string, demo: string): string => {
  const [name] = DATA.guide.eq.find((s) => s.title === title)?.demo_words[demo].curves ?? [];
  return fill(name);
};

/** As the graph levels a measurement: the same loudness at 300 Hz to 3 kHz. */
function levelled(f: readonly number[], vals: Values, as: readonly number[]): Values {
  const apart = f.flatMap((hz, i) => (hz >= 300 && hz <= 3000 && vals[i] !== null ? [vals[i]! - as[i]] : []));
  const by = apart.length ? apart.reduce((a, b) => a + b, 0) / apart.length : 0;
  return vals.map((v) => (v === null ? null : v - by));
}

