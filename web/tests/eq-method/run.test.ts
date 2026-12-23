// A calculation from Calculate to its end (test_run_keeps_the_page.py, test_run_and_result.py, test_page.py and
// test_page_rules.py's checks of it, names kept).

import { beforeEach, expect, test, vi } from "vitest";
import { cmdError as error } from "../../src/lib/api/mock";
import type { RunState } from "../../src/lib/api/types/RunState.gen";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { filtersKey, runsOf } from "../../src/screens/eq/method/runs.svelte";
import { savesDone } from "../../src/screens/eq/layout/saves";
import { FILTERS, argsOf, box, count, held, press } from "../eq/fixture";
import { also } from "../kit";
import { fromRust } from "../main/fixture";
import { AUTO, line, MethodStudio, openMethod, peak, profileEq, RESULT, settle, told, undo, type Page } from "./fixture";
import { inSight } from "./sight";

beforeEach(() => inSight());

const focused = () => (document.activeElement as HTMLElement | null)?.dataset.guide ?? document.activeElement?.textContent?.trim();
const bar = (w: Page) => w.guide("progress");
const FOLLOWS = "EQ #2 is ready. Your manual EQ stays here: select #2 in “EQs that you made”.";

test("ui: the Run button makes a result: its numbers, its filters, the best for each count", async () => {
  const w = await openMethod();
  await w.click("calculate");
  expect(argsOf("run_start")[0]).toMatchObject({ mode: "best_fit", analysis: AUTO.analysis });
  await w.studio.progress(12, 36, "12 of 36 EQs", 1.6);
  expect(w.words("progress-line")).toBe("12 of 36 EQs · 2 s");
  expect([bar(w)!.ariaValueNow, bar(w)!.ariaValueMax]).toEqual(["12", "36"]);
  await w.studio.ends();
  expect([bar(w), w.words("progress-line")]).toEqual([null, "Done in 1.4 s"]);
  const runs = runsOf(w.eq);
  expect(runs.run).toMatchObject({ mode: "best_fit", n: 1, device: "HD 600", pick: 0 });
  expect(runs.result).toMatchObject({ id: 0, n_filters: 3, rms: 0.42 });
  expect(w.eq.shown).toEqual({ id: "run:1:0", filters: FILTERS });
  expect(w.eq.pane).toBe("result");
  // (another filter count of it, and back)
  runs.select(1);
  expect([w.eq.shown!.id, w.eq.shown!.filters.length]).toEqual(["run:1:1", 5]);
  runs.select(0);
  expect(w.eq.shown).toEqual({ id: "run:1:0#2", filters: FILTERS });
});

test("review: the runs of this session are kept and one can be chosen again (Runs this session)", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  const entries: number[] = [];
  runs.onHistory = (run) => entries.push(run.n);
  for (const _ of [1, 2]) {
    await w.click("calculate");
    await w.studio.ends();
  }
  expect(runs.list.map((r) => r.n)).toEqual([1, 2]);
  runs.show(runs.list[0]);
  expect([runs.run!.n, entries]).toEqual([1, [1, 2]]);
});

test("a calculation has exactly the settings now, saved first, and the automatic values worked out for them", async () => {
  const w = await openMethod();
  const order: string[] = [];
  const save = held<null>();
  also({
    eq_save_settings: async (a) => {
      order.push("saving");
      await save.answer;
      order.push("saved");
      w.studio.settings = a.settings!;
      return { inputs: w.studio.inputs() };
    },
    run_start: () => (order.push("started"), { id: 1 }),
  });
  w.eq.set({ "scoring.ear_db": 0.35, "auto.manual": ["scoring.ear_db"] });
  await w.click("calculate");
  await settle();
  save.give(null);
  await savesDone();
  await settle();
  expect(order.at(-1)).toBe("started");
  expect(order.lastIndexOf("saved")).toBe(order.length - 2);
  expect(argsOf("run_start")[0]).toMatchObject({ settings: { scoring: { ear_db: 0.35 } } });
});

