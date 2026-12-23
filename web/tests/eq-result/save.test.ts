// Save filters, Copy, Open the Saved EQs folder and Keep to compare (test_save_filters.py, test_history_window.py,
// test_by_hand.py, test_opening.py and test_listen_card.py's checks of them, names kept). Rust writes the files, the
// clipboard and History (rust\studio\src\result.rs and history.rs, with tests of their own).

import { beforeEach, expect, test, vi } from "vitest";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import Compare from "../../src/screens/eq/listen/Compare.svelte";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { messageMs } from "../../src/lib/ui/message";
import { savesDone } from "../../src/screens/main/settings/saves";
import { inSight } from "../eq-method/sight";
import { also, cmdError } from "../kit";
import { argsOf, box, count, held, line, louder, openResult, peak, press, ResultStudio, RUN, settle, told } from "./fixture";
import { timeLimit } from "../kit/time";

beforeEach(() => inSight());

const OFF = { ...peak(300, 2), enabled: false };
const NAME = "HD 600 to Harman 2018 - 5 filters";
const FILE = `${NAME} - filters.txt`;
const off = (filters: readonly EqFilter[]) => filters.map((f) => ({ ...f, enabled: false }));

test("ui: Save filters writes the file under the File name", async () => {
  const w = await openResult();
  await w.type(w.guide<HTMLInputElement>("file-name")!, " UI check ");
  await w.edit((f) => [...f, OFF]);
  await w.click("save-filters");
  const [sent] = argsOf("eq_export");
  // (a filter switched off goes too: the file keeps it as an OFF line)
  expect(sent).toMatchObject({ name: "UI check", filters: w.eq.shown!.filters, preamp: w.eq.numbers!.preamp_raw });
  expect(sent.replace).toBeUndefined();
  expect(line()).toBe("Saved to Saved EQs");
  expect(w.studio.history).toMatchObject([{ saved: true, device: "HD 600", label: expect.stringMatching(/ \(edited\)$/) }]);
});

test("the messages of Save filters, Use on device and History's Show go as soon as their words are read: they lie over the next button", async () => {
  const w = await openResult();
  const e = { ...RUN.results[2], when: 1, base: "b", device: "HD 600", target: "Harman 2018", target_file: "Harman 2018.txt", meas_files: ["HD 600 L.txt", "HD 600 R.txt"] };
  const acts: [string, () => Promise<unknown>][] = [
    ["Saved to Saved EQs", () => w.click("save-filters")],
    ["is now", () => w.pick("Headset")],
    ["Loaded from History", async () => (w.eq.told({ type: "ShowHistoryEntry", entry: e as never }), await settle(), await settle())],
  ];
  const waits = vi.spyOn(globalThis, "setTimeout");
  for (const [words, act] of acts) {
    waits.mockClear();
    await act();
    expect(line()).toContain(words);
    const longest = Math.max(...waits.mock.calls.map(([, ms]) => ms ?? 0));
    expect(longest, words).toBe(messageMs(line()));
  }
  waits.mockRestore();
});

test("with Equalizer APO as Your EQ app the main button is Use on device, which makes the EQ play; with another app or none it is Save filters", async () => {
  const accents: Record<string, (string | undefined)[]> = {};
  for (const eq_app of ["apo", "peace", "hiby", ""]) {
    const w = await openResult({ studio: new ResultStudio().with({ eq_app }) });
    accents[eq_app] = [...w.card()!.querySelectorAll<HTMLElement>(".btn.accent")].map((b) => b.dataset.guide);
    w.unmount();
  }
  expect(accents).toEqual({ apo: ["use-on-device"], peace: ["save-filters"], hiby: ["save-filters"], "": ["save-filters"] });
});

test("Save filters asks before it writes over files of these names: Cancel, the default, writes nothing; Replace writes them", async () => {
  const w = await openResult();
  w.studio.saved = [FILE];
  await w.click("save-filters");
  const asked = box("Save filters")!;
  const words = [...asked.querySelectorAll("p, li")].map((p) => p.textContent!.trim());
  expect(words).toEqual([
    "These files already exist in Saved EQs:",
    FILE,
    "Replace them? Change the file name to save separately.",
  ]);
  press(asked, "Cancel");
  await settle();
  expect([box("Save filters"), count("eq_export"), w.eq.history, line()]).toEqual([null, 1, [], ""]);
  await w.click("save-filters");
  press(box("Save filters")!, "Replace");
  await settle();
  expect(argsOf("eq_export").at(-1)).toMatchObject({ name: NAME, replace: true });
  expect(line()).toBe("Saved to Saved EQs");
  expect(w.eq.history).toHaveLength(1);
});

