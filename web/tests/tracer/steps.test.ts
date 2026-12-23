// The tracer's three steps: what each shows, when its controls are on, and what they send to Rust. Ported from
// tests\tracer\test_trace_window.py, test_trace_look.py, test_trace_save_row.py, test_trace_graph_type.py and
// tests\eq_screen\test_picture_wait.py. Renamed where demo J's look or the plan changed what they check:
//   "tracer: 1 Axes has two rows, …" (Undo and Redo are symbols, Revert to defaults is under each step)
//   "tracer: Windows 11's symbols beside the main actions' and the tools' words (…)" (demo J's symbols)
//   "tracer: “Target of the graph” shows the gray placeholder “Select target…” …" (its words are Rust's)
// What only Edge can show (what fits, real Tab keys) is in tests\layout\tracer\steps.test.ts.

import { emit } from "@tauri-apps/api/event";
import { fireEvent, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import { conventionProblems, dialogs } from "../kit";
import { helpKeyOf } from "../../src/lib/api/conventions";
import { helpOf } from "../../src/lib/help";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import { STATES, sent } from "./stand";
import { button, open, stageSize } from "./page";

beforeEach(stageSize);

const side = () => document.querySelector(".step") as HTMLElement;
const box = (name: string) => {
  const el = side().querySelector<HTMLInputElement>(`[aria-label="${name}"]`);
  if (!el) throw new Error(`no box "${name}"`);
  return el;
};
const guide = (name: string) => side().querySelector<HTMLElement>(`[data-guide='${name}']`);
const says = (el: Element | null) => el?.getAttribute("aria-description");
const off = (name: string) => button(name).disabled;
const type = (el: HTMLInputElement, value: string) => fireEvent.input(el, { target: { value } });
/** The tracer as `state` with these changes, at this step. */
const at = (state: keyof typeof STATES, tab: 0 | 1 | 2, more: Partial<TraceState> = {}) => open({ ...STATES[state], tab, ...more });
const saving = (more: Partial<TraceState["save"]>) => ({ save: { ...STATES.traced.save, ...more } });
/** What a closed list shows. */
const chosen = (list: string) => box(list).querySelector(".shown")?.textContent;
const choose = async (list: string, choice: string) => {
  await fireEvent.click(box(list));
  await fireEvent.click([...document.querySelectorAll("[role='option']")].find((o) => o.textContent?.trim() === choice) as Element);
};

test("tracer: each control of the three steps has its name for the Guide and its Help entry", async () => {
  const seen = [];
  for (const tab of [0, 1, 2] as const) {
    const from = tab === 2 ? "website" : "traced";
    const { close } = await at(from, tab, tab === 2 ? { save: { ...STATES.website.save, from_target: true } } : {});
    seen.push(conventionProblems(document.body));
    close();
  }
  expect(seen).toEqual([[], [], []]);
});

test("tracer: 1 Axes has two rows, Red lines (dB) with Top and Bottom, Blue lines (Hz) with Left and Right (the boxes' full names for a screen reader); 2 Trace has Trace automatically first, then Curves with the curves and Add a curve, then Trace manually with its tools and the edit row, Clear set apart, then Line settings with its gray line, Color tolerance and Dashed or dotted line; Revert to defaults is under each", async () => {
  const words = () => side().innerText ?? side().textContent;
  const names = () =>
    [...side().querySelectorAll("button, input, [role='tab']")].map((e) => e.getAttribute("aria-label") ?? (e.closest("label") ?? e).textContent?.trim());
  const first = await at("opened", 0);
  const axes = [side().querySelector(".t-grid")?.textContent?.replace(/\s+/g, " ").trim(), names()];
  first.close();
  await at("traced", 1);
  expect(axes).toEqual([
    "Red lines (dB) Top Bottom Blue lines (Hz) Left Right",
    ["Top red line (dB)", "Bottom red line (dB)", "Left blue line (Hz)", "Right blue line (Hz)", "Align with grid lines", "Follow all grid lines", "Find axes again", "Read labels", "Revert to defaults"],
  ]);
  expect(names()).toEqual(["Trace automatically", "Select curve L", "Curve 1's name", "Remove curve L", "Add a curve", "Click curve", "Draw", "Erase", "Move", "Smooth", "Undo (Ctrl+Z)", "Redo (Ctrl+Shift+Z)", "Clear", "Color tolerance", "Dashed or dotted line", "Revert to defaults"]);
  expect([...side().querySelectorAll("h2")].map((h) => h.textContent)).toEqual(["Curves", "Trace manually", "Line settings"]);
  expect(words()).toContain("For Trace automatically and Click curve");
});

test("tracer: with no picture, Find axes again is off, as Read labels beside it; with a picture, both are on", async () => {
  const both = () => [off("Find axes again"), off("Read labels")];
  const gray = () => ["Top red line (dB)", "Bottom red line (dB)", "Left blue line (Hz)", "Right blue line (Hz)"].map((n) => box(n).placeholder);
  const first = await at("empty", 0);
  const none = [both(), gray()];
  first.close();
  const { stand } = await at("opened", 0);
  const one = [both(), gray()];
  await fireEvent.click(button("Find axes again"));
  stand.change({ reading_labels: true });
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(off("Read labels")).toBe(true));
  expect([none, one, both(), sent()]).toEqual([
    [[true, true], ["", "", "", ""]],
    [[false, false], ["Enter dB", "Enter dB", "Enter Hz", "Enter Hz"]],
    [false, true],
    [["trace_detect", {}]],
  ]);
});