test("eq page: while a run goes on, the keyboard focus is on its Cancel, in sight (it went to the Target row's Adjust…)", async () => {
  const w = await openMethod();
  await w.click("calculate");
  expect(focused()).toBe("cancel");
  expect(w.guide<HTMLButtonElement>("calculate")!.disabled).toBe(true);
  // (a second one: nothing)
  w.guide("calculate")!.click();
  await settle();
  expect(count("run_start")).toBe(1);
});

test("eq page: while a run goes on its Cancel shows at the Run row's end and nothing before it moves; the line under Run takes no room until it says something", async () => {
  const w = await openMethod();
  const row = () => [...w.guide("calculate")!.parentElement!.querySelectorAll<HTMLElement>("button")].map((b) => b.dataset.guide);
  expect([row(), w.guide("progress-line")]).toEqual([["calculate"], null]);
  await w.click("calculate");
  expect([row(), w.words("progress-line")]).toEqual([["calculate", "cancel"], "In progress…"]);
});

test("eq page: Cancel clicked, the page stays where it was when the run stops, and the focus goes back to Calculate (Cancel, hidden with the focus, gave it to the Target row's Adjust… at the page's top)", async () => {
  const w = await openMethod();
  await w.click("calculate");
  await w.click("cancel");
  expect(count("run_cancel")).toBe(1);
  await w.studio.ends("cancelled");
  expect([focused(), w.guide("cancel"), w.words("progress-line")]).toEqual(["calculate", null, "Canceled"]);
  expect([w.eq.shown, runsOf(w.eq).list, w.eq.pane]).toEqual([null, [], "choose"]);
});

test("the focus goes with Your result as it comes to the front, from anywhere in Choose", async () => {
  for (const from of ["calculate", "target-list", "box:target_adjust.tilt"]) {
    const w = await openMethod();
    await w.click("target-adjust");
    await w.click("calculate");
    w.guide(from)!.focus();
    await w.studio.ends();
    expect([from, w.eq.pane, document.activeElement?.role, document.activeElement?.textContent?.trim()]).toEqual([from, "result", "tab", "Your result"]);
    w.unmount();
  }
});

test("Your result stays where you put it while the calculation went on", async () => {
  const w = await openMethod();
  await w.click("calculate");
  w.eq.pane = "result";
  await settle();
  w.eq.pane = "choose";
  await settle();
  await w.studio.ends();
  expect([w.eq.pane, w.eq.shown?.id]).toEqual(["choose", "run:1:0"]);
  expect(line()).toBe("EQ #1 is ready in Your result.");
});

test("a calculation that ends while you are on another screen says so there; with Your result in front nothing is said: the EQ shows", async () => {
  const w = await openMethod();
  const ends = async () => {
    closeBubble("say");
    await w.studio.ends();
    return [w.eq.pane, line()];
  };
  await w.click("calculate");
  const stayed = await ends();
  w.eq.pane = "choose";
  await settle();
  await w.click("calculate");
  w.shell.screen = "devices";
  await settle();
  const away = await ends();
  w.shell.screen = "eq";
  w.eq.pane = "choose";
  await settle();
  await w.click("calculate");
  w.eq.pane = "result";
  await settle();
  expect([stayed, away, await ends()]).toEqual([
    ["result", ""],
    ["result", "EQ #2 is ready in Your result."],
    ["result", ""],
  ]);
});

test("eq page: a manual EQ begun while a calculation goes on: Manual shows, with the calculation's progress line under it and Cancel in its row", async () => {
  const w = await openMethod();
  w.studio.profileEqs = { p1: profileEq("Quiet", [peak(900, 2)]) };
  await w.click("calculate");
  w.eq.editProfile("p1");
  await settle();
  expect([w.wayNow(), w.words("progress-line"), w.words("cancel")]).toEqual(["Manual", "In progress…", "Cancel"]);
  expect(w.guide("cancel")!.parentElement).toBe(w.guide("hand-start")!.parentElement);
});

