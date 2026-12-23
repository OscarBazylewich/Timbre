// Your result's title, numbers and lists (test_run_and_result.py, test_band_counts.py, test_page_rules.py,
// test_result_follows_measurement.py, test_by_hand.py, test_filter_editor.py, names kept): the EQ shown, its edits,
// Number of filters, the EQs that you made, Remove, and another measurement selected. What only shows on the screen is
// in tests\layout\eq\result.test.ts.

import { beforeEach, expect, test } from "vitest";
import type { RunPayload } from "../../src/lib/api/types/RunPayload.gen";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import { inSight } from "../eq-method/sight";
import { fromRust } from "../main/fixture";
import { argsOf, FEATURES, line, louder, openResult, OTHER_RUN, peak, ResultStudio, RUN, settle, told, undo, type ResultPage } from "./fixture";

beforeEach(() => inSight());

const IE900 = ["IE 900.txt"];
const HD600 = ["HD 600 L.txt", "HD 600 R.txt"];
/** A run of a graphic EQ with a result for each of five band counts. */
const GRAPHIC: RunPayload = {
  ...RUN,
  results: [5, 10, 15, 20, 31].map((n, id) => ({
    ...RUN.results[0],
    id,
    filters: Array.from({ length: n }, (_, i) => peak(50 * (i + 1), 1)),
    engine: "graphic",
    layout: "app:fxsound",
    n_filters: n,
    gain_min: -12,
    gain_max: 12,
    step: 1,
    rms: 0.5 - id / 10,
  })),
  pick: 1,
  best: 4,
};
const shownNow = (w: ResultPage) => ({ title: w.words("result-title"), filters: w.eq.shown?.filters, curve: w.curves().includes("with") });

test("the EQ shown: its title, the error with its filters now and without them, its pre-amp, gain and Q; how it was made is in the title's tooltip, and a line only when it was made for something else", async () => {
  const w = await openResult();
  const { rms } = w.eq.numbers!;
  expect(w.words("result-title")).toBe("Best fit");
  expect(w.words("result-error")).toBe(`Error  ${rms!.toFixed(2)} dB`);
  expect(w.words("result-without")).toBe("Without EQ: 2.23 dB");
  expect(w.words("result-gain")).toBe("Maximum gain  +6.0 dB");
  expect(w.words("result-q")).toBe("Maximum Q  2.5");
  expect(w.words("result-preamp")).toMatch(/^Pre-amp {2}-\d+\.\d dB$/);
  expect(w.tip("result-title").split("\n")).toEqual([
    "#1 · 5 filters, Q ≤ 5, gain ≤ +10 dB · HD 600 → Harman 2018",
    "Audibly matches target: within 0.18 dB (limit: 0.25 dB), using the fewest filters needed",
  ]);
  expect([w.guide("result-line"), w.guide("result-note")]).toEqual([null, null]);
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  expect(w.words("result-line")).toBe("#1 · 5 filters, Q ≤ 5, gain ≤ +10 dB · HD 600 → Harman 2018");
});

test("an EQ made for another target isn't called recommended: its title says what to do, and Number of filters and All results… have no pick and no old error", async () => {
  const w = await openResult();
  const target = w.eq.inputs.active_target;
  await w.edit((all) => [...all]);
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  expect([w.words("result-title"), w.words("filter-count"), w.guide("result-note")]).toEqual([
    "Made for another target. Click Calculate.",
    "5 filters",
    null,
  ]);
  expect(await w.rows("filter-count")).toEqual(["3 filters", "4 filters", "5 filters", "6 filters"]);
  expect(w.words("result-line")).toBe("#1 · 5 filters, Q ≤ 5, gain ≤ +10 dB · HD 600 → Harman 2018");
  await w.click("all-results");
  expect(argsOf("win_open").at(-1)).toMatchObject({ label: "results", args: { pick: -1 } });
  w.eq.inputs = { ...w.eq.inputs, active_target: target };
  await settle();
  expect([w.words("result-title"), w.words("filter-count")]).toEqual(["Best fit", "5 filters  ·  0.24 dB  ✓ recommended"]);
});