test("tracer: with no picture, no control of 2 Trace and 3 Save that needs one is on", async () => {
  const first = await at("empty", 1);
  const trace = ["Trace automatically", "Add a curve", "Smooth", "Undo (Ctrl+Z)", "Redo (Ctrl+Shift+Z)", "Clear", "Revert to defaults"].map(off);
  first.close();
  await at("empty", 2);
  expect([trace, ["Add as measurement", "Save .txt"].map(off)]).toEqual([Array(7).fill(true), [true, true]]);
});

test("tracer: a value box shows “Enter a number” for a bad value, and its own tooltip again when it is emptied or has a good value; a screen reader reads the tooltip each time", async () => {
  const { stand } = await at("opened", 0);
  stand.on("trace_set", ({ value }, s) => (value === "abc" ? { says: { bad: "Enter a number" } } : { values: { ...s.values, d1: String(value) } }));
  const top = box("Top red line (dB)");
  const seen = [[says(top), top.classList.contains("bad")]];
  for (const text of ["abc", "", "abc", "85"]) {
    await type(top, text);
    await waitFor(() => expect(top.classList.contains("bad")).toBe(text === "abc"));
    seen.push([says(top), top.classList.contains("bad"), top.getAttribute("aria-invalid")] as never);
  }
  const allowed = "Allowed: -194 to 194 dB";
  expect(seen).toEqual([[allowed, false], ["Enter a number", true, "true"], [allowed, false, null], ["Enter a number", true, "true"], [allowed, false, null]]);
});

test("tracer: a value box keeps your words while you type; left, a value past its limits shows the limit, a word stays red until the tracer changes", async () => {
  const { stand } = await at("opened", 0);
  stand.on("trace_set", ({ value, left }, s) => {
    if (value === "abc") return { rev: s.rev, says: { bad: "Enter a number" } };
    return left ? { values: { ...s.values, d1: "194" }, status: "Adjusted to 194 dB" } : {};
  });
  const top = box("Top red line (dB)");
  top.focus();
  await type(top, "500");
  await waitFor(() => expect(sent()).toHaveLength(1));
  const typed = top.value;
  top.blur();
  await waitFor(() => expect(top.value).toBe("194"));
  expect([typed, sent()]).toEqual(["500", [["trace_set", { what: "d1", value: "500" }], ["trace_set", { what: "d1", value: "500", left: true }]]]);
  top.focus();
  await type(top, "abc");
  await waitFor(() => expect(top.classList.contains("bad")).toBe(true));
  top.blur();
  await waitFor(() => expect(sent()).toHaveLength(4));
  const stays = [top.value, top.classList.contains("bad")];
  stand.on("trace_set", () => ({ status: "" }));
  await fireEvent.click(side().querySelector("input[type='checkbox']") as Element);
  await waitFor(() => expect(top.value).toBe("194"));
  expect([stays, top.classList.contains("bad")]).toEqual([["abc", true], false]);
});

test("tracer: Read labels fills the value boxes, but not the one being typed in: that one shows the tracer's value once it is left", async () => {
  const { stand } = await at("opened", 0);
  const top = box("Top red line (dB)");
  top.focus();
  await type(top, "8");
  await waitFor(() => expect(sent()).toHaveLength(1));
  stand.change({ values: { ...stand.state.values, d1: "90", d2: "40" } });
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(box("Bottom red line (dB)").value).toBe("40"));
  const typing = top.value;
  top.blur();
  await waitFor(() => expect(top.value).toBe("90"));
  expect(typing).toBe("8");
});

test("tracer: a box you only go through sends nothing; fast typing sends the last words, and no letter comes back late", async () => {
  const { stand } = await at("opened", 2);
  const name = box("Name");
  name.focus();
  name.blur();
  expect(sent()).toEqual([]);
  let go = () => {};
  stand.hold = new Promise((done) => (go = done));
  stand.on("trace_set", ({ value }, s) => ({ values: { ...s.values, name: String(value) } }));
  name.focus();
  for (const text of ["G", "Ga", "Gat", "Gate"]) await type(name, text);
  stand.hold = null;
  go();
  await waitFor(() => expect(stand.state.values.name).toBe("Gate"));
  name.blur();
  await waitFor(() => expect(name.value).toBe("Gate"));
  expect(sent().map((s) => s[1].value)).toEqual(["G", "Gate"]);
});

