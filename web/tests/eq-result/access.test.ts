// Your result's names, tooltips and Help (test_help_tags.py's checks of its controls and test_features_page.py's
// hidden parts, names kept).

import { beforeEach, expect, test } from "vitest";
import { entryFor, HELP } from "../../src/lib/help/data";
import { inSight } from "../eq-method/sight";
import { conventionProblems } from "../kit";
import { FEATURES, openResult, peak, RUN, settle, type ResultPage } from "./fixture";

beforeEach(() => inSight());

/** A control's tooltip, its name, and its Help key. */
const face = (w: ResultPage, guide: string) => {
  const el = w.guide(guide)!;
  return [w.tip(guide), el.ariaLabel ?? w.words(guide), el.dataset.help];
};
const has = (w: ResultPage, guide: string) => w.guide(guide) !== null && !w.guide(guide)!.closest("[hidden]");

test("every control of Your result has its name in the page, and each Help key its entry: a calculated EQ and one by hand", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  expect(conventionProblems(w.card()!)).toEqual([]);
  w.runs.begin({ filters: [peak(100, 3)], source: "from scratch" });
  await settle();
  expect(w.guide("hand-close")).not.toBeNull();
  expect(conventionProblems(w.card()!)).toEqual([]);
});

test("help: Number of filters shows no tooltip (no line of Help for it)", async () => {
  const w = await openResult();
  expect([face(w, "filter-count")[0], w.guide("filter-count")!.ariaLabel, w.guide("filter-count")!.dataset.help]).toEqual(["", "Number of filters", "fcounts"]);
});

test("help: File name shows no tooltip and keeps its name (2026-11-27)", async () => {
  const w = await openResult();
  expect(face(w, "file-name")).toEqual(["", "File name", "x_name"]);
});

test("help: Maximum gain and Maximum Q of Your result show no tooltip, and a screen reader reads only their name", async () => {
  const w = await openResult();
  expect(face(w, "result-gain")).toEqual(["", "Maximum gain  +6.0 dB", "res.boost"]);
  expect(face(w, "result-q")).toEqual(["", "Maximum Q  2.5", "res.maxq"]);
});

test("help: Error and Pre-amp of Your result keep the tooltip of their own, which a screen reader reads (no line of Help), and their entry in Help", async () => {
  const w = await openResult();
  expect([w.tip("result-error"), w.tip("result-preamp")]).toEqual([
    "Average difference from the target in the fit range",
    "Highest EQ boost, to prevent clipping",
  ]);
  for (const key of ["res.error", "res.preamp"]) expect([HELP[key].line, !!entryFor(key)]).toEqual(["", true]);
});

test("help: Adjust…, Close of a manual EQ and the EQ graph: the line for a screen reader and the line in HELP are the words of the tooltip", async () => {
  const w = await openResult({ runs: [], hand: {} });
  for (const [guide, words] of [
    ["target-adjust", "Adjust target tilt, bass, half-tilt, ear gain, treble, and air"],
    ["hand-close", "Return to previous EQ (edits stay in the list)"],
    ["eq-graph", "Drag handle: frequency & gain · Scroll on handle: Q · Right-click: filter type or remove · Double-click graph: add filter"],
  ]) {
    const key = w.guide(guide)!.closest<HTMLElement>("[data-help]")!.dataset.help!;
    expect([w.tip(guide), HELP[key].line]).toEqual([words, words]);
  }
});

test("the symbols of Your result have the names and tooltips of their actions", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  const said = (guide: string) => [w.guide(guide)!.ariaLabel ?? w.words(guide), w.tip(guide)];
  expect(said("copy-filters")).toEqual(["Copy", "Copy as Equalizer APO text (kept in History)"]);
  expect(said("open-saved")).toEqual(["Open the Saved EQs folder", ""]);
  expect(said("made-remove")).toEqual(["Remove", "Remove (saved EQs stay in History)"]);
  expect(said("all-results")).toEqual(["All 5 results", "Compare all results by filter count and max Q"]);
  expect(said("keep-to-compare")).toEqual(["Keep to compare", "Add it to EQs to compare (graph and Listen)"]);
});

test("the small tools have a symbol, whose tooltip or name says what it does, and no button's words hold a typed symbol", async () => {
  const w = await openResult({ runs: [RUN, RUN] });
  for (const guide of ["save-filters", "copy-filters", "open-saved", "made-remove"]) {
    expect(w.guide(guide)!.querySelector("svg"), guide).not.toBeNull();
  }
  for (const b of w.card()!.querySelectorAll("button")) expect(b.textContent).not.toMatch(/[✎📌+…✕]/u);
});

test("features: Simple leaves the straight way (the files, Calculate, the name, Save filters, Use on device, Play, the sounds)", async () => {
  const w = await openResult({ shown: [] });
  for (const guide of ["file-name", "save-filters", "copy-filters", "use-on-device", "filter-count"]) expect(has(w, guide), guide).toBe(true);
  expect(["all-results", "keep-to-compare"].filter((g) => has(w, g))).toEqual([]);
  w.eq.pane = "choose";
  await w.click("target-list");
  for (const guide of ["target-list", "measurement-list", "calculate"]) expect(has(w, guide), guide).toBe(true);
});

test("a feature hidden while Your result shows hides its control at once, and shown again brings it back", async () => {
  const w = await openResult();
  expect(["all-results", "keep-to-compare"].map((g) => has(w, g))).toEqual([true, true]);
  const on = (shown: string[]) => ({ ...w.shell.app, features: { mode: "custom", on: shown, defaults: true, shown } }) as typeof w.shell.app;
  w.shell.app = on(FEATURES.filter((f) => f !== "all_results" && f !== "compare"));
  await w.click("file-name");
  expect(["all-results", "keep-to-compare"].map((g) => has(w, g))).toEqual([false, false]);
  w.shell.app = on(FEATURES);
  await w.click("file-name");
  expect(["all-results", "keep-to-compare"].map((g) => has(w, g))).toEqual([true, true]);
});
