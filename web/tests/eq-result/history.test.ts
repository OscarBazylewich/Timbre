// History on the page (test_history_window.py's checks of Show, names kept): an EQ of History shown again with its
// measurement, target and adjustments, or on yours when they are gone, and every calculation's result kept when History
// keeps them all.

import { beforeEach, expect, test } from "vitest";
import type { Message } from "../../src/lib/api/types/Message.gen";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { whenOf } from "../../src/screens/eq/result/words";
import { savesDone } from "../../src/screens/main/settings/saves";
import { inSight } from "../eq-method/sight";
import { also, cmdError } from "../kit";
import { argsOf, box, count, held, line, louder, openResult, OTHER_RUN, peak, ResultStudio, RUN, settle, type ResultPage } from "./fixture";

beforeEach(() => inSight());

const { filters: FILTERS, ...ABOUT } = RUN.results[2];
const WHEN = new Date(2025, 11, 3, 9, 30).getTime() / 1000;
const entry = (more: Record<string, unknown> = {}) => ({
  key: "s-1-2-abcdef01",
  base: "s-1-2",
  when: WHEN,
  saved: true,
  device: "HD 600",
  target: "Harman 2018",
  target_file: "Harman 2018.txt",
  meas_files: ["HD 600 L.txt", "HD 600 R.txt"],
  adjust: {},
  mode: "best_fit",
  result: ABOUT,
  filters: FILTERS,
  rms: 0.24,
  n_filters: 5,
  band: [20, 10000],
  ...more,
});
async function show(w: ResultPage, e: Record<string, unknown>): Promise<void> {
  w.eq.told({ type: "ShowHistoryEntry", entry: e } as unknown as Message);
  await settle();
  await settle();
}
const studio = (more: Record<string, unknown> = {}) => new ResultStudio().with({ "scoring.band_hz": [20, 10000], ...more });

