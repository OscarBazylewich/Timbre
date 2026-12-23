// The graph on the page: the names over it, View, Y range, Channels and Files, the values under the pointer, previews,
// the EQ shown and its edits, and what happens with no curves. Ported from tests\ui\test_graph.py,
// test_live_graph_place.py, test_page.py and test_fixes_kept.py (names kept).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import type { Pin } from "../../src/lib/graph/drawing";
import { EDIT_MS, NO_CURVES } from "../../src/screens/eq/layout/eq.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { also, cmdError, redraws } from "../kit";
import { argsOf, F, FILES, FILTERS, held, NOTHING_YET, openEq, POINTS, Studio, told } from "./fixture";
import { giveParts } from "./parts";
import Part from "./Part.svelte";

beforeEach(() => {
  giveParts();
  boxes.clear();
});

type W = Awaited<ReturnType<typeof openEq>>;
const choose = async (w: W, name: string, words: string) => {
  await fireEvent.click(w.guide(name)!);
  await fireEvent.click([...document.querySelectorAll(".select-list [role='option']")].find((r) => r.textContent!.trim() === words)!);
};
const removeOf = (w: W, name: string) => w.name(name).parentElement!.querySelector<HTMLElement>(".x");
const preview = (key: string, name = key) =>
  told({ type: "PreviewAdd", key, name, kind: "measurement", vals: F.map(() => 62), body: { src: "db", name } });

test("make an EQ: with no target or no measurement the graph shows its usual axes (20 Hz to 20 kHz, a dB scale) and one gray line in their middle, its cause still under the graph; another failure has the axes, not the line; with curves the line goes", async () => {
  const studio = new Studio(NOTHING_YET);
  also(studio.handlers());
  const w = await openEq();
  const line = () => w.guide("graph")!.querySelector(".words")?.textContent ?? null;
  const cause = () => w.c.querySelector(".note")?.textContent ?? null;
  const hz = [...w.guide("graph")!.querySelectorAll(".axis-x span")].map((s) => s.textContent);
  expect([line(), cause(), w.marks(), hz]).toEqual([
    NO_CURVES,
    "No target selected",
    [-10, -5, 0, 5, 10],
    ["20", "50", "100", "200", "500", "1k", "2k", "5k", "10k", "20k"],
  ]);
  expect([w.guide("listen"), w.guide("error-without-eq"), w.names()]).toEqual([null, null, {}]);
  studio.files = { ...studio.files, targets: ["Flat.txt"] };
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(cause()).toBe("No measurement selected"));
  // (only what is missing: 1.7.17 named both)
  expect(line()).toBe("No curves yet. Select a measurement.");
  studio.files = { ...structuredClone(FILES), targets: [], active_target: "" };
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(cause()).toBe("No target selected"));
  expect(line()).toBe("No curves yet. Select a target.");
  studio.files = structuredClone(FILES);
  studio.settings = { ...studio.settings, files: { active_target: "Flat.txt", excluded: FILES.measurements.map((m) => m.name) } };
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(cause()).toBe("No measurement selected"));
  expect(line()).toBe("No curves yet. Select a measurement.");

  also({
    eq_curves: () => {
      throw cmdError("words", "Flat.txt: at least 10 points needed");
    },
  });
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(cause()).toBe("Flat.txt: at least 10 points needed"));
  expect([line(), w.marks()]).toEqual([null, [-10, -5, 0, 5, 10]]);

  const whole = new Studio();
  also(whole.handlers());
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(w.curves()).toEqual(["target", "meas"]));
  expect([line(), cause(), w.path("meas")!.split("L").length]).toEqual([null, null, POINTS]);
});