test("with nothing in use (the measurement removed, its curves gone) the EQ shown keeps its title", async () => {
  const w = await openResult();
  w.eq.curves = null;
  await settle();
  expect(w.words("result-title")).toBe("Best fit");
});

test("an EQ with edits that was made for another target says “edited” in its row of “EQs that you made”: its title has no room for it", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  await w.edit(louder);
  const row = async () => (await w.rows("made-eqs"))[0].includes("edited");
  expect([w.words("result-title"), await row()]).toEqual(["Best fit  ·  edited", false]);
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  expect([w.words("result-title"), await row()]).toEqual(["Made for another target. Click Calculate.", true]);
});

test("an EQ made by hand keeps its title when the target changes", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(100, 3)], name: "Mine" } });
  const title = w.words("result-title");
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  expect([title!.startsWith("Manual"), w.words("result-title")]).toEqual([true, title]);
});

test("while Manual is hidden, the line with no EQ doesn't name it", async () => {
  const w = await openResult({ runs: [], shown: FEATURES.filter((f) => f !== "manual") });
  expect(w.words("no-result")).toBe("Calculate an EQ first");
});

test("while a calculation goes on, Your result says so in place of how to get an EQ, and over an EQ from before; canceled, the line is as it was", async () => {
  const w = await openResult({ runs: [] });
  const lines = () => [w.words("no-result"), w.words("result-running")];
  const calculate = async () => {
    w.eq.pane = "choose";
    await w.click("calculate");
    w.eq.pane = "result";
    await settle();
  };
  await calculate();
  expect(lines()).toEqual(["Calculating…", null]);
  await w.studio.ends("cancelled");
  expect(lines()).toEqual(["Calculate an EQ or create a manual EQ first", null]);
  await calculate();
  await w.studio.ends();
  expect([lines(), w.words("result-title")]).toEqual([[null, null], "Best fit"]);
  await calculate();
  expect([lines(), w.words("result-title")]).toEqual([[null, "Calculating a new EQ…"], "Best fit"]);
  await w.studio.ends();
  expect(lines()).toEqual([null, null]);
});

test("with no EQ the card is not there, and a line says how to get one; with no measurement an EQ by hand has no error, and no line without EQ", async () => {
  const w = await openResult({ runs: [] });
  expect([w.card(), w.words("no-result")]).toEqual([null, "Calculate an EQ or create a manual EQ first"]);
  w.unmount();
  const studio = new ResultStudio();
  studio.files.measurements = [];
  const none = await openResult({ studio, runs: [], hand: { filters: [peak(100, 3)] } });
  expect([none.words("result-error"), none.guide("result-without"), none.guide("result-note")]).toEqual(["Error  –", null, null]);
  expect(none.words("result-gain")).toBe("Maximum gain  +3.0 dB");
});

test("ui: editing a filter: the error, the title (edited), the file name (…, edited) and the line on how it sounds follow at once", async () => {
  const w = await openResult();
  const before = w.words("result-error");
  await w.edit(louder);
  expect(w.words("result-error")).not.toBe(before);
  expect(w.words("result-title")).toBe("Best fit  ·  edited");
  expect(w.guide<HTMLInputElement>("file-name")!.value).toBe("HD 600 to Harman 2018 - 5 filters, edited");
  expect(w.words("result-note")).toBe(`Edited: within ${w.eq.numbers!.ear!.toFixed(2)} dB of target (limit: 0.25 dB)`);
});

test("review: the result shows Max Q; the Sliders view edits each filter's frequency and Q", async () => {
  const w = await openResult({ parts: { filters: async () => ({ default: Filters as never }) } });
  expect(w.words("result-q")).toMatch(/^Maximum Q/);
  for (const [i, f] of w.eq.shown!.filters.entries()) {
    expect(w.guide<HTMLInputElement>(`filter-freq:${i + 1}`)!.value).toBe(String(f.freq));
    expect(Number(w.guide<HTMLInputElement>(`filter-q:${i + 1}`)!.value)).toBe(f.q);
  }
});

