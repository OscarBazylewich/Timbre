// Your result in Make an EQ, over the stand-in for Rust in studio.ts, with a calculated EQ shown (or one made by hand,
// or none).

import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { RunPayload } from "../../src/lib/api/types/RunPayload.gen";
import { runsOf, type Begun } from "../../src/screens/eq/method/runs.svelte";
import Result from "../../src/screens/eq/result/Result.svelte";
import { openMethod, settle, type Opened } from "../eq-method/fixture";
import { ResultStudio, RUN } from "./studio";

export * from "../eq/fixture";
export { line, noWait, peak, settle, told, undo } from "../eq-method/fixture";
export * from "./studio";

export interface With extends Omit<Opened, "studio"> {
  studio?: ResultStudio;
  /** the calculations done before the test, the last one shown */
  runs?: RunPayload[];
  /** an EQ made by hand, shown after them */
  hand?: Partial<Begun>;
}

export async function openResult({ studio = new ResultStudio(), runs = [RUN], hand, parts, ...more }: With = {}) {
  studio.with({ "auto.enabled": false });
  const load = async () => ({ default: Result as never });
  const w = await openMethod({ studio, parts: { result: load, ...parts }, ...more });
  const list = runsOf(w.eq);
  for (const run of runs) list.finished(run, false);
  if (hand) list.begin({ filters: [], source: "from scratch", ...hand });
  w.eq.pane = "result";
  await settle();
  const row = (words: string) =>
    [...document.querySelectorAll<HTMLElement>("[role='menuitem']")].find((r) => (r.textContent ?? "").includes(words));
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    studio,
    runs: list,
    card: () => w.c.querySelector<HTMLElement>("section.result"),
    /** Its words: a list's are the ones it shows. */
    words: (guide: string) => {
      const el = w.guide(guide);
      return (el?.querySelector(".shown") ?? el)?.textContent?.trim().replaceAll("\u00a0", " ") ?? null;
    },
    /** A control's tooltip, as a screen reader reads it after its name ("": none, or only its name). */
    tip: (guide: string) => w.guide(guide)!.getAttribute("aria-description") ?? "",
    /** What the measurement in use is changed to, as Choose does. */
    measure: async (...files: string[]) => {
      const { settings } = w.eq;
      const names = w.eq.inputs.measurements.map((m) => m.name);
      const excluded = names.filter((n) => !files.includes(n));
      const now = { ...settings, files: { ...(settings.files as object), excluded } };
      w.eq.replace(now, false);
      await w.eq.take({ settings: now, inputs: studio.inputs(now) });
      await settle();
    },
    edit: async (change: (filters: readonly EqFilter[]) => EqFilter[]) => {
      w.eq.edit(change(w.eq.shown!.filters));
      await settle();
    },
    /** A row of Use on device's menu, which opens first. */
    pick: async (...path: string[]) => {
      w.guide("use-on-device")!.click();
      await settle();
      for (const words of path) {
        if (!row(words)) throw new Error(`the menu has no “${words}”`);
        row(words)!.click();
        await settle();
      }
    },
    menuRow: row,
  };
}
export type ResultPage = Awaited<ReturnType<typeof openResult>>;

/** Louder by 3 dB in its first filter: an edit. */
export const louder = (filters: readonly EqFilter[]): EqFilter[] =>
  filters.map((f, i) => (i ? f : { ...f, gain: f.gain - 3 }));
export type App = Partial<AppState>;