test("graph views: Relative to target (the target at 0 dB, the axis Δ dB), a 30 dB Y range, the values under the pointer (Hz and each curve's dB, each value with its unit); kept in the settings", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await choose(w, "graph-view", "Difference from target");
  await choose(w, "graph-y-range", "30 dB");
  expect([w.unit(), w.marks(), w.path("target")]).toEqual(["Δ dB", [-10, -5, 0, 5, 10], expect.stringMatching(/^M0 500L/)]);
  const plot = w.guide("graph")!.querySelector<HTMLElement>(".plot")!;
  plot.getBoundingClientRect = () => new DOMRect(100, 0, 900, 300);
  await fireEvent.pointerMove(plot, { clientX: 100 + 900 / 3 });
  expect(w.words("graph-values")).toMatch(/^201 Hz {2}· {2}Target \+0\.0 dB {2}· {2}Measurement [+-]\d+\.\d dB$/);
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([
    { key: "graph", value: { view: "rel" } },
    { key: "graph", value: { y: "30" } },
  ]));
});

test("graph: the pointer out of the graph, the line of its values is empty", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const plot = w.guide("graph")!.querySelector<HTMLElement>(".plot")!;
  plot.getBoundingClientRect = () => new DOMRect(0, 0, 900, 300);
  const seen: string[] = [];
  const { redraws: drawn } = await redraws(w.guide("graph")!, async () => {
    for (const [event, x] of [["pointerMove", 300], ["pointerMove", 950], ["pointerMove", 300], ["pointerLeave", 300]] as const) {
      await fireEvent[event](plot, { clientX: x });
      seen.push(w.words("graph-values")!.slice(0, 6));
    }
  });
  expect(seen).toEqual(["201 Hz", "", "201 Hz", ""]);
  // (and nothing of the graph is drawn again as the pointer moves)
  expect(drawn).toBe(0);
});

test("graph: a click on a curve's name (above the graph, or on the copy of the graph) takes that curve out of both, and a second click puts it back; the name stays in both lines, marked as hidden; kept; the error stays as it was", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const error = w.words("error-without-eq");
  await fireEvent.click(w.name("Target"));
  expect([w.curves(), w.names(), w.words("error-without-eq")]).toEqual([["meas"], { Target: false, Measurement: true }, error]);
  await waitFor(() => expect(argsOf("app_set_ui").at(-1)).toMatchObject({ value: { hidden: ["target"] } }));
  await fireEvent.click(w.name("Target"));
  expect([w.curves(), w.names()]).toEqual([["target", "meas"], { Target: true, Measurement: true }]);
});

test("graph: a target converted for another rig has a light band around it and its rig in its name; outside the fit range the graph is shaded, and follows it", async () => {
  const studio = new Studio();
  studio.rig = { ...studio.rig, applied: true, meas_rig: "5128", uncertainty: F.map(() => 2) };
  also(studio.handlers());
  const w = await openEq();
  const seen = () => [w.c.querySelectorAll(".spread").length, [...w.c.querySelectorAll(".band")].map((b) => Number(b.getAttribute("x")).toFixed(0))];
  expect([seen(), Object.keys(w.names())[0]]).toEqual([[1, ["900"]], "Target (for the 5128)"]);
  await fireEvent.click(w.name("Target (for the 5128)"));
  w.eq.set({ "scoring.band_hz": [200, 20000] });
  await tick();
  expect(seen()).toEqual([0, ["0"]]);
});

test("graph: the space of the line that has no name does nothing when clicked", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await fireEvent.click(w.guide("curve-names")!);
  expect([w.curves(), w.names()]).toEqual([["target", "meas"], { Target: true, Measurement: true }]);
});