test("result: the app's pick has one word, “recommended”, in Number of filters and All results…; the title doesn't repeat it", async () => {
  const w = await openResult();
  expect(w.words("result-title")).toBe("Best fit");
  expect(w.words("filter-count")).toBe("5 filters  ·  0.24 dB  ✓ recommended");
  await w.click("all-results");
  // (its window marks the result that it is given as the pick)
  expect(argsOf("win_open").at(-1)).toMatchObject({ label: "results", args: { count: 5, run: 1, pick: 2, best: 4, shown: 2, ear_db: 0.25 } });
  expect((argsOf("win_open").at(-1)!.args as { results: object[] }).results.map((r) => "filters" in r)).toEqual(Array(5).fill(false));
});

test("Number of filters has each count's lowest error, the app's pick for its own count; one chosen shows without your edits, and so does one from All results, which takes its count's place", async () => {
  const w = await openResult();
  expect(w.words("all-results")).toBe("All 5 results");
  expect(await w.rows("filter-count")).toEqual([
    "3 filters  ·  0.42 dB",
    "4 filters  ·  0.31 dB",
    "5 filters  ·  0.24 dB  ✓ recommended",
    "6 filters  ·  0.11 dB",
  ]);
  await w.edit(louder);
  await w.choose("filter-count", "6 filters  ·  0.11 dB");
  expect([w.words("result-title"), w.eq.shown!.filters]).toEqual(["Best fit  ·  lowest error", RUN.results[4].filters]);
  w.eq.told({ type: "ShowResult", run: 1, id: 3 });
  await settle();
  expect([w.words("result-title"), w.words("filter-count")]).toEqual(["Best fit", "5 filters  ·  0.22 dB"]);
  expect(w.words("result-note")).toBe("Within 0.20 dB of target");
});

test("a click in All results shows the result of the run it was opened for, also when another run has ended since; a run that is gone shows nothing", async () => {
  const w = await openResult();
  const { n } = w.runs.run!;
  w.runs.finished(OTHER_RUN, false);
  await settle();
  expect(w.runs.run!.n).not.toBe(n);
  w.eq.told({ type: "ShowResult", run: n, id: 3 });
  await settle();
  expect([w.runs.run!.n, w.runs.result!.id, w.eq.shown!.filters]).toEqual([n, 3, RUN.results.find((r) => r.id === 3)!.filters]);
  w.eq.told({ type: "ShowResult", run: 99, id: RUN.results[0].id as number });
  await settle();
  expect([w.runs.run!.n, w.runs.result!.id]).toEqual([n, 3]);
});