test("a quit, a restore or a move of your files waits for a file being saved and its entry in History, and not for the question about files there already", async () => {
  const w = await openResult();
  const wrote = held<null>();
  const now = w.studio.handlersNow().eq_export as (a: unknown) => unknown;
  also({ eq_export: (a) => wrote.answer.then(() => now(a)) as never });
  w.guide("save-filters")!.click();
  await settle();
  let done = false;
  const all = savesDone().then(() => (done = true));
  await settle();
  const early = done;
  wrote.give(null);
  await all;
  expect([early, count("hist_add"), w.eq.history.length]).toEqual([false, 1, 1]);
  await w.click("save-filters");
  expect(box("Save filters")).not.toBeNull();
  await savesDone();
  press(box("Save filters")!, "Cancel");
});

test("Save filters: History's entry says what the EQ was made for at the click, also when that changes before the file is written or at the question", async () => {
  const w = await openResult();
  const wrote = held<null>();
  const now = w.studio.handlersNow().eq_export as (a: unknown) => unknown;
  also({ eq_export: (a) => wrote.answer.then(() => now(a)) as never });
  const range = (from: number, to: number) => {
    const { settings } = w.eq;
    w.eq.replace({ ...settings, scoring: { ...(settings.scoring as object), band_hz: [from, to] } }, false);
  };
  range(20, 10000);
  w.guide("save-filters")!.click();
  await settle();
  range(100, 5000);
  wrote.give(null);
  await savesDone();
  await settle();
  expect(w.eq.history.map((e) => (e as unknown as { band: number[] }).band)).toEqual([[20, 10000]]);
  // (at the question: the measurement goes away)
  await w.click("save-filters");
  await w.measure();
  expect(w.eq.curves).toBeNull();
  press(box("Save filters")!, "Replace");
  await settle();
  await savesDone();
  expect(count("hist_add")).toBe(2);
});

test("review: Save with no file ticked says so (no “Saved”, nothing in History)", async () => {
  const w = await openResult({ studio: new ResultStudio().with({ "export.apo": false }) });
  expect(w.words("will-save")).toBe("No output format selected. Choose your EQ app, or enable a format in Settings › Saved files.");
  await w.click("save-filters");
  expect(told()).toBe("No file type selected. Choose an EQ app, or pick formats in Settings › Saved files.");
  expect([count("eq_export"), count("hist_add"), line()]).toEqual([0, 0, ""]);
});

test("an EQ with every filter switched off isn't saved: a bubble at Save filters says so", async () => {
  const w = await openResult();
  await w.edit(off);
  await w.click("save-filters");
  expect(told()).toBe("No filters to save. Enable at least one filter.");
  expect(count("eq_export")).toBe(0);
});

test("ui: for an EQ app without a file of its own (Qudelix 5K), Save filters writes the list of filters as Equalizer APO text, and the line under File name says so", async () => {
  const studio = new ResultStudio().with({ eq_app: "qudelix_5k", "best_fit.layout": "app:qudelix_5k" });
  const w = await openResult({ studio });
  expect(w.tip("save-filters")).toBe("Will save: Equalizer APO / squig.link (.txt)");
  await w.click("save-filters");
  await vi.waitFor(() => expect(w.studio.saved).toEqual([FILE]), timeLimit(1_000));
});

test("ui: the line under File name says what Save filters writes as soon as the page opens", async () => {
  const w = await openResult({ studio: new ResultStudio().with({ "export.graphic": true }), runs: [] });
  w.runs.finished(RUN, false);
  await settle();
  // (the line is Save filters' tooltip now, and under File name only with no file type ticked)
  expect(w.tip("save-filters")).toBe("Will save: Equalizer APO / squig.link (.txt), GraphicEQ for Wavelet (.txt)");
  expect(w.guide("will-save")).toBeNull();
});

test("a file that can't be written is said in a box titled Save filters; one saved whose entry can't be added to History is still said as saved", async () => {
  const w = await openResult();
  also({ hist_add: () => Promise.reject(cmdError("words", "the disk is full")) });
  await w.click("save-filters");
  expect(line()).toBe("Saved to Saved EQs. Couldn't add EQ to History: the disk is full");
  also({ eq_export: () => Promise.reject(cmdError("words", "Couldn't write the file")) });
  await w.click("save-filters");
  expect(box("Save filters")!.textContent).toContain("Couldn't write the file");
});

test("a second click on Save filters before the first is done saves once, and what is saved is the EQ at the click", async () => {
  const w = await openResult();
  const wait = held<{ written: Record<string, string>; preamp: number; notes: string[] }>();
  also({ eq_export: () => wait.answer });
  const before = w.eq.shown!.filters;
  await w.click("save-filters");
  await w.click("save-filters");
  await w.edit(louder);
  wait.give({ written: { apo: "C:\\a.txt" }, preamp: -1, notes: [] });
  await settle();
  expect(count("eq_export")).toBe(1);
  expect([argsOf("eq_export")[0].filters, w.studio.history[0].filters]).toEqual([before, before]);
});