test("graph: Files shows only with Channels ticked and more than one file; its menu has a ticked row for each file, and a row with its tick cleared takes that file's curve out of the graph; the menu stays open for the next file, until Esc or a click elsewhere", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const lines = () => w.c.querySelectorAll(".channel").length;
  expect([w.guide("graph-files"), lines()]).toEqual([null, 0]);
  await fireEvent.click(w.guide("graph-channels")!);
  expect([!!w.guide("graph-files"), lines()]).toEqual([true, 2]);
  await fireEvent.click(w.guide("graph-files")!);
  const rows = () => [...document.querySelectorAll<HTMLElement>(".mi")];
  expect(rows().map((r) => [r.textContent!.trim(), r.ariaChecked])).toEqual([
    ["HD 600 L.txt", "true"],
    ["HD 600 R.txt", "true"],
  ]);
  const ticks = () => [rows().map((r) => r.ariaChecked), lines()];
  await fireEvent.click(rows()[1]);
  const seen = [ticks()];
  await fireEvent.click(rows()[1]);
  seen.push(ticks());
  await fireEvent.pointerMove(rows()[1]);
  await fireEvent.keyDown(document.querySelector(".menu")!, { key: " " });
  seen.push(ticks());
  await fireEvent.pointerDown(document.body);
  seen.push(ticks());
  await fireEvent.click(w.guide("graph-files")!);
  await fireEvent.click(rows()[1]);
  await fireEvent.click(rows()[1]);
  await fireEvent.keyDown(document.querySelector(".menu")!, { key: "Escape" });
  seen.push(ticks());
  expect(seen).toEqual([
    [["true", "false"], 1],
    [["true", "true"], 2],
    [["true", "false"], 1],
    [[], 1],
    [[], 1],
  ]);
  w.eq.chooseDevice("IE 900");
  await waitFor(() => expect(w.guide("graph-channels")).toBeNull());
  expect([w.guide("graph-files"), lines()]).toEqual([null, 0]);
  // (a tick cleared is for the measurement shown only: back on it, each file is in the graph)
  w.eq.chooseDevice("HD 600");
  await waitFor(() => expect(lines()).toBe(2));
});

test("graph: a click on a curve's name while a demo of the Guide shows its own views saves none of them", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  w.eq.staged = { hidden: ["meas"] };
  w.eq.toggleCurve("target");
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([{ key: "graph", value: { hidden: ["target"] } }]));
});

test("review: a curve shown from Find… can be hidden from the graph (Hide previews)", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await preview("HD 650");
  expect([w.curves(), !!w.guide("hide-previews")]).toEqual([["target", "meas", "preview:HD 650"], true]);
  await fireEvent.click(w.guide("hide-previews")!);
  expect([w.curves(), w.guide("hide-previews")]).toEqual([["target", "meas"], null]);
});

test("graph: each preview's name has a ✕ (no other name has one); a click on a preview's name hides its curve, a click on its ✕ removes that preview only, hidden no more, and Hide previews stays for the other", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await preview("a", "HD 650");
  await preview("b", "K 702");
  const x = Object.keys(w.names()).filter((name) => removeOf(w, name));
  expect([x, removeOf(w, "HD 650 (preview)")!.ariaLabel]).toEqual([
    ["HD 650 (preview)", "K 702 (preview)"],
    "Remove preview: HD 650 (preview)",
  ]);
  await fireEvent.click(w.name("HD 650 (preview)"));
  expect(w.curves()).toEqual(["target", "meas", "preview:K 702"]);
  await fireEvent.click(removeOf(w, "HD 650 (preview)")!);
  expect([Object.keys(w.names()), !!w.guide("hide-previews"), w.eq.views.hidden]).toEqual([
    ["Target", "Measurement", "K 702 (preview)"],
    true,
    [],
  ]);
  await preview("a", "HD 650");
  expect(w.curves()).toContain("preview:HD 650");
  await told({ type: "PreviewRemove", key: "a" });
  expect(w.curves()).not.toContain("preview:HD 650");
});