test("tracer: the two boxes of Save from … to have one tooltip", async () => {
  await at("opened", 2);
  const [from, to] = [says(box("Save from (Hz)")), says(box("Save to (Hz)"))];
  expect([from, to]).toEqual(["Allowed: 20 to 20000 Hz", "Allowed: 20 to 20000 Hz"]);
});

test("tracer: Save from (Hz) has one tag, after the range, while both values are default, and a tag for each box once a value is custom", async () => {
  const { stand } = await at("opened", 2);
  const tags = () => [...side().querySelectorAll(".range .default-tag, .range .custom-tag")].map((t) => [t.textContent, says(t)]);
  const one = tags();
  const after = (side().querySelector(".range")?.lastElementChild as Element).querySelector(".default-tag") !== null;
  const t = stand.state.tags;
  stand.on("trace_set", () => ({ revert: true, tags: { ...t, fmin: { ...t.fmin, shown: true }, fmax: { yours: true, shown: true, tip: "Click to revert to default" } } }));
  await type(box("Save to (Hz)"), "15000");
  await waitFor(() => expect(tags()).toHaveLength(2));
  const how = "Save 20 Hz–20 kHz: audible range (covered by graph)";
  expect([one, after, tags()]).toEqual([[["default", how]], true, [["default", how], ["custom ↺", "Click to revert to default"]]]);
  await fireEvent.click(button("custom ↺"));
  await fireEvent.click(button("Revert to defaults"));
  await waitFor(() => expect(sent()).toHaveLength(3));
  expect(sent().slice(1)).toEqual([["trace_set", { what: "default", value: "fmax" }], ["trace_set", { what: "default", value: "all" }]]);
});

test("tracer: Color tolerance, Dashed or dotted line and Points per octave send your value, and each has its tag", async () => {
  const { stand, close } = await at("traced", 1);
  const slider = box("Color tolerance");
  const range = [slider.min, slider.max, slider.value, says(slider)];
  await fireEvent.input(slider, { target: { value: "90" } });
  await fireEvent.click(side().querySelector("[data-guide='trace-dashed']") as Element);
  await waitFor(() => expect(sent()).toHaveLength(2));
  const first = sent();
  const tags = [guide("trace-tag:tol")?.textContent, guide("trace-tag:dashed")?.textContent];
  close();
  void stand;
  await at("traced", 2);
  await choose("Points per octave", "24");
  await waitFor(() => expect(sent()).toHaveLength(3));
  expect([range, first, tags, guide("trace-tag:ppo")?.textContent, sent()[2]]).toEqual([
    ["8", "128", "45", "Higher = matches noisier or softer curve edges"],
    [["trace_set", { what: "tol", value: 90 }], ["trace_set", { what: "dashed", value: false }]],
    ["default", "default"],
    "default",
    ["trace_set", { what: "ppo", value: 24 }],
  ]);
});

test("tracer: Color tolerance's handle follows the pointer while Rust answers late, and ends at the tracer's value", async () => {
  const { stand } = await at("traced", 1);
  const slider = box("Color tolerance") as HTMLInputElement;
  let go = () => {};
  stand.hold = new Promise((done) => (go = done));
  stand.on("trace_set", ({ value }, s) => ({ values: { ...s.values, tol: Math.min(Number(value), 100) } }));
  const seen = [];
  for (const value of ["60", "70", "80", "70", "120"]) {
    await type(slider, value);
    // (a step joined to the one that waits is answered at once: a whole turn of the page for it)
    await new Promise((r) => setTimeout(r));
    seen.push([slider.value, slider.style.getPropertyValue("--v")]);
  }
  stand.hold = null;
  go();
  await waitFor(() => expect(slider.value).toBe("100"));
  const part = (v: number) => [String(v), `${((v - 8) / 120) * 100}%`];
  expect([seen, sent().map((s) => s[1].value)]).toEqual([[60, 70, 80, 70, 120].map(part), [60, 120]]);
});

test("tracer: the traced colour's swatch has its words before it (“Traced color”), both shown only with a traced curve", async () => {
  const first = await at("opened", 1);
  const none = guide("trace-colour");
  first.close();
  await at("traced", 1);
  const swatch = guide("trace-colour")?.querySelector<HTMLElement>(".swatch");
  expect([none, guide("trace-colour")?.textContent?.trim(), swatch?.style.background]).toEqual([null, "Traced color", "rgb(232, 116, 59)"]);
});

const TWO = { curves: [STATES.traced.curves[0], { name: "R", count: "empty", colour: null, traced: false, target: false }], traces: [STATES.traced.traces?.[0] ?? [], []] };