test("ui: History's Show brings the EQ back as a result of its own (its filters, “History (date)”)", async () => {
  const w = await openResult({ studio: studio() });
  w.eq.pane = "choose";
  await show(w, entry());
  expect([w.runs.list.length, w.eq.pane, w.eq.shown!.filters]).toEqual([2, "result", FILTERS]);
  expect(w.tip("result-title")).toMatch(/^History \(3 December 2025 09:30\) · 5 filters, Q ≤ 5, gain ≤ \+10 dB · HD 600 → Harman 2018$/);
  expect(w.words("made-eqs")).toBe("From History (3 December 2025 09:30)  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  expect(line()).toBe("Loaded from History");
  // (copied again it is the same entry)
  await w.click("copy-filters");
  expect((argsOf("eq_copy")[0].entry as { base: string }).base).toBe("s-1-2");
  await w.click("made-remove");
  expect(line()).toBe("Removed “From History · Best fit” from the list");
});

test("history: an edited EQ shown from History has the error and the count of its own filters in EQs that you made, in Number of filters and in its line, not those from before its edits", async () => {
  const w = await openResult({ studio: studio() });
  await show(w, entry({ label: "5 filters, Q ≤ 5, gain ≤ +10 dB (edited)", filters: (FILTERS as unknown[]).slice(1), rms: 1.37, n_filters: 4 }));
  expect(ABOUT).toMatchObject({ rms: 0.24, n_filters: 5 });
  expect([w.words("made-eqs"), w.words("filter-count"), w.tip("result-title").split(",")[0]]).toEqual([
    "From History (3 December 2025 09:30)  ·  Best fit  ·  1.37 dB  ·  HD 600 → Harman 2018",
    expect.stringMatching(/^4 filters {2}· {2}1\.37 dB/),
    "History (3 December 2025 09:30) · 4 filters",
  ]);
});

test("history: an EQ by hand of History has no error in EQs that you made, which would be of the filters before the next edit", async () => {
  const w = await openResult({ studio: studio() });
  await show(w, entry({ mode: "manual", result: { source: "from scratch" }, rms: 1.37 }));
  expect(w.words("made-eqs")).not.toContain("1.37");
  expect(w.words("made-eqs")).toMatch(/^From History \(3 December 2025 09:30\) {2}· {2}Manual/);
});

test("review: History's Show loads the measurement as a choice does (Listen's EQs to compare, Error without EQ)", async () => {
  const w = await openResult({ studio: studio({ "target_adjust.tilt": 1 }) });
  const adjust = { tilt: -0.5, bass_gain: 4 };
  const e = entry({ device: "IE 900", target: "Flat", target_file: "Flat.txt", meas_files: ["IE 900.txt"], adjust, rig_convert: false });
  await show(w, e);
  expect([w.eq.curves!.name, w.eq.curves!.target_name, w.eq.inputs.device]).toEqual(["IE 900", "Flat", "IE 900"]);
  expect(w.eq.inputs.measurements.filter((m) => m.included).map((m) => m.name)).toEqual(["IE 900.txt"]);
  expect([w.eq.setting("target_adjust.tilt"), w.eq.setting("target_adjust.bass_gain")]).toEqual([-0.5, 4]);
  expect(w.eq.setting("rig_convert.enabled")).toBe(false);
  // (the EQ of the measurement before isn't said to be hidden: the EQ shown is the one asked for)
  expect([w.eq.shown!.filters, line()]).toEqual([FILTERS, "Loaded from History"]);
  expect(w.guide("result-line")).toBeNull();
  expect(argsOf("eq_save_settings").length).toBeGreaterThan(0);
});

test("a quit just after a calculation waits for its entry in History", async () => {
  const w = await openResult({ studio: studio({ "history.keep": "all" }), runs: [] });
  const wait = held<null>();
  const now = w.studio.handlersNow().eq_numbers as (a: unknown) => unknown;
  also({ eq_numbers: (a) => wait.answer.then(() => now(a)) as never });
  w.runs.finished(OTHER_RUN, false);
  await settle();
  const all = savesDone().then(() => count("hist_add"));
  wait.give(null);
  expect(await all).toBe(1);
});

test("an EQ of History has a number of its own, which no later calculation gets", async () => {
  const w = await openResult({ studio: studio() });
  await show(w, entry());
  w.runs.finished(OTHER_RUN, false);
  await show(w, entry());
  expect(w.runs.list.map((r) => [r.n, r.history !== undefined])).toEqual([[1, false], [2, true], [3, false], [4, true]]);
});

test("Show with its files gone says which, and shows the filters on your own measurement and target", async () => {
  const w = await openResult({ studio: studio() });
  const from = "Loaded from History.";
  const end = "not found. Showing EQ filters on your current measurement and target.";
  await show(w, entry({ target_file: "Gone.txt" }));
  expect(line()).toBe(`${from} Original target ${end}`);
  expect(w.words("result-line")).toMatch(/^History \(/);
  await show(w, entry({ meas_files: ["Gone.txt"] }));
  expect(line()).toBe(`${from} Original measurement files ${end}`);
  await show(w, entry({ meas_files: [], target_file: "" }));
  expect(line()).toBe(`${from} Original measurement files and target ${end}`);
  expect(w.eq.curves!.name).toBe("HD 600");
});

test("Show with its files gone and no curves of yours says in a box what to do, and shows nothing", async () => {
  const mine = studio();
  mine.files.measurements = [];
  const w = await openResult({ studio: mine, runs: [] });
  await show(w, entry());
  expect(box("Show")!.textContent).toContain(
    "Original measurement files not found. Select a measurement and target, then try Show again.",
  );
  expect(w.eq.shown).toBeNull();
});

test("history: Show says a changed frequency range with no decimals (“20–19000 Hz”)", async () => {
  const w = await openResult({ studio: studio() });
  await show(w, entry({ band: [20.0, 19000.0] }));
  expect(line()).toBe(
    "Loaded from History. Fit range changed from 20–19000 Hz to 20–10000 Hz, so the displayed error differs from History",
  );
});

test("history: Show with the EQ's files in the app but no curves says why the curves failed, not “not found”", async () => {
  const w = await openResult({ studio: studio(), runs: [] });
  also({ eq_curves: () => Promise.reject(cmdError("words", "Stand-in: no curves")) });
  await show(w, entry({ target_file: "Flat.txt" }));
  const words = box("Show")!.textContent!;
  expect(words).toContain("Stand-in: no curves");
  expect(words).not.toContain("not found");
});

test("the newest of two Shows wins", async () => {
  const w = await openResult({ studio: studio(), runs: [] });
  w.eq.told({ type: "ShowHistoryEntry", entry: entry({ meas_files: ["IE 900.txt"], filters: [peak(1, 1)] }) } as unknown as Message);
  await show(w, entry());
  expect([w.runs.list.length, w.eq.shown!.filters, w.eq.curves!.name]).toEqual([1, FILTERS, "HD 600"]);
});

test("an EQ by hand of History, and one of 1.6's website ways, come back as they were", async () => {
  const w = await openResult({ studio: studio(), runs: [] });
  await show(w, entry({ mode: "manual", result: { n_filters: 5, source: "from scratch" } }));
  expect([w.words("result-title"), w.runs.edited]).toEqual(["Manual", false]);
  await w.edit(louder);
  expect(w.words("result-title")).toBe("Manual  ·  edited");
  await show(w, entry({ mode: "site_sweep", result: { rows: 2, freq_low: 20, freq_high: 10000, gain_min: -12, gain_max: 6, q_min: 0.2, q_max: 6 } }));
  expect(w.words("result-title")).toMatch(/^Website best settings/);
  expect(w.words("made-eqs")).toMatch(/^From History \(.*\) {2}· {2}Website best settings/);
});

test("History keeps each calculation's result as it is first shown when it is set to, not a second time, and only what you save otherwise", async () => {
  const all = await openResult({ studio: studio({ "history.keep": "all" }) });
  expect(argsOf("hist_add")).toMatchObject([{ entry: { saved: false, mode: "best_fit", filters: FILTERS } }]);
  await all.choose("filter-count", "6 filters  ·  0.11 dB");
  all.runs.finished(OTHER_RUN, false);
  await settle();
  all.runs.show(all.runs.list[0]);
  await settle();
  expect(count("hist_add")).toBe(2);
  also({ hist_add: () => Promise.reject(cmdError("words", "the disk is full")) });
  all.runs.finished(RUN, false);
  await settle();
  expect(line()).toBe("Couldn't add EQ to History: the disk is full");
});

test("with History keeping what you save, a calculation adds nothing", async () => {
  await openResult({ studio: studio({ "history.keep": "saved" }) });
  expect(count("hist_add")).toBe(0);
});

test("a time of History: its weekday within a week, else its day and month, with the year when it is not this one", () => {
  const now = new Date(2026, 11, 21, 12);
  const at = (...d: [number, number, number, number, number]) => whenOf(new Date(...d).getTime() / 1000, now);
  expect(at(2026, 11, 18, 14, 5)).toBe("Friday 14:05");
  expect(at(2026, 10, 3, 9, 30)).toBe("3 November 09:30");
  expect(at(2025, 11, 3, 9, 30)).toBe("3 December 2025 09:30");
});

// ---------------------------------------------------------------- History's Keep to compare (its window: tests\history)

const compare = { compare: () => import("../../src/screens/eq/listen/Compare.svelte") };
/** What History's window sends for an EQ of one filter at `freq`. */
const keep = (freq: number, more: Record<string, unknown> = {}) =>
  ({ type: "KeepToCompare", device: "HD 600", name: `From History ${freq}`, note: "from History", filters: [peak(freq, 2)], engine: null, ...more }) as unknown as Message;
const names = (w: ResultPage, device = "HD 600") => (w.studio.lists[device] ?? []).map((e) => e.name);
const kept = (freq: number, more: Record<string, unknown> = {}) =>
  ({ key: `k${freq}`, name: `Kept ${freq}`, filters: [peak(freq, 1)], shown: true, color: 0, note: "", ...more });

test("an EQ that History's window keeps to compare comes into the list in sight and is saved, with its note and engine; this window says nothing, History's did", async () => {
  const w = await openResult({ parts: compare });
  w.eq.told(keep(500, { engine: "graphic" }));
  await settle();
  expect(w.studio.lists["HD 600"]).toMatchObject([{ name: "From History 500", note: "from History", engine: "graphic", shown: true }]);
  expect([w.guide<HTMLInputElement>("compare-name:1")!.value, line()]).toEqual(["From History 500", ""]);
});

test("an EQ kept from History while the page reads its list again, or saves a change of it, isn't written over by the page's own save, and the change stays too", async () => {
  const studio = new ResultStudio();
  studio.lists["HD 600"] = [kept(100), kept(200, { color: 1 })];
  const w = await openResult({ studio, parts: compare });
  const { compared } = listenOf(w.eq);
  const now = studio.handlersNow();
  // (the list is on its way from Rust: a change of it, History's EQ, another change)
  const read = held<void>();
  also({ listen_list: ((a: unknown) => read.answer.then(() => (now.listen_list as (a: unknown) => unknown)(a))) as never });
  compared.changed("HD 600");
  await settle();
  compared.show("k100", false);
  w.eq.told(keep(500));
  compared.rename("k200", "Mine");
  read.give();
  await compared.idle();
  await settle();
  const list = () => studio.lists["HD 600"].map((e) => [e.name, e.shown]);
  expect(list()).toEqual([["Kept 100", false], ["Mine", true], ["From History 500", true]]);
  // (a save on its way: two from History, one removed in between)
  const save = held<void>();
  also({ listen_save: ((a: unknown) => save.answer.then(() => (now.listen_save as (a: unknown) => unknown)(a))) as never });
  compared.show("k100", true);
  w.eq.told(keep(600));
  const gone = compared.remove("k200");
  w.eq.told(keep(700));
  save.give();
  await gone;
  await compared.idle();
  await settle();
  expect(list()).toEqual([["Kept 100", true], ["From History 500", true], ["From History 600", true], ["From History 700", true]]);
  expect(compared.list.map((e) => e.name)).toEqual(names(w));
});

test("an EQ kept from History goes to the list of the measurement that its window named, also when another one is chosen meanwhile; one there already isn't added twice", async () => {
  const w = await openResult({ parts: compare });
  await w.measure("IE 900.txt");
  w.eq.told(keep(500));
  w.eq.told(keep(500));
  await settle();
  await listenOf(w.eq).compared.idle();
  expect([names(w), names(w, "IE 900")]).toEqual([["From History 500"], []]);
});