test("graph: the same model previewed from two databases shows both curves; a click on the name hides both, a ✕ takes off its own only", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await preview("db:crinacle|HD 650|", "HD 650");
  await preview("db:oratory1990|HD 650|", "HD 650");
  const both = ["target", "meas", "preview:HD 650", "preview:HD 650"];
  expect([w.shell.eq, w.curves(), w.c.querySelector("[role='alert']")]).toEqual(["ready", both, null]);
  await fireEvent.click(w.name("HD 650 (preview)"));
  expect([w.curves(), w.eq.views.hidden]).toEqual([["target", "meas"], ["preview:HD 650"]]);
  await fireEvent.click(removeOf(w, "HD 650 (preview)")!);
  // (the one left is still hidden: they share what settings.json holds)
  expect([w.eq.previews.map((p) => p.key), w.eq.views.hidden]).toEqual([["db:oratory1990|HD 650|"], ["preview:HD 650"]]);
  await fireEvent.click(removeOf(w, "HD 650 (preview)")!);
  expect([w.eq.previews, w.eq.views.hidden]).toEqual([[], []]);
  const pin: Pin = { name: "Mine", gain: F.map(() => 3), colour: "var(--g-c4)", shown: true };
  w.eq.pins = [pin, pin];
  await tick();
  expect([w.shell.eq, w.curves().slice(2)]).toEqual(["ready", ["pin:Mine", "pin:Mine"]]);
});

test("graph: four previews at most, the oldest goes; they are worked out again with the settings", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  for (const key of ["a", "b", "c", "d", "e"]) await preview(key);
  expect(w.curves().slice(2)).toEqual(["b", "c", "d", "e"].map((k) => `preview:${k}`));
  const before = w.path("preview:e");
  w.eq.set({ "target_adjust.tilt": 1 });
  await waitFor(() => expect(w.path("preview:e")).not.toBe(before));
  expect(argsOf("eq_preview").map((a) => a.name)).toEqual(["b", "c", "d", "e"]);
});

test("graph: a manual EQ with no filters changes nothing, so the graph has no \"With the EQ\" curve, name or values (it would be the measurement's own curve); the first filter brings them, and the EQ graph says until then that a double-click adds one", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  w.eq.showEq({ id: "manual#1", filters: [] });
  await waitFor(() => expect(w.eq.numbers).not.toBeNull());
  await tick();
  const words = () => w.guide("eq-graph")!.querySelector(".words")?.textContent;
  expect([w.curves(), words()]).toEqual([["target", "meas"], "Double-click here to add a filter"]);
  w.eq.edit(FILTERS.slice(0, 1));
  await waitFor(() => expect(w.curves()).toEqual(["target", "meas", "with"]));
  expect(words()).toBeUndefined();
  expect([w.names(), w.words("filters-fold")]).toEqual([
    { Target: true, Measurement: true, "With the EQ": true },
    expect.stringMatching(/^Filters\s*1 · Pre-amp -?\d+\.\d dB/),
  ]);
  w.eq.showEq(null);
  await tick();
  expect([w.curves(), w.guide("filters-fold")]).toEqual([["target", "meas"], null]);
});

test("the EQ graph's words name a double-click only where it does something: with an empty EQ also while only the handles are in sight, never in Simple", async () => {
  const seen = [];
  for (const shown of [["handles"], ["manual"], []]) {
    also(new Studio().handlers({ features: { mode: "custom", on: shown, defaults: true, shown } }));
    const w = await openEq();
    const words = () => w.guide("eq-graph")!.querySelector(".words")?.textContent ?? "";
    const before = words();
    w.eq.showEq({ id: "manual#1", filters: [] });
    await tick();
    seen.push([before, words()]);
    w.unmount();
  }
  const add = "Double-click here to add a filter";
  expect(seen).toEqual([["", add], [`${add} and start a manual EQ`, add], ["", ""]]);
});