test("review: the tracer: a curve's name box is selected without rebuilding the rows; values it sets show", async () => {
  const { stand } = await at("traced", 1, TWO);
  stand.on("trace_curve", ({ action, index, name }, s) =>
    action === "rename" ? { curves: s.curves.map((c, i) => (i === index ? { ...c, name: String(name) } : c)) } : { cur: Number(index) },
  );
  const rows = [...side().querySelectorAll(".c-row")];
  const second = box("Curve 2's name");
  second.focus();
  await waitFor(() => expect(rows[1].classList.contains("selected")).toBe(true));
  await type(second, "Right");
  await waitFor(() => expect(stand.state.curves[1].name).toBe("Right"));
  second.blur();
  expect([[...side().querySelectorAll(".c-row")].every((r, i) => r === rows[i]), rows[0].classList.contains("selected"), second.value, second.maxLength]).toEqual([true, false, "Right", 12]);
  expect(sent()).toEqual([
    ["trace_curve", { action: "select", index: 1, typing: true }],
    ["trace_curve", { action: "rename", index: 1, name: "Right" }],
  ]);
});

const named = (name: string) => ({ ...STATES.traced.curves[0], name });
/** Rust's trace_curve and Undo, as far as the rows show them. */
function curves(stand: Awaited<ReturnType<typeof at>>["stand"]) {
  const before: TraceState["curves"][] = [];
  stand.on("trace_curve", ({ action, index, name }, s) => {
    if (action === "select") return { cur: Number(index) };
    if (action === "rename") return { curves: s.curves.map((c, i) => (i === index ? { ...c, name: String(name) } : c)) };
    before.push(s.curves);
    if (action === "add") return { curves: [...s.curves, named("R2")], cur: s.curves.length };
    return { curves: s.curves.filter((_, i) => i !== index), cur: 0 };
  });
  stand.on("trace_edit", ({ action }, s) => {
    if (action !== "undo") return void before.push(s.curves);
    return { curves: before.pop() ?? s.curves };
  });
}
const rowNames = () => [...side().querySelectorAll<HTMLInputElement>(".c-row input")].map((b) => b.value);

test("tracer: after a name is typed, each row shows its own curve's name when a curve is removed or added, or Undo brings curves back; the picture gets the keys, so more letters rename no other curve", async () => {
  const { stand, close } = await at("traced", 1, { curves: ["L", "R", "L2"].map(named), undo: true });
  curves(stand);
  const seen: unknown[] = [];
  const step = async (press: string, names: string[]) => {
    await fireEvent.click(button(press));
    await waitFor(() => expect(stand.state.curves.map((c) => c.name)).toEqual(names));
    await waitFor(() => expect(rowNames()).toEqual(names));
    seen.push(document.activeElement?.className.includes("stage"));
  };
  const typeName = async (n: number, name: string) => {
    box(`Curve ${n}'s name`).focus();
    await type(box(`Curve ${n}'s name`), name);
    await waitFor(() => expect(stand.state.curves[n - 1].name).toBe(name));
  };
  await typeName(2, "Right");
  await step("Remove curve L", ["Right", "L2"]);
  await step("Undo (Ctrl+Z)", ["L", "Right", "L2"]);
  await typeName(2, "Mine");
  await step("Remove curve Mine", ["L", "L2"]);
  await typeName(2, "Last");
  await step("Remove curve Last", ["L"]);
  await typeName(1, "Left");
  await step("Add a curve", ["Left", "R2"]);
  expect(seen).toEqual(Array(5).fill(true));
  close();
});

test("tracer: a name typed after Smooth goes back with Undo: its box shows the curve's name again, also while it has the focus", async () => {
  const { stand } = await at("traced", 1, { curves: ["L", "R"].map(named), undo: true });
  curves(stand);
  await fireEvent.click(button("Smooth"));
  const second = box("Curve 2's name");
  second.focus();
  await type(second, "Right ");
  await waitFor(() => expect(stand.state.curves[1].name).toBe("Right "));
  const typed = second.value;
  await fireEvent.click(button("Undo (Ctrl+Z)"));
  await waitFor(() => expect(second.value).toBe("R"));
  expect([typed, document.activeElement === second]).toEqual(["Right ", true]);
});

test("tracer: each curve's dot and ✕ are named with the curve's name for a screen reader (“Select curve L”, “Remove curve L”), again when it's renamed; with no name, its number", async () => {
  const { stand } = await at("traced", 1, TWO);
  const names = () => [...side().querySelectorAll(".c-row button")].map((b) => [b.getAttribute("aria-label"), says(b)]);
  const first = names();
  stand.on("trace_curve", (_, s) => ({ curves: [{ ...s.curves[0], name: "" }, { ...s.curves[1], name: "Right" }] }));
  await fireEvent.click(button("Select curve R"));
  await waitFor(() => button("Select curve Right"));
  await fireEvent.click(button("Remove curve Right"));
  const [pick, x] = ["Select this curve for tracing", "Remove curve"];
  expect([first, names().map((n) => n[0]), sent()]).toEqual([
    [["Select curve L", pick], ["Remove curve L", x], ["Select curve R", pick], ["Remove curve R", x]],
    ["Select curve 1", "Remove curve 1", "Select curve Right", "Remove curve Right"],
    [["trace_curve", { action: "select", index: 1 }], ["trace_curve", { action: "remove", index: 1 }]],
  ]);
});