test("eq page: the calculation ended, the manual EQ stays on the card as it was, the calculated EQ is in EQs that you made (the manual EQ still the one selected), a message says where, and Cancel and the progress line are gone", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  await w.click("calculate");
  runs.begin({ filters: [peak(900, 2)], source: "from a test" });
  w.way("Manual");
  await settle();
  await w.studio.ends();
  expect([runs.run!.mode, w.eq.shown!.filters]).toEqual(["manual", [peak(900, 2)]]);
  expect(runs.list.map((r) => [r.mode, r.n, r.historyDue])).toEqual([["best_fit", 2, true], ["manual", 1, undefined]]);
  expect(line()).toBe(FOLLOWS);
  expect([w.guide("cancel"), bar(w)]).toEqual([null, null]);
});

test("eq page: the calculated EQ, selected there, shows on the card (History gets it then)", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  const entries: number[] = [];
  runs.onHistory = (run) => entries.push(run.n);
  runs.begin({ filters: [peak(900, 2)], source: "from a test" });
  runs.finished(RESULT, true);
  expect(entries).toEqual([]);
  runs.show(runs.list[0]);
  runs.show(runs.list[1]);
  runs.show(runs.list[0]);
  expect([runs.run!.mode, runs.run!.historyDue, entries]).toEqual(["best_fit", undefined, [2]]);
});

test("eq page: a focus that the user moves from Cancel to a different control while the run goes on stays on that control when the run is done", async () => {
  const w = await openMethod();
  await w.click("calculate");
  w.guide("eq-app")!.focus();
  w.eq.pane = "choose";
  await w.studio.ends("cancelled");
  expect(focused()).toBe("eq-app");
});

test("eq page: Space on Calculate gives the focus to Cancel; Manual's Cancel, gone with the focus when the run ends, gives it to Start", async () => {
  const w = await openMethod();
  await w.click("calculate");
  expect(focused()).toBe("cancel");
  runsOf(w.eq).begin({ filters: [peak(900, 2)], source: "from a test" });
  w.way("Manual");
  await settle();
  w.guide("cancel")!.focus();
  await w.studio.ends();
  expect(focused()).toBe("hand-start");
});

test("make the EQ: a run (Run) shows Automatic, where its progress and Cancel are", async () => {
  const w = await openMethod();
  await w.click("calculate");
  expect([w.wayNow(), !!w.guide("cancel"), !!bar(w), count("app_set_ui")]).toEqual(["Automatic", true, true, 0]);
});

test("make the EQ: on Manual the line under Start does not keep the time of the last calculation, and keeps the line of a calculation in progress", async () => {
  const w = await openMethod();
  await w.click("calculate");
  w.way("Manual");
  await settle();
  expect(w.words("progress-line")).toBe("In progress…");
  await w.studio.ends();
  w.way("Automatic");
  await settle();
  expect(w.words("progress-line")).toBe("Done in 1.4 s");
  w.way("Manual");
  await settle();
  expect(w.guide("progress-line")).toBeNull();
});

test("make an EQ: Calculate with no curves says to add a target and a measurement only when the app has none; with files but none ticked, to select a measurement; with files whose curves failed, it names the line below the EQ graph; and that line names the log with its full path when the EQ part gave no cause", async () => {
  const FILES = "Add a target and at least one measurement first";
  const none = new MethodStudio();
  none.files.measurements = [];
  const w = await openMethod({ studio: none });
  await w.click("calculate");
  expect([told(), count("run_start")]).toEqual([FILES, 0]);
  w.unmount();

  // (files there, none ticked: after Delete in Find, or every tick taken away)
  const unticked = new MethodStudio();
  unticked.settings = { ...unticked.settings, files: { active_target: unticked.files.active_target, excluded: unticked.files.measurements.map((m) => m.name) } };
  const u = await openMethod({ studio: unticked });
  await u.click("calculate");
  expect([told(), count("run_start")]).toEqual(["Select a measurement first", 0]);
  u.unmount();

  const fails = () => {
    throw error("internal", "");
  };
  const v = await openMethod({ rust: { eq_curves: fails } });
  await v.click("calculate");
  expect(told()).toBe("Couldn't calculate curves for these files. See the line below the EQ graph.");
  expect(count("run_start")).toBe(0);
  expect(v.eq.note).not.toBe("");
});