test("the Filters fold opens by itself for a new EQ with no filters, whose words say to click Add filter; not for one with filters, nor as the last filter of an EQ is removed; closed by you it stays closed", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const open = () => w.guide<HTMLDetailsElement>("filters-fold")!.open;
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await tick();
  const seen = [open()];
  w.eq.edit([]);
  await tick();
  seen.push(open());
  // (Manual's Add filter, and a double-click on the EQ graph: begun with its filter in one step)
  w.eq.showEq({ id: "manual#1", filters: [] });
  w.eq.edit(FILTERS.slice(0, 1));
  await tick();
  seen.push(open());
  w.eq.showEq({ id: "manual#2", filters: [] });
  await tick();
  seen.push(open());
  await fireEvent.click(w.guide("filters-fold")!.querySelector("summary")!);
  w.eq.edit(FILTERS.slice(0, 1));
  await waitFor(() => expect(open()).toBe(false));
  w.eq.edit([]);
  await tick();
  seen.push(open());
  expect(seen).toEqual([false, false, false, true, false]);
});

test("an EQ to compare is a dashed curve with its own ✕, which its owner hears of; Listen's marker stands at the frequency playing", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const pin: Pin = { name: "Mine", gain: F.map(() => 3), colour: "var(--g-c4)", shown: true };
  w.eq.pins = [pin];
  w.eq.marker = 200;
  const off = vi.fn();
  w.eq.onUnpin = off;
  await tick();
  const curve = w.c.querySelector("[data-curve='pin:Mine']")!;
  expect([curve.getAttribute("stroke-dasharray"), w.c.querySelector(".marker")!.getAttribute("x1")]).toEqual([
    expect.any(String),
    expect.stringMatching(/^333\.33/),
  ]);
  await fireEvent.click(removeOf(w, "Mine")!);
  expect(off).toHaveBeenCalledExactlyOnceWith("Mine");
  w.eq.marker = null;
  await tick();
  expect(w.c.querySelector(".marker")).toBeNull();
});

test("a handle held: the graphs change with each step while their scales stay, Rust gets the newest edit at most every 30 ms, and the scales follow once it is let go", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const live = vi.fn();
  w.eq.onLive = live;
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toContain("with"));
  const scales = () => [w.eq.drawing.range, w.marks("eq-graph")];
  const before = scales();
  const sent: { gain: number; at: number }[] = [];
  also({
    eq_edit: (a) => {
      sent.push({ gain: a.filters![1].gain, at: performance.now() });
      return { ...new Studio().numbers(a.filters!), live: { state: "saved" } as never };
    },
  });
  w.eq.hold();
  for (let gain = 4; gain <= 40; gain++) w.eq.edit(FILTERS.map((f, i) => (i === 1 ? { ...f, gain } : f)));
  await waitFor(() => expect(w.eq.numbers?.max_boost).toBeGreaterThan(39));
  await tick();
  expect([sent.map((s) => s.gain), scales()]).toEqual([[4, 40], before]);
  // (the clock of a test's timers is exact to 1 ms)
  expect(sent[1].at - sent[0].at).toBeGreaterThanOrEqual(EDIT_MS - 1);
  expect(live).toHaveBeenCalledTimes(2);
  w.eq.letGo();
  await tick();
  expect(scales()).not.toEqual(before);
});

test("the last step of an edit reaches Rust when another EQ shows while it still waits, and its answer changes nothing of the EQ shown now", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const first = held<void>();
  const sent: [string, number][] = [];
  also({
    eq_edit: async (a) => {
      sent.push([a.id!, a.filters![1].gain]);
      if (sent.length === 1) await first.answer;
      return { ...studio.numbers(a.filters!), live: null };
    },
  });
  const step = (gain: number) => w.eq.edit(FILTERS.map((f, i) => (i === 1 ? { ...f, gain } : f)));
  w.eq.showEq({ id: "profile:p:1", filters: FILTERS });
  for (const gain of [4, 5, 6]) step(gain);
  w.eq.showEq({ id: "2#1", filters: FILTERS.slice(0, 1) });
  const wide = () => w.eq.numbers?.n;
  await waitFor(() => expect(wide()).toBe(1));
  first.give();
  await waitFor(() => expect(sent).toHaveLength(2));
  expect(sent).toEqual([["profile:p:1", 4], ["profile:p:1", 6]]);
  await tick();
  expect(wide()).toBe(1);
  // (with no EQ shown after it too)
  w.eq.showEq({ id: "profile:p:2", filters: FILTERS });
  step(7);
  step(8);
  w.eq.showEq(null);
  await waitFor(() => expect(sent.at(-1)).toEqual(["profile:p:2", 8]));
  expect(w.eq.numbers).toBeNull();
});