test("tracer: no tooltip on Click curve, Draw, Erase and Revert to defaults; the tooltips of the others in the owner's words", async () => {
  const { close } = await at("traced", 1);
  const tips = (names: string[]) => names.map((n) => says(button(n)));
  const none = tips(["Click curve", "Draw", "Erase", "Revert to defaults", "Add a curve"]);
  const trace = tips(["Move", "Trace automatically", "Smooth", "Clear"]);
  close();
  await at("opened", 0);
  const every = side().querySelector("[data-guide='trace-every']")?.closest("label") as Element;
  expect([none, trace, tips(["Find axes again", "Read labels"]), says(every)]).toEqual([
    Array(5).fill(null),
    ["Pan image: drag, Space+drag, or right-drag (H)", "Auto-detect and trace a curve; click again for the next one (A)", "Smooth the selected curve (S)", "Clear the selected curve (Delete)"],
    ["Move the red and blue lines to the grid again", "Fill the 4 values from the axis labels"],
    "For axes with uneven spacing",
  ]);
});

test("tracer: symbols beside the main actions' words (Trace automatically, Add a curve, the add button, Save .txt), Undo and Redo as symbols alone, named for a screen reader; Smooth and Clear with none", async () => {
  const { close } = await at("traced", 1);
  const look = (names: string[]) => names.map((n) => [Boolean(button(n).querySelector("svg")), button(n).textContent?.trim()]);
  const trace = look(["Trace automatically", "Add a curve", "Undo (Ctrl+Z)", "Redo (Ctrl+Shift+Z)", "Smooth", "Clear"]);
  close();
  await at("traced", 2);
  expect([trace, look(["Add as measurement", "Save .txt"])]).toEqual([
    [[true, "Trace automatically"], [true, "Add a curve"], [true, ""], [true, ""], [false, "Smooth"], [false, "Clear"]],
    [[true, "Add as measurement"], [true, "Save .txt"]],
  ]);
});

test("tracer: a note with nothing to say takes no room (no empty row at a card's foot)", async () => {
  const seen = [];
  for (const [tab, name] of [[0, "trace-axis-note"], [1, "trace-curves-note"], [2, "trace-note"]] as const) {
    const first = await at("opened", tab, { axis_note: "", curves_note: "", ...saving({ note: "" }) });
    const none = guide(name);
    first.close();
    const { close } = await at("opened", tab, { axis_note: "Words", curves_note: "Words", ...saving({ note: "Words" }) });
    seen.push([none, guide(name)?.textContent]);
    close();
  }
  expect(seen).toEqual(Array(3).fill([null, "Words"]));
});

test("tracer: the tools, Smooth, Undo, Redo, Clear, Trace automatically and Add a curve are each a step of Rust's", async () => {
  await at("traced", 1, { redo: true });
  for (const name of ["Trace automatically", "Draw", "Smooth", "Undo (Ctrl+Z)", "Redo (Ctrl+Shift+Z)", "Clear", "Add a curve"]) await fireEvent.click(button(name));
  await waitFor(() => expect(sent()).toHaveLength(7));
  expect(sent()).toEqual([
    ["trace_auto", {}],
    ["trace_tool", { tool: "draw" }],
    ["trace_edit", { action: "smooth" }],
    ["trace_edit", { action: "undo" }],
    ["trace_edit", { action: "redo" }],
    ["trace_edit", { action: "clear" }],
    ["trace_curve", { action: "add" }],
  ]);
});

test("tracer: “Target of the graph” (its label and its list) shows only for the 2 types with a difference from a target, between “The graph shows” and the buttons", async () => {
  const { stand } = await at("traced", 2);
  const labels = () => [...side().querySelectorAll(".t-form > .ink2")].map((l) => l.textContent);
  const usual = [labels(), Boolean(side().querySelector("[aria-label='Target of the graph']"))];
  stand.on("trace_set", () => saving({ shows: "difference", from_target: true }));
  await choose("The graph shows", "A measurement as the difference from a target");
  await waitFor(() => box("Target of the graph"));
  const rows = ["Name", "Points per octave", "The graph shows"];
  expect([usual, labels(), sent()]).toEqual([
    [[...rows, "Save from (Hz)"], false],
    [...rows, "Target of the graph", "Save from (Hz)"],
    [["trace_set", { what: "shows", value: "difference" }]],
  ]);
});

test("tracer: each control of 3 Save has a name for a screen reader, and F1 has an entry for each of the two lists", async () => {
  await at("traced", 2, saving({ from_target: true }));
  const names = ["Name", "Points per octave", "The graph shows", "Target of the graph", "Save from (Hz)", "Save to (Hz)"];
  const keys = ["The graph shows", "Target of the graph"].map((n) => helpKeyOf(box(n)));
  expect([names.map((n) => Boolean(box(n))), keys, keys.map((k) => helpOf(k as string).name !== "")]).toEqual([Array(6).fill(true), ["#tr-shows", "#tr-comp"], [true, true]]);
});