test("band counts: a run of FxSound's five band counts gives one result for each, and Number of filters lists each as “N bands · error”, the app's pick marked", async () => {
  const w = await openResult({ runs: [GRAPHIC] });
  expect(await w.rows("filter-count")).toEqual([
    "5 bands  ·  0.50 dB",
    "10 bands  ·  0.40 dB  ✓ recommended",
    "15 bands  ·  0.30 dB",
    "20 bands  ·  0.20 dB",
    "31 bands  ·  0.10 dB",
  ]);
  expect([w.guide("filter-count")!.ariaLabel, w.words("all-results")]).toEqual(["Number of filters", "All 5 results"]);
  expect(w.tip("result-title")).toMatch(/^#1 · FxSound: 10 bands, -12 to 12 dB \(1 dB steps\) · /);
});

test("review: EQs that you made lists the runs newest first, as made (never A to Z: an EQ from History opened last is on top)", async () => {
  const w = await openResult();
  expect(w.guide("made-eqs")).toBeNull();
  w.runs.finished(OTHER_RUN, false);
  w.runs.begin({ filters: [peak(1000, 3)], source: "from scratch" });
  w.runs.list = [...w.runs.list, { ...w.runs.list[0], key: "h", history: "x", when: "Monday 14:05" } as never];
  await settle();
  expect(await w.rows("made-eqs")).toEqual([
    "From History (Monday 14:05)  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018",
    "#3  ·  Manual  ·  HD 600 → Harman 2018",
    "#2  ·  Best fit  ·  0.50 dB  ·  IE 900 → Harman 2018",
    "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018",
  ]);
  expect(w.tip("made-eqs")).toBe("EQs from this session and History");
});

test("EQs that you made and Number of filters give the EQ shown the same error, also after another number of filters; a row has no error when it isn't the EQ's any more: with edits, or for another target", async () => {
  const w = await openResult({ runs: [RUN, OTHER_RUN, RUN] });
  const error = (words: string | null) => /\d\.\d\d dB/.exec(words ?? "")?.[0];
  const both = () => [error(w.words("made-eqs")), error(w.words("filter-count"))];
  expect(both()).toEqual(["0.24 dB", "0.24 dB"]);
  await w.choose("filter-count", "4 filters  ·  0.31 dB");
  expect(both()).toEqual(["0.31 dB", "0.31 dB"]);
  await w.edit(louder);
  expect(w.words("made-eqs")).toBe("#3  ·  Best fit  ·  HD 600 → Harman 2018");
  w.runs.select(3);
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  expect(w.words("made-eqs")).toBe("#3  ·  Best fit  ·  HD 600 → Harman 2018");
});

test("an EQ chosen in EQs that you made shows as you left it: its number of filters and its edits", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  await w.choose("filter-count", "4 filters  ·  0.31 dB");
  await w.edit(louder);
  const mine = w.eq.shown!.filters;
  await w.choose("made-eqs", "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  expect(shownNow(w)).toMatchObject({ title: "Best fit", filters: RUN.results[2].filters });
  await w.choose("made-eqs", "#2  ·  Best fit  ·  edited  ·  HD 600 → Harman 2018");
  expect(shownNow(w)).toMatchObject({ title: "Best fit  ·  edited", filters: mine });
});

test("Undo all shows the calculated filters again also for an EQ that came back with your edits", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: { filters: async () => ({ default: Filters as never }) } });
  const calculated = w.eq.shown!.filters;
  const undoAll = () => w.guide<HTMLButtonElement>("filter-undo-all")!;
  await w.edit(louder);
  w.runs.show(w.runs.list[0]);
  await settle();
  expect(undoAll().disabled).toBe(true);
  w.runs.show(w.runs.list[1]);
  await settle();
  expect([w.words("result-title"), undoAll().disabled]).toEqual(["Best fit  ·  edited", false]);
  await w.click("filter-undo-all");
  expect([w.words("result-title"), w.eq.shown!.filters]).toEqual(["Best fit", calculated]);
});

test("eq page: Remove takes the run shown off this session's runs with Undo in the window's line, which puts it back and shows it again", async () => {
  const w = await openResult({ runs: [RUN, RUN, RUN] });
  await w.choose("made-eqs", "#2  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  await w.edit(louder);
  const mine = w.eq.shown!.filters;
  await w.click("made-remove");
  expect([w.runs.list.map((r) => r.n), w.runs.run!.n]).toEqual([[1, 3], 3]);
  expect(line()).toBe("Removed “#2 · Best fit” from the list");
  expect(document.activeElement).toBe(w.guide("made-remove"));
  await undo();
  expect([w.runs.list.map((r) => r.n), w.runs.run!.n, w.eq.shown!.filters]).toEqual([[1, 2, 3], 2, mine]);
  // (Remove goes with the list that it is in: the focus to the next control)
  await w.choose("made-eqs", "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  await w.click("made-remove");
  await w.click("made-remove");
  expect([w.guide("made-remove"), document.activeElement]).toEqual([null, w.guide("filter-count")]);
});

test("by hand: Remove on this session's last run takes its EQ off the graph (its curve and handles) and out of Listen too, not only the card", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(1000, 3)], name: "Last" } });
  expect(w.curves()).toContain("with");
  // (the list, and Remove in it, show with more than one EQ: the last one leaves with Close)
  expect(w.guide("made-remove")).toBeNull();
  await w.click("hand-close");
  expect([w.card(), w.eq.shown, w.curves().includes("with")]).toEqual([null, null, false]);
  expect(document.activeElement).toBe(document.querySelector("[data-guide='pane'] [aria-selected='true']"));
});