test("answers overtaken are dropped: older curves, and the numbers of an EQ that no longer shows", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const slow = held<void>();
  let first = true;
  also({
    eq_curves: async (a) => {
      const answer = studio.curves(a.settings!, a.seq!);
      if (first) {
        first = false;
        await slow.answer;
      }
      return answer;
    },
  });
  w.eq.set({ "target_adjust.tilt": 3 });
  w.eq.set({ "target_adjust.tilt": 1 });
  await waitFor(() => expect(w.eq.curves!.seq).toBe(3));
  slow.give();
  const numbers = held<void>();
  also({ eq_numbers: async (a) => (await numbers.answer, studio.numbers(a.filters!)) });
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  w.eq.showEq(null);
  numbers.give();
  await tick();
  await tick();
  expect([w.eq.curves!.seq, w.eq.numbers]).toEqual([3, null]);
});

test("eq page: the answers of its background loads (the curves, their analysis) that arrive after the page was deleted are dropped, never reaching the deleted page", async () => {
  // ui: the saving of the files in use and the curves worked out again are the page's: their answers are dropped when
  // the page has gone
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const late = held<void>();
  also({
    eq_curves: async (a) => (await late.answer, studio.curves(a.settings!, a.seq!)),
    eq_save_settings: async () => (await late.answer, { inputs: NOTHING_YET }),
  });
  const { eq } = w;
  const was = [eq.curves, eq.inputs];
  const say = vi.spyOn(w.shell, "say");
  eq.set({ "target_adjust.tilt": 1 });
  eq.chooseTarget("Flat.txt");
  w.unmount();
  late.give();
  await eq.saved();
  await tick();
  expect([[eq.curves, eq.inputs], say.mock.calls]).toEqual([was, []]);
});

test("EQ method's buttons that fail say so in their place, and the rest of the panel works on", async () => {
  also(new Studio().handlers());
  also({ page_fault: null } as never);
  const w = await openEq();
  w.eq.foot = createRawSnippet(() => {
    throw new Error("no buttons");
  });
  await waitFor(() => expect(document.querySelector("[data-stays]")!.textContent).toMatch(/Couldn't open EQ method: no buttons\nCheck .+ for details\.$/));
  expect(w.guide("eq-method")).not.toBeNull();
});

test("the handles get the EQ graph's scale and its plot, with an EQ or none; a part that fails says so in its place, and the page works on", async () => {
  const { default: Broken } = await import("./Broken.svelte");
  giveParts({
    handles: async () => ({ default: Part }),
    method: async () => ({ default: Broken }) as never,
    listen: () => Promise.reject(new Error("no code")),
    result: async () => ({ default: Part }),
  });
  also(new Studio().handlers());
  also({ page_fault: null } as never);
  const w = await openEq();
  const part = () => w.guide("eq-graph")!.querySelector<HTMLElement>("[data-part]")!;
  await waitFor(() => expect(part()?.dataset.plot).toContain("plot"));
  expect([part().dataset.range, w.guide("your-result")!.textContent!.trim()]).toEqual(["-12,12", "HD 600"]);
  expect(w.words("eq-method")).toMatch(/Couldn't open EQ method: a fault with 3 targets\nCheck .+ for details\.$/);
  expect(w.words("listen")).toMatch(/^Couldn't open Listen: no code/);
  w.eq.showEq({ id: "1#1", filters: [{ ...FILTERS[1], gain: 14 }] });
  await waitFor(() => expect(part().dataset.range).toBe("-17.5,17.5"));
});