test("tracer: “Target of the graph” shows the gray placeholder “Select target…” with no target selected, and its list has only the targets of the app (no row without a target)", async () => {
  const { stand } = await at("traced", 2, saving({ from_target: true }));
  const list = box("Target of the graph");
  const gray = [chosen("Target of the graph"), list.classList.contains("placeholder")];
  await fireEvent.click(list);
  const rows = [...document.querySelectorAll("[role='option']")].map((o) => o.textContent?.trim());
  const [target] = STATES.traced.save.targets;
  stand.on("trace_set", ({ value }) => saving({ from_target: true, comp: String(value) }));
  await fireEvent.click(document.querySelector("[role='option']") as Element);
  await waitFor(() => expect(list.classList.contains("placeholder")).toBe(false));
  expect([gray, rows, chosen("Target of the graph"), sent()]).toEqual([["Select target…", true], [target.words], target.words, [["trace_set", { what: "comp", value: target.key }]]]);
});

test("tracer: a target selected replaces the placeholder; a picture from a website selects no target again (the placeholder shows)", async () => {
  const [target] = STATES.traced.save.targets;
  const { stand } = await at("traced", 2, saving({ from_target: true, comp: target.key }));
  const seen = chosen("Target of the graph");
  stand.change(saving({ from_target: true, comp: null }));
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(chosen("Target of the graph")).toBe("Select target…"));
  expect(seen).toBe(target.words);
});

test("tracer: Make an EQ shows the same targets again while “Target of the graph” is open: the list stays open with the row that the arrow keys marked", async () => {
  const targets = ["a", "b", "c"].map((k) => ({ key: k, words: `Target ${k}` }));
  const { stand } = await at("traced", 2, saving({ from_target: true, targets }));
  await fireEvent.click(box("Target of the graph"));
  const list = await waitFor(() => document.querySelector("[role='listbox']") as HTMLElement);
  for (let i = 0; i < 2; i++) await fireEvent.keyDown(list, { key: "ArrowDown" });
  const marked = () => document.querySelector("[role='option'].active")?.textContent?.trim();
  const before = marked();
  stand.change({ ...saving({ from_target: true, targets: targets.map((t) => ({ ...t })) }), status: "Again" });
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(document.querySelector(".side > .status")?.textContent).toBe("Again"));
  expect([before, marked()]).toEqual(["Target b", "Target b"]);
});

test("tracer: Target of the graph is off with no target in the app, and says where to add one", async () => {
  await at("traced", 2, saving({ from_target: true, targets: [], no_target: "No targets" }));
  const list = box("Target of the graph");
  expect([list.getAttribute("aria-disabled"), chosen("Target of the graph")]).toEqual(["true", "No targets"]);
});

test("tracer: the add button has the words of what the graph shows, the accent and a line that says what it does (read with it)", async () => {
  await at("traced", 2, saving({ add: "Add as target", what: "Saves the curve as a target" }));
  const add = button("Add as target");
  const line = document.getElementById(add.getAttribute("aria-describedby") ?? "");
  await fireEvent.click(add);
  await waitFor(() => expect(sent()).toHaveLength(1));
  expect([add.classList.contains("accent"), button("Save .txt").classList.contains("accent"), line?.textContent, sent()]).toEqual([true, false, "Saves the curve as a target", [["trace_add", {}]]]);
});

const files = (names: string[]) => ({ says: { files: { names, start: "C:\\Users\\you\\Downloads" } } });

test("tracer: Save .txt of one curve asks where, in Downloads with its name; cancelled, nothing is saved", async () => {
  const { stand } = await at("traced", 2);
  stand.on("trace_save_txt", ({ path }) => (path ? {} : files(["Sample IEM.txt"])));
  await fireEvent.click(button("Save .txt"));
  await waitFor(() => expect(dialogs.asked).toEqual([["save", "Save the traced curve"]]));
  await waitFor(() => expect(sent()).toEqual([["trace_save_txt", {}]]));
  dialogs.answer("save", "D:\\Curves\\Gate.txt");
  await fireEvent.click(button("Save .txt"));
  await waitFor(() => expect(sent()).toHaveLength(3));
  expect(sent()[2]).toEqual(["trace_save_txt", { path: "D:\\Curves\\Gate.txt" }]);
});

test("tracer: Save .txt of more curves asks for a folder, then whether to replace the files that are there (No is the safe default)", async () => {
  const { stand } = await at("traced", 2);
  dialogs.answer("folder", "D:\\Curves");
  const ask = { title: "Save .txt", words: "These files already exist in this folder: Gate L.txt. Replace them?" };
  stand.on("trace_save_txt", ({ folder, replace }) => (replace ? {} : folder ? { says: { ask } } : files(["Gate L.txt", "Gate R.txt"])));
  const question = async (answer: string) => {
    await fireEvent.click(button("Save .txt"));
    await waitFor(() => button(answer));
    const words = document.querySelector("dialog[open]")?.textContent;
    const safe = document.activeElement?.textContent;
    await fireEvent.click(button(answer));
    return [words?.includes(ask.words), safe];
  };
  const no = await question("No");
  const after = sent().length;
  const yes = await question("Yes");
  await waitFor(() => expect(sent()).toHaveLength(5));
  expect([no, after, yes, sent().slice(2), dialogs.asked[0]]).toEqual([
    [true, "No"],
    2,
    [true, "No"],
    [["trace_save_txt", {}], ["trace_save_txt", { folder: "D:\\Curves" }], ["trace_save_txt", { folder: "D:\\Curves", replace: true }]],
    ["folder", "A folder for the traced curves"],
  ]);
});

