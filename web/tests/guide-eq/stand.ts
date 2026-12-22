// Rust stood in for behind the whole of Make an EQ's page, for its Guide's tests: EQ method, Your result, Listen, the
// filters and History, with the lists of the databases and rigs that Rust gives. It counts what is asked of it.

import recordedText from "../../../rust/studio/tests/fixtures/service.json?raw";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { CurvesAnswer } from "../../src/lib/api/types/CurvesAnswer.gen";
import type { EqState } from "../../src/lib/api/types/EqState.gen";
import type { InputsRigs } from "../../src/lib/api/types/InputsRigs.gen";
import { called, type Handlers } from "../../src/lib/api/mock";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import Floating from "../../src/screens/eq/filters/Floating.svelte";
import Handles from "../../src/screens/eq/filters/Handles.svelte";
import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import Bar from "../../src/screens/eq/listen/Bar.svelte";
import Compare from "../../src/screens/eq/listen/Compare.svelte";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import Method from "../../src/screens/eq/method/Method.svelte";
import { runsOf } from "../../src/screens/eq/method/runs.svelte";
import Result from "../../src/screens/eq/result/Result.svelte";
import { FEATURES, FILES, FILTERS, NOTHING_YET, RIG } from "../eq/fixture";
import { giveParts } from "../eq/parts";
import { ResultStudio, RUN } from "../eq-result/studio";
import { Player, pins } from "../eq-listen/fixture";
import { entry } from "../history/stand";

const { state } = JSON.parse(recordedText) as { state: EqState };

/** The page's states: nothing selected; curves and no result; a target changed for the measurement's rig; an EQ
 * calculated, with others to compare; one made by hand. */
export const KINDS = ["nothing", "curves", "changed", "result", "manual"] as const;
export type Kind = (typeof KINDS)[number];

export class GuideStudio extends ResultStudio {
  readonly player: Player;
  /** The curves that the EQ's numbers are worked out on, as Rust keeps them (ShownNow in rust\studio\src\eq.rs): the
   * last asked for, but an older request's than the one kept. */
  #kept: { rig: unknown; seq: number | null } | null = null;

  constructor(readonly kind: Kind) {
    super(kind === "nothing" ? (structuredClone(NOTHING_YET) as InputsRigs) : FILES);
    this.player = new Player(kind === "result" ? pins(3) : []);
    this.with({ "auto.enabled": true });
    if (kind === "changed") {
      this.rig = { ...RIG, names: state.rigs, state: "converted" as never, applied: true, meas_rig: "5128", target_rig: "711" };
    } else this.rig = { ...RIG, names: state.rigs };
    if (kind === "result") {
      this.history = [0, 1, 2].map((n) => entry(n, { device: "HD 600", target: "Harman 2018" }));
    }
  }

  override state(): EqState {
    const { rigs, rig_notes, unit_convs, database_sites, database_groups } = state;
    return { ...super.state(), rigs, rig_notes, unit_convs, database_sites, database_groups };
  }

  /** (changed: without Rig change the target is the one for its own rig) */
  override curves(settings: Record<string, unknown>, seq: number | null): CurvesAnswer {
    const curves = super.curves(settings, seq);
    const on = (settings.rig_convert as { enabled?: boolean } | undefined)?.enabled;
    if (this.kind !== "changed" || on) return curves;
    return { ...curves, target: curves.target.map((v, i) => v - 0.8 * Math.log2(curves.f[i] / 1000)) };
  }

  #keeps(settings: Record<string, unknown>, seq: number | null): CurvesAnswer {
    if (seq === null || !this.#kept?.seq || seq >= this.#kept.seq) this.#kept = { rig: settings.rig_convert, seq: seq ?? this.#kept?.seq ?? null };
    return this.curves(settings, seq);
  }

  override handlersNow(app: Partial<AppState> = {}): Handlers {
    const own = super.handlersNow(app);
    return {
      ...own,
      ...this.player.handlers(),
      form_typed: own.form_typed,
      form_left: own.form_left,
      eq_curves: (a) => this.#keeps(a.settings ?? this.settings, a.seq ?? null),
      eq_numbers: (a) => this.numbers((a.filters ?? []).map((f) => ({ enabled: true, ...f })), { ...(a.settings ?? this.settings), rig_convert: this.#kept?.rig }),
      eq_example_filters: () => EXAMPLE,
      eq_preview: (a) => ({ name: a.name ?? "", kind: a.kind as never, vals: this.curves(this.settings, null)[a.kind === "target" ? "target" : "meas"].map((v) => v + 1) }),
      help_open: () => undefined as never,
    };
  }
}

/** The filters that Rust gives for the example. */
export const EXAMPLE = [
  { type: "LSQ", freq: 105, gain: -3.4, q: 0.7 },
  { type: "PK", freq: 240, gain: 1.2, q: 1 },
  { type: "PK", freq: 1200, gain: -2.1, q: 1.4 },
  { type: "PK", freq: 3100, gain: 4.2, q: 2 },
  { type: "PK", freq: 6000, gain: -0.6, q: 3 },
  { type: "HSQ", freq: 9000, gain: 2.5, q: 0.7 },
];

export function allParts(): void {
  giveParts({
    method: async () => ({ default: Method as never }),
    result: async () => ({ default: Result as never }),
    listen: async () => ({ default: Bar }),
    compare: async () => ({ default: Compare }),
    filters: async () => ({ default: Filters }),
    handles: async () => ({ default: Handles }),
    floating: async () => ({ default: Floating }),
  });
}

export const features = (shown: readonly string[] = FEATURES): Pick<AppState, "features"> => ({
  features: { mode: shown.length ? "advanced" : "simple", on: [...shown], defaults: true, shown: [...shown] },
});

/** The page brought to its state, once it is whole. */
export function bring(eq: MakeEq, kind: Kind): void {
  if (kind === "result") runsOf(eq).finished(RUN, false);
  if (kind === "manual") {
    editingOf(eq).beginManual!("from scratch");
    eq.edit([FILTERS[1], FILTERS[2]]);
  }
}
export const compared = (eq: MakeEq) => listenOf(eq).compared;

/** What a Guide may ask of Rust: answers worked out from the files, nothing kept (of eq_curves: when its number is older
 * than the page's own, which a test in eq-demos.test.ts looks at). (The main window asks for the app's
 * state itself as it shows again, and keeps its own as it hides.) */
const READS = ["eq_example_filters", "eq_numbers", "eq_curves", "eq_preview", "eq_use_menu", "app_state", "session_save"];
/** The commands asked for that keep, write or play something. */
export const deeds = () => called().map((c) => c.name).filter((name) => !READS.includes(name));
/** What the page kept as its window hid, each once. */
export const keeps = () => [...new Set(called().filter((c) => c.name === "session_save").map((c) => JSON.stringify(c.args)))];
