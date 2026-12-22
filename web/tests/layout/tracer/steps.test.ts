// The tracer's three steps as Edge lays them out: what fits in the 340 px side at the window's usual and smallest
// size, the chosen curve's row, and the real Tab. Ported from tests\tracer\test_trace_look.py, test_trace_save_row.py,
// test_trace_graph_type.py, test_trace_tab_keys.py, test_trace_target_save.py, test_trace_steep_end.py and
// tests\eq_screen\test_picture_wait.py. Renamed where demo J's look or today's page changed what they check:
//   the chosen curve's row has its quiet fill (the demo has no bar beside it);
//   Revert to defaults is under each step;
//   Tab goes on from the side to the top row in the page's order (Remove image, Open image…, Guide);
//   a dialog's buttons are in the order in which they show (Cancel, Add);
//   “A measurement as the difference from a target” is whole in its open list and in its tooltip (365 px, the side
//   has 340).

import { afterEach, expect, test, vi } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import type { TraceState } from "../../../src/lib/api/types/TraceState.gen";
import { standInOff } from "../../../src/lib/api/mock";
import { bubbleWords, closeBubble } from "../../../src/lib/ui/bubbles.svelte";
import { STATES } from "../../tracer/stand";
import { computed, nextFrame } from "../drawn";
import { SMALL, USUAL, open, rect, tenth } from "./open";