test("tracer: Add the target line as target shows only with a website's target line beside a curve, and asks its name (the line's own name first); an empty name or Cancel adds nothing", async () => {
  const first = await at("traced", 2);
  const none = guide("trace-target-line");
  first.close();
  await at("website", 2);
  const asks = async (name: string | null, press: string) => {
    await fireEvent.click(button("Add the target line as target"));
    const dialog = await waitFor(() => document.querySelector("dialog[open]") as HTMLElement);
    const input = dialog.querySelector("input") as HTMLInputElement;
    const seen = [dialog.getAttribute("aria-label"), input.getAttribute("aria-label"), input.value];
    if (name !== null) await fireEvent.input(input, { target: { value: name } });
    await fireEvent.click([...dialog.querySelectorAll("button")].find((b) => b.textContent === press) as Element);
    await waitFor(() => expect(document.querySelector("dialog[open]")).toBeNull());
    return seen;
  };
  const words = await asks(null, "Cancel");
  await asks("  ", "Add");
  const nothing = sent();
  await asks(" My target ", "Add");
  await waitFor(() => expect(sent()).toHaveLength(1));
  expect([none, words, nothing, sent()]).toEqual([
    null,
    ["Add the target line as target", "Name of the target", "Target from Truthear Gate (Hangout 5128)"],
    [],
    [["trace_add", { line: "My target" }]],
  ]);
});

test("website flow: all checks OK, 3 Save shows with the read's note; a check that failed shows its step with the reason in the status line, 1 Axes' in its note too", async () => {
  const first = await open(STATES.website);
  const ok = [document.querySelector("[role='tab'][aria-selected='true']")?.textContent, guide("trace-note")?.textContent, document.querySelector(".side > .status")?.textContent];
  first.close();
  const why = "Couldn't auto-trace this image. No graph grid found.\nFix this step, then go to 3 Save.";
  await open({ ...STATES.website, tab: 0, status: why, axis_note: why });
  expect(ok).toEqual(["3Save", STATES.website.save.note, ""]);
  const line = () => document.querySelector(".side > .status") as HTMLElement;
  expect([guide("trace-axis-note")?.textContent, line().textContent]).toEqual([why, why]);
});

test("tracer: the reason of a failed read shows once: the status line leaves it to 1 Axes' note, and only a screen reader still hears it there; it shows on the other steps, and other words on 1 Axes too", async () => {
  const why = "Couldn't auto-trace this image. No graph grid found.\nFix this step, then go to 3 Save.";
  const { stand } = await open({ ...STATES.website, tab: 0, status: why, axis_note: why });
  const line = () => document.querySelector(".side > .status") as HTMLElement;
  const seen = async (change: Partial<TraceState>) => {
    stand.change(change);
    window.dispatchEvent(new Event("focus"));
    await waitFor(() => expect(document.querySelector("[role='tab'][aria-selected='true'] i")?.textContent).toBe(String((change.tab ?? 0) + 1)));
    await waitFor(() => expect(line().textContent).toBe(stand.state.status));
    return line().classList.contains("said-above");
  };
  expect([line().classList.contains("said-above"), line().role]).toEqual([true, "status"]);
  expect([await seen({ tab: 1 }), await seen({ tab: 2 }), await seen({ tab: 0 }), await seen({ tab: 0, status: "Adjusted to 194 dB" }), await seen({ tab: 0, status: "", axis_note: "" })]).toEqual([false, false, true, false, false]);
});

/** Save from and to as Rust keeps them: typed, then put back by a tag's click or Revert to defaults. */
async function saveRange() {
  const page = await at("opened", 2);
  const first = page.stand.state;
  const mine = { yours: true, shown: true, tip: "Click to revert to default" };
  page.stand.on("trace_set", ({ what, value }, s) => {
    if (value === "abc") return { says: { bad: "Enter a number" } };
    if (what === "default") {
      const keys = value === "all" ? (["fmin", "fmax"] as const) : [value as "fmin" | "fmax"];
      const back = <T extends object>(now: T, was: T) => ({ ...now, ...Object.fromEntries(keys.map((k) => [k, was[k as keyof T]])) });
      return { values: back(s.values, first.values), tags: back(s.tags, first.tags), revert: value !== "all" };
    }
    return { values: { ...s.values, [what]: String(value) }, tags: { ...s.tags, [what]: mine }, revert: true };
  });
  const [from, to] = [box("Save from (Hz)"), box("Save to (Hz)")];
  return { ...page, from, to, was: [from.value, to.value] };
}