test("ui: History keeps a saved EQ (copying the same one again doesn't add another)", async () => {
  const w = await openResult();
  await w.click("save-filters");
  const [kept] = w.eq.history;
  expect(kept).toMatchObject({ saved: true, device: "HD 600", target: "Harman 2018", mode: "best_fit", filters: RUN.results[2].filters });
  await w.click("copy-filters");
  expect(w.eq.history.map((e) => e.key)).toEqual([kept.key]);
});

test("ui: the message after Copy is “Copied filters” (the words of the text survey, 2026-11-24)", async () => {
  const w = await openResult();
  await w.edit((f) => [...f, OFF]);
  await w.click("copy-filters");
  expect(line()).toBe("Copied filters");
  // (only the filters switched on are in the text)
  expect(argsOf("eq_copy")[0].filters).toEqual(RUN.results[2].filters);
  also({ eq_copy: { apo: "", preamp: 0, history: null, history_error: "the disk is full" } });
  await w.click("copy-filters");
  expect(line()).toBe("Copied filters. Couldn't add EQ to History: the disk is full");
  also({ eq_copy: () => Promise.reject(cmdError("words", "The clipboard is in use")) });
  await w.click("copy-filters");
  expect(box("Copy")!.textContent).toContain("The clipboard is in use");
});

test("Open the Saved EQs folder opens the folder of the saved files, or says in a box why it can't", async () => {
  const w = await openResult();
  await w.click("open-saved");
  expect(argsOf("eq_open_folder")).toEqual([{ what: "output" }]);
  also({ eq_open_folder: () => Promise.reject(cmdError("words", "No such folder")) });
  await w.click("open-saved");
  expect(box("Open the Saved EQs folder")!.textContent).toContain("No such folder");
});

test("by hand: Save filters writes it and keeps it in History (By hand); this session's runs list it", async () => {
  const w = await openResult({ hand: { filters: [peak(1000, 3)], source: "pasted" } });
  await w.click("save-filters");
  expect(w.studio.saved).toEqual(["HD 600 to Harman 2018 - manual, 1 filter - filters.txt"]);
  expect(w.eq.history).toMatchObject([{ mode: "manual", label: "pasted · 1 filter", filters: [peak(1000, 3)] }]);
  expect((await w.rows("made-eqs"))[0]).toBe("#2  ·  Manual  ·  HD 600 → Harman 2018");
});

// ---------------------------------------------------------------- Keep to compare

const compare = { compare: async () => ({ default: Compare as never }) };

test("listen: Keep to compare adds the result once (kept for this IEM, on the graph, a version to hear)", async () => {
  const w = await openResult({ parts: compare });
  await w.click("keep-to-compare");
  const { eqs, device } = argsOf("listen_save")[0] as { eqs: Record<string, unknown>[]; device: string };
  expect(device).toBe("HD 600");
  expect(eqs).toMatchObject([{ name: "#1: Best fit, 5 filters", note: expect.stringMatching(/^error \d\.\d\d dB$/), shown: true, color: 0 }]);
  expect(eqs[0].filters).toEqual(RUN.results[2].filters);
  // (in the list and on the graph)
  expect([w.guide<HTMLInputElement>("compare-name:1")!.value, w.eq.pins.map((p) => p.name)]).toEqual([
    "#1: Best fit, 5 filters",
    ["#1: Best fit, 5 filters"],
  ]);
  await w.click("keep-to-compare");
  expect([line(), count("listen_save")]).toEqual(["Already in EQs to compare", 1]);
});

test("listen: the window's line says an EQ added to the EQs to compare (with its IEM) and one removed", async () => {
  const w = await openResult({ parts: compare });
  await w.edit(louder);
  await w.click("keep-to-compare");
  expect(line()).toBe("Added “#1: Best fit, 5 filters (edited)” to EQs to compare for HD 600");
});

test("listen: Keep to compare of a graphic EQ's result names it with “N bands”, keeps its engine, and its row counts bands", async () => {
  const results = RUN.results.map((r) => ({ ...r, engine: "graphic", layout: "graphic_10" }));
  const w = await openResult({ runs: [{ ...RUN, results }], parts: compare });
  await w.click("keep-to-compare");
  expect(w.studio.lists["HD 600"]).toMatchObject([{ name: "#1: Best fit, 5 bands", engine: "graphic" }]);
});

test("review: Listen refuses an EQ with no filter switched on; a new EQ to compare takes a colour not in use", async () => {
  const kept = (color: number) => ({ key: `k${color}`, name: "Kept", filters: [peak(100 * (color + 1), 1)], color });
  const own = new ResultStudio();
  own.lists["HD 600"] = [kept(0), kept(2)];
  const w = await openResult({ studio: own, parts: compare });
  await w.edit(off);
  await w.click("keep-to-compare");
  expect([told(), count("listen_save")]).toEqual(["This EQ has no filters to compare", 0]);
  await w.edit(() => RUN.results[2].filters as EqFilter[]);
  await w.click("keep-to-compare");
  expect(w.studio.lists["HD 600"].map((e) => e.color)).toEqual([0, 2, 1]);
});