afterEach(async () => {
  vi.restoreAllMocks();
  closeBubble("tell");
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

type Opened = Awaited<ReturnType<typeof open>>;

/** What of the step shows cut, goes past the side, or is squeezed: each with its words. */
function wrong(w: Opened): string[] {
  const area = rect(w.q(".side"));
  const scrolls = w.q(".step").closest<HTMLElement>(".scroll-area") as HTMLElement;
  // (the step has the tabs' width; ScrollArea's own padding makes it 2 px more)
  const right = rect(w.q(".tabs")).right + 2.5;
  const bad = [...w.host.querySelectorAll<HTMLElement>(".step *, .side > .status")].flatMap((el) => {
    const r = rect(el);
    if (!r.width || el.closest(".combo, svg")) return [];
    const words = `${el.tagName.toLowerCase()} “${(el.ariaLabel ?? el.textContent ?? "").trim().slice(0, 60)}”`;
    if (r.right > right || r.left < area.left - 0.5) return [`${words} goes to ${Math.round(r.right)} of ${Math.round(right)}`];
    if (el instanceof HTMLInputElement) return [];
    if (el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1) return [`${words} is ${el.scrollWidth} in ${el.clientWidth}`];
    return el.clientHeight > 0 && el.scrollHeight > el.clientHeight + 2 && getComputedStyle(el).display !== "inline" ? [`${words} is ${el.scrollHeight} high in ${el.clientHeight}`] : [];
  });
  return scrolls.scrollWidth > scrolls.clientWidth ? [...bad, `the side scrolls sideways: ${scrolls.scrollWidth} in ${scrolls.clientWidth}`] : bad;
}

const custom = { yours: true, shown: true, tip: "Click to revert to default" };
const allCustom = Object.fromEntries(Object.entries(STATES.traced.tags).map(([k]) => [k, custom])) as unknown as TraceState["tags"];
const curve = STATES.traced.curves[0];
const four = [curve, { ...curve, name: "R", count: "1812 px" }, { ...curve, name: "Long name 12" }, { ...curve, name: "", count: "empty" }];
const save = (more: Partial<TraceState["save"]>) => ({ save: { ...STATES.traced.save, ...more } });
const everySize = async (states: Record<string, TraceState>, look: (w: Opened, size: number[]) => unknown) => {
  const seen: Record<string, unknown> = {};
  for (const [name, state] of Object.entries(states)) {
    for (const [how, size] of [["usual", USUAL], ["smallest", SMALL]] as const) {
      const w = await open(tenth(state), size);
      seen[`${name}, ${how}`] = look(w, size);
      w.host.remove();
    }
  }
  return seen;
};
const each = (states: Record<string, unknown>, value: unknown) => Object.fromEntries(Object.keys(states).flatMap((n) => [[`${n}, usual`, value], [`${n}, smallest`, value]]));

const long = (name: string) => ({ ...STATES.website, name, values: { ...STATES.website.values, name }, save: { ...STATES.website.save, note: STATES.website.save.note.replace("Truthear Gate", `${name.slice(0, 80).trimEnd()}…`) } });

test("tracer: nothing is cut or squeezed at demo J's sizes (symbols beside the words): every button, tick box and label as wide as its words, the settings' side within its room, the colour tolerance slider at least 90 px; at the usual size and the window's smallest", async () => {
  const states = {
    axes: { ...STATES.opened, tab: 0, axis_note: "Can't read the axis labels on this image. Type the values of the 2 red lines (dB) and the 2 blue lines (Hz)." },
    trace: STATES.traced,
    "trace, four curves, all custom": { ...STATES.traced, curves: four, traces: four.map(() => STATES.traced.traces?.[0] ?? []), tags: allCustom, curves_note: "Saved as one measurement: one file per curve, named after each curve (e.g. L, R)" },
    save: { ...STATES.traced, tab: 2 },
    "save, a difference, all custom": { ...STATES.traced, tab: 2, tags: allCustom, ...save({ shows: "difference", from_target: true, what: "Adds the selected target to the curve and saves it as a measurement" }) },
    website: { ...STATES.website, tab: 2 },
  } satisfies Record<string, TraceState>;
  const sliders: number[] = [];
  const seen = await everySize(states, (w) => {
    const slider = w.guide("trace-tol");
    if (slider) sliders.push(rect(slider).width);
    return wrong(w);
  });
  expect(seen).toEqual(each(states, []));
  expect(Math.min(...sliders)).toBeGreaterThanOrEqual(90);
});

test("tracer: “A measurement as the difference from a target” is whole in its open list, and in its tooltip while its box cuts it", async () => {
  const words = "A measurement as the difference from a target";
  const w = await open(tenth({ ...STATES.traced, tab: 2 }, save({ shows: "difference", from_target: true })), SMALL);
  const box = w.guide("trace-shows");
  const tip = box.getAttribute("aria-description");
  await userEvent.click(box);
  for (let i = 0; i < 50 && !document.querySelector("[role='option']"); i++) await nextFrame();
  await nextFrame();
  const row = [...document.querySelectorAll<HTMLElement>("[role='option']")].find((o) => o.textContent?.trim() === words) as HTMLElement;
  const r = rect(row);
  expect([tip?.split("\n").at(-1), row.scrollWidth <= row.clientWidth, r.left >= 0 && r.right <= SMALL[0]]).toEqual([words, true, true]);
  await userEvent.keyboard("{Escape}");
});

test("tracer: the boxes of Save from (Hz) show their whole values (20, 20000) at the usual and the smallest size of the window (there, the side has its scroll bar)", async () => {
  const states = { usual: { ...STATES.traced, tab: 2 }, custom: { ...STATES.traced, tab: 2, tags: allCustom } } satisfies Record<string, TraceState>;
  const seen = await everySize(states, (w) => ["trace-fmin", "trace-fmax"].map((n) => w.guide(n) as unknown as HTMLInputElement).map((b) => [b.value, b.scrollWidth <= b.clientWidth]));
  expect(seen).toEqual(each(states, [["20", true], ["20000", true]]));
});

test("tracer: no control of 3 Save goes past the side's right edge, at the usual and the smallest size", async () => {
  const states = { usual: { ...STATES.website, tab: 2 }, custom: { ...STATES.website, tab: 2, tags: allCustom } } satisfies Record<string, TraceState>;
  const past = (w: Opened) => [...w.host.querySelectorAll(".step button, .step input, .step .combo")].filter((e) => rect(e).right > rect(w.q(".tabs")).right + 2.5).length;
  expect(await everySize(states, past)).toEqual(each(states, 0));
});

test("tracer: the reason of a failed read is seen once on 1 Axes, and the side's room is not kept for it at the bottom", async () => {
  const why = "Couldn't auto-trace this image. No graph grid found.\nFix this step, then go to 3 Save.";
  const seen = [];
  for (const tab of [0, 1] as const) {
    const w = await open({ ...STATES.website, tab, status: why, axis_note: why });
    const line = rect(w.q(".side > .status"));
    seen.push([line.width > 1 && line.height > 1, rect(w.q(".steps")).bottom >= rect(w.q(".side")).bottom - 1]);
  }
  expect(seen).toEqual([[false, true], [true, false]]);
});

test("tracer: the content of 1 Axes starts and ends where the tabs do; Revert to defaults is under each step", async () => {
  const w = await open(tenth({ ...STATES.opened, tab: 0 }));
  const [tabs, grid] = [rect(w.q(".tabs")), rect(w.q(".step > *"))];
  const under = [];
  for (const tab of [0, 1, 2] as const) {
    w.stand.change({ tab });
    window.dispatchEvent(new Event("focus"));
    for (let i = 0; i < 50 && w.q("[role='tabpanel']").ariaLabel !== ["Axes", "Trace", "Save"][tab]; i++) await nextFrame();
    const revert = rect(w.guide("trace-defaults"));
    under.push([...w.host.querySelectorAll(".step button, .step input")].every((e) => e === w.guide("trace-defaults") || rect(e).bottom <= revert.top));
  }
  expect([Math.abs(grid.left - tabs.left) < 1, Math.abs(grid.right - tabs.right) < 2.5, under]).toEqual([true, true, [true, true, true]]);
});

test("tracer: the chosen curve's row is marked as a chosen list row (a quiet fill; in a contrast theme Windows' highlight, its words in the highlight's text colour)", async () => {
  const w = await open(tenth(STATES.traced, { curves: four }));
  const fills = () => [...w.host.querySelectorAll(".c-row")].map((r) => getComputedStyle(r).backgroundColor);
  const none = "rgba(0, 0, 0, 0)";
  const usual = [fills(), computed("var(--tint)")];
  await commands.forcedColors(true);
  await nextFrame();
  const row = w.q(".c-row.selected");
  const contrast = [getComputedStyle(row).backgroundColor === computed("Highlight"), ...[".px", ".x"].map((s) => getComputedStyle(row.querySelector(s) as Element).color === computed("HighlightText", "color"))];
  await commands.forcedColors(false);
  expect([usual[0], contrast]).toEqual([[usual[1], none, none, none], [true, true, true]]);
});

test("tracer: the chosen curve's dot and ✕, pointed at, show a fill of their own over the chosen row's, dark and light", async () => {
  const w = await open(tenth(STATES.traced));
  const seen = [];
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    for (const name of ["trace-pick:0", "trace-remove-curve:0"]) {
      await commands.pointerAway();
      await nextFrame();
      const rest = getComputedStyle(w.guide(name)).backgroundColor;
      await userEvent.hover(w.guide(name));
      await nextFrame();
      seen.push([rest, getComputedStyle(w.guide(name)).backgroundColor === computed("var(--field-hover)")]);
    }
  }
  expect(seen).toEqual(Array(4).fill(["rgba(0, 0, 0, 0)", true]));
});

test("tracer: a curve's name typed, then a real click on a ✕: the list shows the names that the tracer has, and the next letter typed renames no other curve", async () => {
  const seen = [];
  for (const [at, left] of [[0, ["Right", "L2"]], [1, ["L", "L2"]], [2, ["L", "Right"]]] as const) {
    const w = await open(tenth(STATES.traced, { curves: ["L", "R", "L2"].map((name) => ({ ...curve, name })) }));
    w.stand.on("trace_curve", ({ action, index, name }, s) => {
      if (action === "select") return { cur: Number(index) };
      if (action === "rename") return { curves: s.curves.map((c, i) => (i === index ? { ...c, name: String(name) } : c)) };
      return { curves: s.curves.filter((_, i) => i !== index), cur: 0 };
    });
    const shown = () => [...w.host.querySelectorAll<HTMLInputElement>(".c-row input")].map((b) => b.value);
    await userEvent.click(w.guide("trace-name:1"));
    await userEvent.keyboard("{End}ight");
    for (let i = 0; i < 50 && w.stand.state.curves[1].name !== "Right"; i++) await nextFrame();
    await userEvent.click(w.guide(`trace-remove-curve:${at}`));
    for (let i = 0; i < 50 && shown().length > 2; i++) await nextFrame();
    await nextFrame();
    await userEvent.keyboard("x");
    await nextFrame();
    seen.push([shown(), w.stand.state.curves.map((c) => c.name), left]);
    w.host.remove();
  }
  expect(seen.map((s) => s.slice(0, 2))).toEqual(seen.map(([, , left]) => [left, left]));
});

test("tracer: the pictures of 3 Save for each type (light and dark): the add button has the accent color, Save .txt has none", async () => {
  const seen = [];
  for (const { key, words } of STATES.traced.save.choices) {
    const w = await open(tenth({ ...STATES.traced, tab: 2 }, save({ shows: key, add: words.includes("target line") || key === "target" ? "Add as target" : "Add as measurement" })));
    for (const look of ["light", "dark"] as const) {
      await commands.colorScheme(look);
      await nextFrame();
      const accent = computed("var(--accent)");
      seen.push(["trace-add", "trace-save-txt"].map((n) => getComputedStyle(w.guide(n)).backgroundColor === accent));
    }
    w.host.remove();
  }
  expect(seen).toEqual(Array(8).fill([true, false]));
});

test("tracer: the note shows all of its words at the usual and the smallest size of the window (its height is the height that its words need)", async () => {
  const note = `${STATES.website.save.note} From 20 Hz to 41 Hz, a channel curve is below the grid. At 14.2 kHz, a channel curve goes below the grid. Traced to 13.9 kHz.`;
  const states = { website: { ...STATES.website, save: { ...STATES.website.save, note } } };
  const seen = await everySize(states, (w) => {
    const line = w.guide("trace-note");
    const scrolls = line.closest(".scroll-area") as HTMLElement;
    scrolls.scrollTop = scrolls.scrollHeight;
    line.scrollIntoView({ block: "nearest" });
    return [line.innerText === note, line.scrollHeight <= line.clientHeight + 1, rect(line).bottom <= rect(scrolls).bottom + 1];
  });
  expect(seen).toEqual(each(states, [true, true, true]));
});

test("tracer: the pictures (light and dark, the usual and the smallest size): Add as target has the accent color, Save .txt… has none, and the note shows all its lines", async () => {
  const note = "Traced target “Sample Target” from “Sample.Site”. Target traced from 20.5 Hz to 19.4 kHz\nVerify it against the image, then click Add as target.";
  const target = { ...STATES.website, curves: [{ ...curve, name: "Target", target: true }], save: { ...STATES.website.save, shows: "target", add: "Add as target", what: "Saves the curve as a target", target_line: null, note } } satisfies TraceState;
  const seen = [];
  for (const size of [USUAL, SMALL]) {
    const w = await open(tenth(target), size);
    for (const look of ["light", "dark"] as const) {
      await commands.colorScheme(look);
      await nextFrame();
      const accent = computed("var(--accent)");
      const line = w.guide("trace-note");
      line.scrollIntoView({ block: "nearest" });
      const scrolls = rect(line.closest(".scroll-area") as Element);
      const fills = ["trace-add", "trace-save-txt"].map((n) => [w.guide(n).textContent?.trim(), getComputedStyle(w.guide(n)).backgroundColor === accent]);
      seen.push([...fills, line.innerText === note && line.scrollHeight <= line.clientHeight + 1 && rect(line).top >= scrolls.top - 1 && rect(line).bottom <= scrolls.bottom + 1, wrong(w)]);
    }
    w.host.remove();
  }
  expect(seen).toEqual(Array(4).fill([["Add as target", true], ["Save .txt", false], true, []]));
});

test("website flow: after the automatic read, 3 Save's note has all the height that its words need in the turn in which it shows (with and without the target line's sentence)", async () => {
  const seen = [];
  for (const target of ["Target line", ""]) {
    const w = await open(tenth({ ...STATES.opened, tab: 0 }));
    w.stand.change({ ...STATES.website, width: 120, height: 72, traces: null, save: { ...STATES.website.save, target_line: target === "" ? null : STATES.website.save.target_line } } as never);
    window.dispatchEvent(new Event("focus"));
    for (let i = 0; i < 50 && !w.guide("trace-note"); i++) await nextFrame();
    const line = w.guide("trace-note");
    seen.push([line.innerText === STATES.website.save.note, line.scrollHeight <= line.clientHeight + 1]);
    w.host.remove();
  }
  expect(seen).toEqual([[true, true], [true, true]]);
});

test("website flow: a name of 500 characters (with no space, with spaces) on 3 Save: the side is as wide as with a usual name, no control goes past its right edge, at the usual and the smallest size of the window", async () => {
  const states = { usual: long("Truthear Gate"), "no space": long("W".repeat(500)), spaces: long("Some name ".repeat(50).trim()) };
  const seen = await everySize(states, (w) => [rect(w.q(".side")).width, wrong(w)]);
  expect(seen).toEqual(each(states, [340, []]));
});

test("website flow: the same after Save .txt and after Add as measurement (the note has the file's name): the side is as wide as with a usual name, no control goes past its right edge", async () => {
  const saved = (name: string, note: string) => ({ ...long(name), save: { ...long(name).save, note } });
  const [word, words] = ["W".repeat(120), "Some name ".repeat(12).trim()];
  const states = { file: saved(word, `Saved to ${word}.txt`), files: saved(words, `Saved to ${words} L.txt, ${words} R.txt`), added: saved(word, `“${word}” added to measurements`) };
  const seen = await everySize(states, (w) => [rect(w.q(".side")).width, wrong(w)]);
  expect(seen).toEqual(each(states, [340, []]));
});

test("tracer: on 1 Axes, 2 Trace and 3 Save, real Tab keys go to each text box, list and slider of the side, and to no other control of it, then to the top row", async () => {
  const seen = [];
  for (const tab of [0, 1, 2] as const) {
    const w = await open(tenth(STATES.traced, { tab, ...save({ from_target: true }) }));
    w.guide("trace-guide").focus();
    const names: (string | null | undefined)[] = [];
    for (let i = 0; i < 14; i++) {
      await userEvent.tab();
      const at = document.activeElement?.getAttribute("data-guide");
      if (at === "trace-guide") break;
      if (at) names.push(at);
    }
    seen.push(names.filter((n) => n !== "trace-remove" && n !== "trace-open"));
    w.host.remove();
  }
  expect(seen).toEqual([
    ["trace-d1", "trace-d2", "trace-f1", "trace-f2"],
    ["trace-name:0", "trace-tol"],
    ["trace-name", "trace-ppo", "trace-shows", "trace-comp", "trace-fmin", "trace-fmax"],
  ]);
});

test("tracer: Tab goes through 3 Save from its top to its end (Name, Points per octave, The graph shows, Target of the graph when it shows, the two boxes of Save from)", async () => {
  const seen = [];
  for (const from_target of [false, true]) {
    const w = await open(tenth(STATES.traced, { tab: 2, ...save({ from_target }) }));
    w.guide("trace-name").focus();
    const names = [];
    for (let i = 0; i < 6 && document.activeElement?.closest(".step"); i++) {
      names.push(document.activeElement.getAttribute("data-guide"));
      await userEvent.tab();
    }
    seen.push(names);
    w.host.remove();
  }
  expect(seen).toEqual([
    ["trace-name", "trace-ppo", "trace-shows", "trace-fmin", "trace-fmax"],
    ["trace-name", "trace-ppo", "trace-shows", "trace-comp", "trace-fmin", "trace-fmax"],
  ]);
});

test("tracer: a “do this first” of the add button and of Save .txt shows at the button", async () => {
  const w = await open(tenth({ ...STATES.opened, tab: 2 }), SMALL);
  const says = () => ({ says: { bubble: "Trace a curve first" } });
  w.stand.on("trace_add", says).on("trace_save_txt", says);
  const seen = [];
  for (const name of ["trace-add", "trace-save-txt"]) {
    await userEvent.click(w.guide(name));
    for (let i = 0; i < 50 && !bubbleWords("tell"); i++) await nextFrame();
    await nextFrame();
    const gap = rect(document.querySelector("[data-bubble]") as Element).top - rect(w.guide(name)).bottom;
    seen.push([bubbleWords("tell"), Math.abs(gap) < 30]);
    closeBubble("tell");
    await nextFrame();
  }
  expect(seen).toEqual(Array(2).fill(["Trace a curve first", true]));
});

test("website flow: the name box of Add the target line as target has a name for each control, and Tab goes from the box to the dialog's two buttons", async () => {
  const w = await open(tenth({ ...STATES.website, tab: 2 }));
  await userEvent.click(w.guide("trace-target-line"));
  for (let i = 0; i < 50 && !document.querySelector("dialog[open]"); i++) await nextFrame();
  await nextFrame();
  const at = () => document.activeElement?.getAttribute("aria-label") ?? document.activeElement?.textContent?.trim();
  const seen = [at()];
  for (let i = 0; i < 2; i++) {
    await userEvent.tab();
    seen.push(at());
  }
  await userEvent.keyboard("{Escape}");
  expect(seen).toEqual(["Name of the target", "Cancel", "Add"]);
});