test("make an EQ: a calculation that failed without a message says so in a box, with the full path of the log", async () => {
  const w = await openMethod();
  await w.click("calculate");
  await w.studio.ends("error");
  const log = w.shell.log;
  expect(log).toMatch(/^[A-Z]:\\.*\.log$/);
  expect(box("Calculate")!.textContent).toContain(`Couldn't generate an EQ. Check ${log} for details.`);
  expect(w.guide("progress-line")).toBeNull();
  press(box("Calculate")!, "OK");
  await w.click("calculate");
  await w.studio.ends("error", { message: "The fit range has no data." });
  expect(box("Calculate")!.textContent).toContain("The fit range has no data.");
});

test("a calculation that Rust refuses says why in a box, and Calculate can be used again", async () => {
  const w = await openMethod();
  w.studio.run.status = "running";
  await w.click("calculate");
  expect(box("Calculate")!.textContent).toContain("Another EQ calculation is already in progress");
  expect([w.guide("cancel"), w.guide<HTMLButtonElement>("calculate")!.disabled]).toEqual([null, false]);
});

test("a calculation's end that comes before Rust said which it is, is its end; another's is not", async () => {
  const w = await openMethod();
  const start = held<{ id: number }>();
  also({ run_start: () => start.answer });
  await w.click("calculate");
  Object.assign(w.studio.run, { id: 1, status: "done", result: RESULT });
  await fromRust("run-ended", { id: 1, status: "done", message: "" });
  start.give({ id: 1 });
  await settle();
  await settle();
  expect(w.eq.shown?.id).toBe("run:1:0");
  await fromRust("run-ended", { id: 1, status: "done", message: "" });
  await settle();
  expect(runsOf(w.eq).list).toHaveLength(1);
});

const running: Partial<RunState> = { id: 4, status: "running", mode: "best_fit", done: 9, total: 36, message: "9 of 36 EQs" };

test("a calculation that goes on while the window's page is made again is followed to its end", async () => {
  const studio = new MethodStudio();
  Object.assign(studio.run, running);
  const w = await openMethod({ studio });
  expect([w.words("progress-line"), !!w.guide("cancel")]).toEqual(["9 of 36 EQs", true]);
  await studio.ends();
  expect(w.eq.shown?.id).toBe("run:1:0");
});

test("one that ended meanwhile shows its EQ, once", async () => {
  const studio = new MethodStudio();
  Object.assign(studio.run, running, { status: "done", result: RESULT });
  const w = await openMethod({ studio });
  expect([w.eq.shown?.id, runsOf(w.eq).list.length]).toEqual(["run:1:0", 1]);
  await fromRust("window-hiding");
  await settle();
  const kept = argsOf("session_save").at(-1)!;
  w.unmount();
  const again = await openMethod({ studio, rust: { session_load: kept as never } });
  expect([again.eq.shown?.id, runsOf(again.eq).list.length]).toEqual(["run:1:0", 1]);
});

test("the same filters in another order are no edit", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  runs.finished(RESULT, false);
  w.eq.edit([...FILTERS].reverse());
  expect(runs.edited).toBe(false);
  w.eq.edit(FILTERS.slice(1));
  expect(runs.edited).toBe(true);
  expect(filtersKey([])).toBe("");
});