/** The next eq_numbers waits until the function given back is called; those after it are answered at once. */
function numbersWait(w: Awaited<ReturnType<typeof openResult>>) {
  const wait = held<null>();
  const now = w.studio.handlersNow().eq_numbers as (a: unknown) => unknown;
  let first = true;
  also({
    eq_numbers: ((a: unknown) => {
      if (!first) return now(a);
      first = false;
      return wait.answer.then(() => now(a));
    }) as never,
  });
  return () => wait.give(null);
}

test("Keep to compare adds the EQ to the list of the measurement in use at the click, also when another one is chosen before it is answered", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(100, 3)] }, parts: compare });
  const answer = numbersWait(w);
  w.guide("keep-to-compare")!.click();
  await settle();
  await w.measure("IE 900.txt");
  expect(w.eq.curves!.name).toBe("IE 900");
  answer();
  await settle();
  await settle();
  const names = (list: Record<string, unknown>[] = []) => list.map((e) => e.name);
  expect([names(w.studio.lists["HD 600"]), names(w.studio.lists["IE 900"])]).toEqual([["#1: Manual, 1 filter"], []]);
  expect(line()).toBe("Added “#1: Manual, 1 filter” to EQs to compare for HD 600");
  expect([w.guide("compare-name:1"), w.eq.pins]).toEqual([null, []]);
  // (the same checks as for the list in sight)
  await w.measure("HD 600 L.txt", "HD 600 R.txt");
  const again = numbersWait(w);
  w.guide("keep-to-compare")!.click();
  await settle();
  await w.measure("IE 900.txt");
  again();
  await settle();
  await settle();
  expect([line(), w.studio.lists["HD 600"].length]).toEqual(["Already in EQs to compare", 1]);
});

test("Keep to compare twice, then another measurement before either is answered: both EQs are in the list", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(100, 3)] }, parts: compare });
  const [first, list] = [held<null>(), listenOf(w.eq).compared];
  const now = w.studio.handlersNow().eq_numbers as (a: unknown) => unknown;
  let [asked, hold] = [0, true];
  also({ eq_numbers: ((a: unknown) => (hold ? (asked++, first.answer.then(() => now(a))) : now(a))) as never });
  const one = list.addSelected();
  w.eq.edit([peak(2000, -4)]);
  const two = list.addSelected();
  hold = false;
  expect(asked).toBeGreaterThanOrEqual(2);
  await w.measure("IE 900.txt");
  first.give(null);
  await Promise.all([one, two]);
  expect(w.studio.lists["HD 600"].map((e) => (e.filters as EqFilter[])[0].freq)).toEqual([100, 2000]);
});

test("Keep to compare with no measurement in use any more says to select one, and adds nothing to the last one's list", async () => {
  const w = await openResult({ runs: [], hand: { filters: [peak(100, 3)] }, parts: compare });
  await w.measure();
  expect(w.eq.curves).toBeNull();
  await w.click("keep-to-compare");
  expect([told(), count("listen_save")]).toEqual([
    "Select a measurement first. Comparison lists are stored per IEM or headphone.",
    0,
  ]);
});

test("Keep to compare right after an edit records the error of the filters as they are now, not the one still on the card", async () => {
  const w = await openResult({ parts: compare });
  const card = w.eq.numbers!.rms!.toFixed(2);
  also({ eq_edit: () => new Promise(() => {}) as never });
  w.eq.edit(louder(w.eq.shown!.filters));
  const now = w.studio.numbers(w.eq.shown!.filters).rms!.toFixed(2);
  await w.click("keep-to-compare");
  expect(now).not.toBe(card);
  expect(w.studio.lists["HD 600"]).toMatchObject([{ note: `error ${now} dB` }]);
});

test("a full list and no measurement are said in a bubble at Keep to compare", async () => {
  const full = new ResultStudio();
  full.lists["HD 600"] = Array.from({ length: 12 }, (_, i) => ({ key: String(i), name: "Kept", filters: [peak(100 + i, 1)] }));
  const w = await openResult({ studio: full, parts: compare });
  await w.click("keep-to-compare");
  expect(told()).toBe("EQs to compare is full (max 12). Remove one first.");
  w.unmount();
  const studio = new ResultStudio();
  studio.files.measurements = [];
  const none = await openResult({ studio, runs: [], hand: { filters: [peak(100, 3)] }, parts: compare });
  await none.click("keep-to-compare");
  expect(told()).toBe("Select a measurement first. Comparison lists are stored per IEM or headphone.");
});