for (const press of ["custom ↺", "Revert to defaults"]) {
  test(`tracer: a click on “${press}” wins over what you typed: the box shows the default at once, though it keeps the focus, and nothing typed is sent when you leave it`, async () => {
    const { from, was } = await saveRange();
    from.focus();
    await type(from, "300");
    await waitFor(() => expect(sent()).toHaveLength(1));
    await waitFor(() => expect(button("Revert to defaults").disabled).toBe(false));
    await fireEvent.click(button(press));
    await waitFor(() => expect(sent()).toHaveLength(2));
    await waitFor(() => expect(from.value).toBe(was[0]));
    const focus = document.activeElement === from;
    from.blur();
    await new Promise((r) => setTimeout(r));
    expect([focus, from.value, sent().slice(1)]).toEqual([true, was[0], [["trace_set", { what: "default", value: press === "custom ↺" ? "fmin" : "all" }]]]);
  });
}

test("tracer: Revert to defaults wins while Rust still answers what you typed, also with Enter pressed, and takes a word that isn't used and its red line with it; you can type again at once", async () => {
  const { stand, from, to, was } = await saveRange();
  await type(to, "9000");
  await waitFor(() => expect(button("Revert to defaults").disabled).toBe(false));
  let go = () => {};
  stand.hold = new Promise((done) => (go = done));
  from.focus();
  await type(from, "abc");
  await fireEvent.keyDown(from, { key: "Enter" });
  await fireEvent.click(button("Revert to defaults"));
  stand.hold = null;
  go();
  await waitFor(() => expect(sent().at(-1)).toEqual(["trace_set", { what: "default", value: "all" }]));
  await waitFor(() => expect([from.value, to.value]).toEqual(was));
  await new Promise((r) => setTimeout(r));
  const after = [from.classList.contains("bad"), sent().length];
  await type(from, "250");
  await waitFor(() => expect(stand.state.values.fmin).toBe("250"));
  expect([after, from.value]).toEqual([[false, 3], "250"]);
});

test("tracer: a click on one box's “custom ↺” leaves what you typed in the other", async () => {
  const { from, to, was } = await saveRange();
  await type(from, "300");
  await waitFor(() => expect(sent()).toHaveLength(1));
  await waitFor(() => expect(button("custom ↺")).toBeTruthy());
  await type(to, "abc");
  await waitFor(() => expect(to.classList.contains("bad")).toBe(true));
  await fireEvent.click(button("custom ↺"));
  await waitFor(() => expect(from.value).toBe(was[0]));
  expect([to.value, to.classList.contains("bad")]).toEqual(["abc", true]);
});

test("website flow: the tracer's top row and the note of 3 Save show the entry's words as plain text", async () => {
  const note = "Traced graph for “<b>Gate</b> <img src=x>” from “<i>a site</i>”.";
  await at("website", 2, { name: "<b>Gate</b>", save: { ...STATES.website.save, note } });
  expect([guide("trace-note")?.textContent, guide("trace-note")?.children.length, document.querySelector("h1")?.textContent?.trim()]).toEqual([note, 0, "<b>Gate</b>"]);
});

test("website flow: a website's picture shows in a tracer that is open behind another window, and none of your steps waits for it", async () => {
  const { stand } = await open();
  await emit("wait", { got: "picture", from: "find", name: "Truthear Gate" });
  await fireEvent.click(document.querySelectorAll("[role='tab']")[2]);
  await waitFor(() => expect(sent()).toHaveLength(1));
  stand.change({ ...STATES.website });
  await waitFor(() => expect(document.querySelector("h1")?.ariaLabel).toBe("Truthear Gate (Hangout 5128)"));
});

test("tracer: a number too large for any scale, left, shows the limit too", async () => {
  const { stand } = await at("opened", 0);
  stand.on("trace_set", ({ left }, s) =>
    left ? { values: { ...s.values, d1: "194" }, status: "Adjusted to 194 dB" } : { says: { bad: "Allowed: -194 to 194 dB" } },
  );
  const top = box("Top red line (dB)");
  top.focus();
  await type(top, "1e999");
  await waitFor(() => expect(top.classList.contains("bad")).toBe(true));
  top.blur();
  await waitFor(() => expect([top.value, top.classList.contains("bad")]).toEqual(["194", false]));
});

test("tracer: a box you typed in is left as its step goes: its value goes to its limit", async () => {
  const { stand } = await at("opened", 0);
  await type(box("Right blue line (Hz)"), "999999");
  await waitFor(() => expect(sent()).toHaveLength(1));
  stand.change({ tab: 1 });
  window.dispatchEvent(new Event("focus"));
  await waitFor(() => expect(sent()).toHaveLength(2));
  expect(sent()[1]).toEqual(["trace_set", { what: "f2", value: "999999", left: true }]);
});