test("by hand: the gray line under a manual EQ's title follows its number of filters as they are added (it kept “0 filters”)", async () => {
  const w = await openResult({ runs: [], hand: {} });
  expect([w.words("result-title"), w.guide("filter-count")]).toEqual(["Manual", null]);
  expect(w.tip("result-title")).toBe("from scratch · 0 filters · HD 600 → Harman 2018");
  expect(w.words("result-note")).toMatch(/^No filters yet\. Double-click the EQ graph or click Add filter\. Within \d\.\d\d dB of target$/);
  await w.edit(() => [peak(100, 3)]);
  expect(w.tip("result-title")).toBe("from scratch · 1 filter · HD 600 → Harman 2018");
  await w.edit((f) => [...f, peak(200, 1), peak(300, 1, 1, false)]);
  expect(w.tip("result-title")).toBe("from scratch · 2 filters · HD 600 → Harman 2018");
  expect(w.words("result-note")).toMatch(/^Within \d\.\d\d dB of target$/);
  expect(w.guide<HTMLInputElement>("file-name")!.value).toBe("HD 600 to Harman 2018 - manual, 2 filters");
});

test("result: with another measurement selected, the calculated EQ is off the card and off the graph (no “With the EQ”), stays in the session's EQs, and the window's line says so; with its measurement selected again it is back, with the changed filter", async () => {
  const w = await openResult();
  await w.edit(louder);
  const mine = shownNow(w);
  expect(mine.curve).toBe(true);
  await w.measure(...IE900);
  expect(shownNow(w)).toEqual({ title: null, filters: undefined, curve: false });
  expect(line()).toBe("EQ for “HD 600” hidden. Select that measurement to show it again.");
  expect(w.runs.list).toHaveLength(1);
  await w.measure(...HD600);
  expect(shownNow(w)).toEqual(mine);
  // (with an EQ calculated for it, the other measurement shows that one, and says nothing)
  w.runs.finished(OTHER_RUN, false);
  await w.measure(...IE900);
  expect(w.eq.shown!.filters).toEqual(OTHER_RUN.results[0].filters);
});

test("result: an EQ by hand stays on the card when another measurement is selected", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(100, 3)] } });
  await w.measure(...IE900);
  expect(shownNow(w)).toMatchObject({ title: "Manual", filters: [peak(100, 3)] });
  expect(w.words("result-line")).toBe("from scratch · 1 filter · HD 600 → Harman 2018");
  expect(told()).toBeFalsy();
});

test("File name follows the EQ until you type in it, then it is yours, spaces around it left out; emptied, the app's own is back when you leave it, and another EQ shown has its own", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  const box = w.guide<HTMLInputElement>("file-name")!;
  expect([box.value, box.placeholder]).toEqual(["HD 600 to Harman 2018 - 5 filters", "Auto-generated name"]);
  await w.type(box, " Mine ");
  await w.edit(louder);
  expect(box.value).toBe(" Mine ");
  await w.type(box, "");
  expect(box.value).toBe("");
  box.blur();
  await settle();
  expect(box.value).toBe("HD 600 to Harman 2018 - 5 filters, edited");
  await w.type(box, "Mine");
  await w.choose("made-eqs", "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  expect(box.value).toBe("HD 600 to Harman 2018 - 5 filters");
});

test("the EQs are kept while the window is hidden: the EQ shown, its edits and its File name are back when it shows again", async () => {
  const w = await openResult({ runs: [RUN, OTHER_RUN, RUN] });
  await w.edit(louder);
  await w.type(w.guide<HTMLInputElement>("file-name")!, "Mine");
  const look = () => [w2.runs.list.map((r) => r.n), w2.words("result-title"), { id: w2.eq.shown!.id, filters: w2.eq.shown!.filters }, w2.guide<HTMLInputElement>("file-name")!.value];
  let w2 = w;
  const before = look();
  await fromRust("window-hiding");
  await settle();
  const kept = argsOf("session_save").at(-1)!;
  w.unmount();
  w2 = await openResult({ studio: w.studio, runs: [], rust: { session_load: JSON.parse(JSON.stringify(kept)) } });
  expect(look()).toEqual(before);
  // (it still leaves with its measurement)
  await w2.measure(...IE900);
  expect(w2.words("result-title")).toBe("Best fit");
  expect(w2.runs.run!.n).toBe(2);
});