test("the edits of the EQ that leaves the page are kept: for another measurement, a new calculation or another run; another result of it says “Edits removed”, and Undo brings them back", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  runs.finished(RESULT, false);
  const first = runs.run!;
  w.eq.edit([peak(500, 5)]);
  runs.show(null);
  expect([w.eq.shown, runs.run]).toEqual([null, null]);
  runs.show(first);
  expect([w.eq.shown, runs.edited]).toEqual([{ id: "run:1:0", filters: [peak(500, 5)], began: FILTERS }, true]);
  runs.finished(RESULT, false);
  expect([w.eq.shown!.filters, runs.edited]).toEqual([FILTERS, false]);
  const back = () => runs.show(runs.list.find((r) => r.n === 1)!);
  back();
  expect([w.eq.shown, runs.edited]).toEqual([{ id: "run:1:0", filters: [peak(500, 5)], began: FILTERS }, true]);
  runs.select(1);
  await settle();
  expect([line(), runs.result!.id, runs.edited]).toEqual(["Edits removed", 1, false]);
  await undo();
  expect([w.eq.shown, runs.result!.id, runs.edited]).toEqual([{ id: "run:1:0", filters: [peak(500, 5)], began: FILTERS }, 0, true]);
  // (Undo from another EQ: that one keeps its own edits)
  runs.select(1);
  await settle();
  runs.show(runs.list.find((r) => r.n === 2)!);
  w.eq.edit([peak(700, 2)]);
  await undo();
  expect([runs.run!.n, w.eq.shown!.filters]).toEqual([1, [peak(500, 5)]]);
  expect(runs.list.find((r) => r.n === 2)!.edit).toEqual([peak(700, 2)]);
  // (with no edits, nothing to say)
  runs.show(runs.list.find((r) => r.n === 2)!);
  w.eq.edit(FILTERS);
  const say = vi.spyOn(w.eq, "say");
  runs.select(1);
  expect([runs.result!.id, say.mock.calls]).toEqual([1, []]);
});

test("Undo of “Edits removed” takes no edits away silently: those made to the other result since come back with Undo too", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  runs.finished(RESULT, false);
  w.eq.edit([peak(500, 5)]);
  runs.select(1);
  w.eq.edit([peak(700, 2)]);
  await settle();
  await undo();
  expect([runs.result!.id, w.eq.shown!.filters, line()]).toEqual([0, [peak(500, 5)], "Edits removed"]);
  await undo();
  expect([runs.result!.id, w.eq.shown!.filters]).toEqual([1, [peak(700, 2)]]);
});

test("with 20 EQs kept, a new calculation lets go of the oldest that has no edits and isn't shown", async () => {
  const w = await openMethod();
  const runs = runsOf(w.eq);
  for (let i = 0; i < 20; i++) runs.finished(RESULT, false);
  const numbers = () => runs.list.map((r) => r.n);
  runs.show(runs.list[0]);
  w.eq.edit([peak(500, 5)]);
  runs.finished(RESULT, false);
  expect([numbers().slice(0, 3), numbers().length]).toEqual([[1, 3, 4], 20]);
  runs.finished(RESULT, false);
  expect([numbers().slice(0, 3), numbers().length]).toEqual([[1, 4, 5], 20]);
  runs.show(runs.list[0]);
  expect(w.eq.shown!.filters).toEqual([peak(500, 5)]);
});

test("“Done in …” doesn't show for a calculation that ends after another target was chosen", async () => {
  const w = await openMethod();
  await w.click("calculate");
  w.eq.inputs = { ...w.eq.inputs, active_target: "Flat.txt" };
  await settle();
  await w.studio.ends();
  w.eq.pane = "choose";
  await settle();
  expect([runsOf(w.eq).list.length, w.words("progress-line")]).toEqual([1, null]);
});

test("“Done in …” goes when another target or measurement is chosen: it was about the EQ before", async () => {
  const w = await openMethod();
  const { inputs } = w.eq;
  const measurements = inputs.measurements.map((m) => ({ ...m, name: `Other ${m.name}` }));
  for (const change of [{ active_target: "Flat.txt" }, { measurements }]) {
    await w.click("calculate");
    await w.studio.ends();
    w.eq.pane = "choose";
    await settle();
    expect(w.words("progress-line")).toBe("Done in 1.4 s");
    w.eq.inputs = { ...inputs, ...change };
    await settle();
    expect(w.words("progress-line")).toBe(null);
    w.eq.inputs = inputs;
    await settle();
  }
});
