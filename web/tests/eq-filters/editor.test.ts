// The filters editor: its boxes, sliders and knobs, its tools, ✕ with Undo, and where the focus goes. Ported from
// tests\eq_screen\test_filter_editor.py, test_filter_editor_focus.py, test_run_and_result.py, test_features_page.py and
// test_help_tags.py (names kept). What only shows on the screen is in tests\layout\eq\filters-editor.test.ts.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import { helpOf } from "../../src/lib/help/data";
import { settled } from "../../src/lib/forms/turns";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { marksOf, numberText, scaleTop } from "../../src/screens/eq/filters/values";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { argsOf, count } from "../eq/fixture";
import { also, conventionProblems, redraws } from "../kit";
import { many, openFilters, peak, TEN, type Page } from "./fixture";

/** The Python tests' three filters: the second switched off. */
const THREE = [
  peak(105, 3.5, { type: "LSQ", q: 0.7 }),
  peak(1000, -2, { q: 1.4, enabled: false }),
  peak(8000, -1.5, { type: "HSQ", q: 0.7 }),
];
const three = () => openFilters(also, { filters: THREE });

beforeEach(() => {
  boxes.clear();
  closeBubble("say"); // (it is the program's, not the page's)
});

const freqs = (w: Page) => w.filters().map((f) => f.freq);
const columns = (w: Page) => w.c.querySelectorAll(".column").length;
const said = (words: string) => waitFor(() => expect(document.querySelector(".bubble")?.textContent).toContain(words));
const undo = async () => {
  await said("Undo");
  await fireEvent.click(document.querySelector(".bubble .undo")!);
  await tick();
};
const focused = () => (document.activeElement as HTMLElement | null)?.dataset.guide;
const key = async (el: HTMLElement, name: string) => {
  el.focus();
  await fireEvent.keyDown(el, { key: name });
  await tick();
};
const now = (el: HTMLElement) => Number(el.getAttribute("aria-valuenow"));
const bad = (el: HTMLElement) => el.classList.contains("bad");

// ---------------------------------------------------------------- the boxes

test("gain box: a filter's gain shows in its box with its sign and one decimal (“+3.5”)", async () => {
  const w = await three();
  expect([1, 2, 3].map((n) => w.value("gain", n))).toEqual(["+3.5", "-2.0", "-1.5"]);
});

test("gain box: typing “-3”, “3”, “+3.2” or “3,5” sets the filter's gain and moves its slider at once, and the box keeps the words being typed", async () => {
  const w = await three();
  const seen = [];
  for (const text of ["-3", "3", "+3.2", "3,5"]) {
    await w.type("gain", 1, text);
    seen.push([w.filters()[0].gain, now(w.at("slider", 1)), w.value("gain", 1), bad(w.at("gain", 1))]);
  }
  expect(seen).toEqual([
    [-3, -3, "-3", false],
    [3, 3, "3", false],
    [3.2, 3.2, "+3.2", false],
    [3.5, 3.5, "3,5", false],
  ]);
});

test("gain box: Enter (or the box left) shows the gain as usual (“+3.5”), and a gain inside the scale makes nothing again", async () => {
  const w = await three();
  const [column, { made }] = [w.at("gain", 1), w.editing];
  await w.type("gain", 1, "3,5");
  await w.enter("gain", 1);
  expect([w.filters()[0].gain, w.value("gain", 1), w.at("gain", 1) === column, w.editing.made]).toEqual([3.5, "+3.5", true, made]);
  await w.type("gain", 1, "2");
  w.at("gain", 1).blur();
  await waitFor(() => expect(w.value("gain", 1)).toBe("+2.0"));
});

test("gain box: the box shows the slider's gain while it is dragged or moved by a key, a red box is red no more, and the columns are not made again during the drag", async () => {
  // (the drag with a real pointer: tests\layout\eq\filters-editor.test.ts)
  const w = await three();
  const [box, { made }] = [w.at("gain", 1), w.editing];
  await w.type("gain", 1, "x");
  expect(bad(box)).toBe(true);
  for (let i = 0; i < 9; i++) await key(w.at("slider", 1), "PageDown");
  await waitFor(() => expect([w.filters()[0].gain, box.value, bad(box)]).toEqual([-5.5, "-5.5", false]));
  await key(w.at("slider", 1), "ArrowUp");
  expect([w.filters()[0].gain, box.value, w.editing.made, w.at("gain", 1) === box]).toEqual([-5.4, "-5.4", made, true]);
});

test("a box you type in shows the value at once when the mouse wheel turns its handle, red no more, and what you type next is used", async () => {
  const w = await three();
  const box = w.at("q", 3);
  const value = () => w.filters()[2].q;
  for (const typed of ["5", "x"]) {
    await w.type("q", 3, typed);
    const before = value();
    await fireEvent.wheel(w.handles()[2], { deltaY: -100 });
    expect([value() > before, bad(box), focused(), box.value]).toEqual([true, false, "filter-q:3", String(value())]);
  }
  await w.type("q", 3, "8");
  expect([value(), box.value]).toEqual([8, "8"]);
  await w.type("q", 3, "y");
  expect(bad(box)).toBe(true);
  await w.enter("q", 3);
  expect([value(), Number(box.value), bad(box)]).toEqual([8, 8, false]);
});

test("the mouse wheel changes a slider or a knob only once it has the focus: over any other one nothing changes and the page gets the wheel", async () => {
  const w = await three();
  /** Did the page keep the wheel (it can scroll)? */
  const wheel = (el: HTMLElement) => fireEvent.wheel(el, { deltaY: -100 });
  for (const [name, part] of [["gain", "slider"], ["freq", "freq-knob"], ["q", "q-knob"]] as const) {
    const turner = w.at(part, 1);
    const value = () => w.filters()[0][name];
    (document.activeElement as HTMLElement | null)?.blur();
    const before = value();
    const free = await wheel(turner);
    w.at(name, 1).focus();
    const typing = await wheel(turner);
    expect([part, free, typing, value()]).toEqual([part, true, true, before]);
    turner.focus();
    expect([part, await wheel(turner), value() > before]).toEqual([part, false, true]);
  }
});

test("a value typed and not answered yet when the mouse wheel turns the same value is not used after it", async () => {
  const w = await three();
  const box = w.at("q", 3);
  box.focus();
  void fireEvent.input(box, { target: { value: "9" } });
  await fireEvent.wheel(w.handles()[2], { deltaY: -100 });
  // (typed on at once: the first words' answer comes after these began)
  const { q } = w.filters()[2];
  void fireEvent.input(box, { target: { value: "x" } });
  await settled();
  await tick();
  expect([q > 0.7 && q < 1, w.filters()[2].q, box.value, bad(box)]).toEqual([true, q, "x", true]);
});

test("gain box: a gain out of the limits (-40 dB) is red, with the limits as its tooltip, and isn't used", async () => {
  const w = await three();
  await w.type("gain", 1, "-40");
  const box = w.at("gain", 1);
  expect([bad(box), box.ariaDescription, w.filters()[0].gain, now(w.at("slider", 1))]).toEqual([
    true,
    "Allowed: -36 to 35 dB",
    3.5,
    3.5,
  ]);
});

test("gain box: left with it, the gain moves to the limit (-36 dB) and says so; the slider shows it", async () => {
  const w = await three();
  await w.type("gain", 1, "-40");
  await w.enter("gain", 1);
  expect([w.filters()[0].gain, w.value("gain", 1), bad(w.at("gain", 1)), now(w.at("slider", 1))]).toEqual([
    -36,
    "-36.0",
    false,
    -36,
  ]);
  await said("Adjusted to -36 (allowed: -36 to 35 dB)");
});

test("gain box: a gain typed past the scale's top (+20 dB on a scale to +12) puts the slider at its top while typed; Enter makes the columns again with a taller scale, the slider at +20 dB, the focus in the new box", async () => {
  const w = await three();
  const top = () => w.at("slider", 1).getAttribute("aria-valuemax");
  const thumb = () => w.at("slider", 1).querySelector<HTMLElement>(".thumb")!.style.top;
  await w.type("gain", 1, "20");
  expect([top(), thumb(), w.value("gain", 1)]).toEqual(["12", "0px", "20"]);
  await w.enter("gain", 1);
  expect([top(), now(w.at("slider", 1)), w.value("gain", 1), focused()]).toEqual(["24", 20, "+20.0", "filter-gain:1"]);
  expect(parseFloat(thumb())).toBeCloseTo((4 / 48) * 156, 3);
});

test("gain box: a gain typed past the scale stays as typed when the wheel turns further that way or the thumb is pressed (it went to the scale's end: +20 to +12 dB); turned back, it goes on from the end", async () => {
  vi.spyOn(HTMLElement.prototype, "setPointerCapture").mockImplementation(() => {});
  const w = await three();
  const slider = w.at("slider", 1);
  const seen: unknown[] = [];
  for (const [typed, further] of [["20", -100], ["-20", 100]] as const) {
    await w.type("gain", 1, typed);
    const step = [w.filters()[0].gain, w.value("gain", 1)];
    slider.focus();
    await settled();
    await tick();
    w.editing.top = 12; // (leaving the box made the scale taller)
    await fireEvent.wheel(slider, { deltaY: further });
    step.push(w.filters()[0].gain, w.value("gain", 1));
    // (jsdom's rects are all 0: the thumb's middle, at the track's end)
    await fireEvent.pointerDown(slider, { button: 0, clientY: 19 + (typed === "20" ? 0 : 156) });
    await fireEvent.pointerUp(slider);
    step.push(w.filters()[0].gain);
    seen.push(step);
    await w.type("gain", 1, typed);
    slider.focus();
    await settled();
    await tick();
    w.editing.top = 12;
    await fireEvent.wheel(slider, { deltaY: -further });
    seen.push(w.filters()[0].gain);
  }
  expect(seen).toEqual([[20, "20", 20, "+20.0", 20], 11.7, [-20, "-20", -20, "-20.0", -20], -11.7]);
});

test("gain box: a filter that is off has its gain box gray, as its frequency and Q boxes and its slider (on: all can be used); it still shows its gain", async () => {
  const w = await three();
  const parts = ["gain", "freq", "q", "slider", "freq-knob", "q-knob", "type"];
  const off = (n: number) => parts.map((p) => w.at(p, n).matches(":disabled, [aria-disabled='true']"));
  expect([off(1), off(2), w.value("gain", 2)]).toEqual([parts.map(() => false), parts.map(() => true), "-2.0"]);
  // (its On and ✕ still work)
  await w.click("filter-on:2");
  expect([w.filters()[1].enabled, off(2)]).toEqual([true, parts.map(() => false)]);
});

test("gain box: each control of the columns has a name of its own for a screen reader (the gain box “Filter 1 gain (dB)”, as the frequency's box; the slider “Filter 1 gain slider”, as the knobs)", async () => {
  const w = await three();
  const controls = [...w.c.querySelectorAll<HTMLElement>(".column [data-guide]")];
  const names = controls.map((el) => el.getAttribute("aria-label"));
  expect([names.length, new Set(names).size]).toEqual([3 * 9, 3 * 9]);
  expect(names.slice(0, 9)).toEqual([
    "Filter 1 gain (dB)",
    "Filter 1 gain slider",
    "Filter 1 frequency knob",
    "Filter 1 Q knob",
    "Filter 1 frequency (Hz)",
    "Filter 1 Q",
    "Filter 1 type",
    "Filter 1 on",
    "Remove filter 1",
  ]);
});

test("filter editor: “nan” and “inf” typed in a box are marked and change no filter; the columns are made again without an error", async () => {
  const w = await three();
  for (const name of ["gain", "freq", "q"]) {
    for (const text of ["nan", "inf", "-inf"]) {
      await w.type(name, 1, text);
      expect([name, text, bad(w.at(name, 1)), w.filters()[0]]).toEqual([name, text, true, THREE[0]]);
    }
    await w.enter(name, 1);
    expect([name, bad(w.at(name, 1)), w.filters()[0]]).toEqual([name, false, THREE[0]]);
  }
  w.editing.add();
  await tick();
  expect(columns(w)).toBe(4);
});

test("filters: a Q box shows the problem as its tooltip while its value is not permitted, and its usual tooltip again after a correct value is typed or the value is adjusted (a Q box and a gain box)", async () => {
  const w = await three();
  for (const name of ["q", "gain"]) {
    const box = w.at(name, 1);
    const state = () => [box.ariaDescription, bad(box)];
    const usual = state();
    await w.type(name, 1, "abc");
    expect(state()).toEqual(["Enter a number", true]);
    await w.type(name, 1, "1.2");
    expect(state()).toEqual(usual);
    await w.type(name, 1, "99999");
    expect(bad(box)).toBe(true);
    await w.enter(name, 1);
    expect(state()).toEqual(usual);
  }
});

test("ui: editing: a value past the edit limits is red and not used", async () => {
  const w = await openFilters(also);
  await w.type("gain", 1, "99999");
  expect([bad(w.at("gain", 1)), w.filters()]).toEqual([true, TEN]);
});

test("a value typed is used before the ✕, Sort or a slider pressed next changes the filters, and never lands on another filter", async () => {
  const w = await three();
  await w.type("freq", 1, "9000");
  await w.click("filter-sort");
  expect(freqs(w)).toEqual([1000, 8000, 9000]);
  // (typed and not answered yet when its filter goes)
  w.at("freq", 1).focus();
  void fireEvent.input(w.at("freq", 1), { target: { value: "300" } });
  w.editing.remove(0);
  await tick();
  await waitFor(() => expect(w.value("freq", 1)).toBe("8000"));
  expect(freqs(w)).toEqual([8000, 9000]);
});

test("a frequency or a Q shows as you would write it: no more than six digits, and no exponent", () => {
  expect([20, 104.7, 0.03, 0.70711234, 12345.678, 5e-5, -0].map(numberText)).toEqual([
    "20",
    "104.7",
    "0.03",
    "0.707112",
    "12345.7",
    "0.00005",
    "0",
  ]);
});

// ---------------------------------------------------------------- the sliders and the knobs

test("filters: the tooltip of a slider gives its filter, the keys and the double-click", async () => {
  const w = await three();
  expect(w.at("slider", 1).ariaDescription).toBe("Filter 1 gain · double-click: 0 dB · arrow keys: ±0.1 dB");
});

test("filters: the tooltip of a frequency or Q box of the sliders is its filter and value, then the limits in ( )", async () => {
  const w = await three();
  expect([w.at("freq", 3).ariaDescription, w.at("q", 3).ariaDescription]).toEqual([
    "Filter 3 frequency (20 to 20000 Hz)",
    "Filter 3 Q (0.03 to 27)",
  ]);
});

test("filters: the tooltip of a gain box is its filter, then the limits in ( )", async () => {
  const w = await three();
  expect(w.at("gain", 3).ariaDescription).toBe("Filter 3 gain (-36 to 35 dB)");
});

test("filters: the type, the tick box and the ✕ of a slider column have no tooltip (their names stay)", async () => {
  const w = await three();
  const parts = [w.at("type", 1), w.at("on", 1), w.at("remove", 1)];
  expect(parts.map((el) => el.ariaDescription ?? "")).toEqual(["", "", ""]);
  expect(parts.map((el) => el.getAttribute("aria-label"))).toEqual(["Filter 1 type", "Filter 1 on", "Remove filter 1"]);
});

test("knobs: each filter of the Sliders view has a knob for its frequency and one for its Q, named for a screen reader, with what to do as its tooltip; a switched-off filter's can't be turned; the view has no scroll bar up and down", async () => {
  // (the scroll bar: "the filters fit every window size" in tests\layout\eq\filters-editor.test.ts)
  const w = await three();
  const knobs = [1, 2, 3].flatMap((n) => [w.at("freq-knob", n), w.at("q-knob", n)]);
  const names = [1, 2, 3].flatMap((n) => [`Filter ${n} frequency`, `Filter ${n} Q`]);
  expect(knobs.map((k) => k.getAttribute("aria-label"))).toEqual(names.map((name) => `${name} knob`));
  expect(knobs.map((k) => k.ariaDescription)).toEqual(names.map((name) => `${name} · drag up or down · arrow keys: 1 step`));
  expect(knobs.map(now)).toEqual([105, 0.7, 1000, 1.4, 8000, 0.7]);
  for (const knob of knobs.slice(2, 4)) {
    await key(knob, "ArrowUp");
    knob.focus();
    await fireEvent.wheel(knob, { deltaY: -100 });
  }
  expect(w.filters()).toEqual(THREE);
});

test("knobs: an arrow key turns a frequency one step (about 1.2 %): the filter, its box and the page follow", async () => {
  const w = await three();
  await key(w.at("freq-knob", 1), "ArrowUp");
  const { freq } = w.filters()[0];
  expect(freq).toBeGreaterThan(105);
  expect(freq).toBeLessThanOrEqual(105 * 1.02);
  expect(w.value("freq", 1)).toBe(String(freq));
  await waitFor(() => expect((argsOf("eq_edit").at(-1)!.filters as { freq: number }[])[0].freq).toBe(freq));
  // (as many steps down as up is where it was: a step never sticks at a rounded value)
  for (let i = 0; i < 40; i++) await key(w.at("q-knob", 1), "ArrowDown");
  const low = w.filters()[0].q;
  for (let i = 0; i < 40; i++) await key(w.at("q-knob", 1), "ArrowUp");
  expect(low).toBeLessThan(0.5);
  expect(w.filters()[0].q).toBeCloseTo(0.7, 1);
});

test("knobs: a knob follows a value typed in its box and one changed elsewhere, and the typed value stays exact", async () => {
  const w = await three();
  await w.type("freq", 3, "2000");
  expect([w.filters()[2].freq, now(w.at("freq-knob", 3))]).toEqual([2000, 2000]);
  w.editing.change(2, { q: 5 });
  await tick();
  expect([now(w.at("q-knob", 3)), w.value("q", 3), w.filters()[2].freq]).toEqual([5, "5", 2000]);
});

test("gain box: a gain changed elsewhere (the EQ graph) shows in the gain box and on the slider", async () => {
  const w = await three();
  w.editing.change(2, { gain: -4 });
  await tick();
  expect([w.value("gain", 3), now(w.at("slider", 3))]).toEqual(["-4.0", -4]);
});

test("knobs: a knob's ends are the limits of an edit", async () => {
  const w = await three();
  const ends = [];
  for (const [knob, name] of [["freq-knob", "End"], ["freq-knob", "Home"], ["q-knob", "End"], ["q-knob", "Home"]]) {
    await key(w.at(knob, 1), name);
    ends.push(knob === "q-knob" ? w.filters()[0].q : w.filters()[0].freq);
  }
  expect(ends).toEqual([20000, 20, 27, 0.03]);
});

test("the slider's keys: ↑ ↓ 0.1 dB, Page Up and Down 1 dB, Home and End the scale's ends, never past the limits; a double-click: 0 dB; the wheel moves it as Qt's did, and Ctrl + the wheel is left alone", async () => {
  const w = await three();
  const slider = w.at("slider", 1);
  const gain = () => w.filters()[0].gain;
  const seen = [];
  for (const name of ["ArrowUp", "ArrowRight", "ArrowDown", "ArrowLeft", "PageUp", "PageDown", "End", "Home"]) {
    await key(slider, name);
    seen.push(gain());
  }
  expect(seen).toEqual([3.6, 3.7, 3.6, 3.5, 4.5, 3.5, 12, -12]);
  await fireEvent.dblClick(slider);
  expect(gain()).toBe(0);
  slider.focus();
  await fireEvent.wheel(slider, { deltaY: -100 });
  expect(gain()).toBe(0.3);
  await fireEvent.wheel(slider, { deltaY: -100, ctrlKey: true });
  expect(gain()).toBe(0.3);
  // (the scale ends at 36 dB, the limit at +35 dB)
  await w.type("gain", 1, "35");
  await w.enter("gain", 1);
  expect(slider.getAttribute("aria-valuemax")).toBe("36");
  await key(slider, "End");
  expect(gain()).toBe(35);
});

test("the sliders' scale: ±12 dB, or room over the largest gain in steps of 6 dB, never past what can be set; marked every 6 dB, every 12 dB past 24", () => {
  const limit = { min: -36, max: 35 };
  const top = (...gains: number[]) => scaleTop(gains.map((g) => peak(100, g)), limit);
  expect([top(), top(10), top(10.1), top(-20), top(26), top(35)]).toEqual([12, 12, 18, 24, 36, 36]);
  expect([marksOf(12), marksOf(30)]).toEqual([
    [12, 6, 0, -6, -12],
    [24, 12, 0, -12, -24],
  ]);
});

// ---------------------------------------------------------------- the tools

test("ui: the sliders edit the same filters (a new one at 1 kHz, its gain dragged to +2.5 dB)", async () => {
  const w = await openFilters(also);
  await w.click("filter-add");
  expect([w.filters().length, w.filters()[10], columns(w)]).toEqual([11, peak(1000, 0), 11]);
  for (let i = 0; i < 25; i++) await key(w.at("slider", 11), "ArrowUp");
  expect(w.filters()[10]).toEqual(peak(1000, 2.5));
});

test("ui: Revert gives the run's filters back; Sort alone isn't an edit", async () => {
  const w = await openFilters(also, { filters: [TEN[3], TEN[0], TEN[5]] });
  const undoAll = () => w.guide<HTMLButtonElement>("filter-undo-all")!;
  expect([undoAll().disabled, w.editing.edited]).toEqual([true, false]);
  await w.type("gain", 1, "9");
  expect([undoAll().disabled, w.editing.edited]).toEqual([false, true]);
  await w.click("filter-undo-all");
  expect([w.filters(), undoAll().disabled]).toEqual([[TEN[3], TEN[0], TEN[5]], true]);
  await w.click("filter-sort");
  expect([freqs(w), w.editing.edited, undoAll().disabled]).toEqual([[69, 1040, 2860], false, true]);
});

test("Sort alone writes nothing into a profile that the EQ is in: it goes as an edit only while that has edits to undo", async () => {
  const w = await openFilters(also, { filters: [TEN[3], TEN[0], TEN[5]] });
  await w.click("filter-sort");
  expect([freqs(w), w.filters().map((f) => f.freq), count("eq_edit")]).toEqual([[69, 1040, 2860], [69, 1040, 2860], 0]);
  await w.type("freq", 1, "5000");
  const edits = count("eq_edit");
  w.editing.undoChanges = () => {};
  await w.click("filter-sort");
  await waitFor(() => expect(argsOf("eq_edit").at(-1)!.filters).toEqual(w.filters()));
  expect([freqs(w), count("eq_edit") > edits]).toEqual([[1040, 2860, 5000], true]);
});

test("Undo all gives the focus on when it turns gray, so the next key isn't lost", async () => {
  const w = await openFilters(also);
  await w.type("gain", 1, "9");
  await w.click("filter-undo-all");
  expect([document.activeElement !== document.body, w.guide("filter-tools")!.contains(document.activeElement)]).toEqual([true, true]);
});

test("result: Add filter and Undo all have no tooltip (their names tell what they do); Sort has one", async () => {
  const w = await openFilters(also);
  expect(["filter-add", "filter-undo-all", "filter-sort"].map((g) => w.guide(g)!.ariaDescription ?? "")).toEqual([
    "",
    "",
    "Sort filters by frequency",
  ]);
});

test("result: the tooltip of Show the graph while you edit is the line of its Help entry", async () => {
  const w = await openFilters(also);
  const box = w.guide("live-graph-on")!;
  const tip = box.closest("[aria-description]")!.getAttribute("aria-description")!;
  expect(tip).toBe(helpOf(box.closest<HTMLElement>("[data-help]")!.dataset.help!).line);
});

test("review: the sliders have a box for each filter's gain, frequency and Q", async () => {
  const w = await openFilters(also);
  expect(["gain", "freq", "q"].map((n) => w.c.querySelectorAll(`input[data-guide^="filter-${n}:"]`).length)).toEqual([10, 10, 10]);
});

test("the type of a filter is chosen from Peak, High shelf and Low shelf", async () => {
  const w = await openFilters(also);
  await fireEvent.click(w.at("type", 2));
  const rows = [...document.querySelectorAll<HTMLElement>(".select-list [role='option']")];
  expect(rows.map((r) => r.textContent!.trim())).toEqual(["Peak", "High shelf", "Low shelf"]);
  await fireEvent.click(rows[2]);
  expect([w.filters()[1].type, w.at("type", 2).querySelector(".shown")!.textContent!.trim()]).toEqual(["LSQ", "Low shelf"]);
});

test("Undo changes shows at the right end of the tools while a profile's live edit can be undone, and undoes it", async () => {
  const w = await openFilters(also);
  expect(w.guide("undo-changes")).toBeNull();
  const undone = vi.fn();
  w.editing.undoChanges = undone;
  await tick();
  await w.click("undo-changes");
  expect([undone.mock.calls.length, w.words("undo-changes")]).toEqual([1, "Undo changes"]);
});

test("filters: with no filters the sliders say “No filters. Click Add filter.” (right of the pre-amp's column), and the line goes with the first filter", async () => {
  const w = await openFilters(also, { filters: [] });
  const line = () => w.c.querySelector(".editor .none")?.textContent ?? null;
  expect([line(), w.c.querySelector(".preamp")!.nextElementSibling!.textContent]).toEqual(Array(2).fill("No filters. Click Add filter."));
  await w.click("filter-add");
  expect([line(), columns(w)]).toEqual([null, 1]);
});

test("features: Simple keeps the sliders of the filters (their one view since 2026-12-04)", async () => {
  const w = await openFilters(also, { app: { features: { mode: "simple", on: [], defaults: true, shown: [] } } });
  expect([columns(w), w.guide("filter-add") !== null]).toEqual([10, true]);
});

test("every control of the filters has a name of its own, and its Help", async () => {
  const w = await openFilters(also);
  w.editing.undoChanges = () => {};
  await tick();
  expect(conventionProblems(w.c, { skip: "[role='tab']" })).toEqual([]);
  const none = [...w.c.querySelectorAll<HTMLElement>(".editor [data-guide]:not(div)")].filter((el) => !el.closest("[data-help]"));
  expect(none).toEqual([]);
});

// ---------------------------------------------------------------- ✕ with Undo

test("filters: ✕ says “Removed filter 2” with Undo; Undo puts that filter back in its place, as it was, and keeps the edits of the others", async () => {
  const w = await three();
  w.editing.change(0, { gain: 5 });
  await w.click("filter-remove:2");
  expect(freqs(w)).toEqual([105, 8000]);
  await said("Removed filter 2");
  w.editing.change(1, { gain: 7 });
  await undo();
  expect(w.filters()).toEqual([{ ...THREE[0], gain: 5 }, THREE[1], { ...THREE[2], gain: 7 }]);
});

test("filters: after a click on ✕ the focus is on the ✕ now in that column (a click gives a tool button none), so the message shows at the filters, not at the control used before", async () => {
  const w = await three();
  await w.click("filter-remove:2");
  expect([focused(), freqs(w)]).toEqual(["filter-remove:2", [105, 8000]]);
});

test("filters: Undo of a filter removed from an EQ that's no longer shown adds nothing to the EQ shown", async () => {
  const w = await three();
  await w.click("filter-remove:1");
  w.eq.showEq({ id: "1#2", filters: [] });
  await tick();
  await undo();
  expect([w.filters(), columns(w)]).toEqual([[], 0]);
});

test("filters: Undo of a filter removed before Undo all adds nothing (no filter twice)", async () => {
  const w = await three();
  await w.click("filter-remove:2");
  w.editing.undoAll();
  await tick();
  await undo();
  expect(w.filters()).toEqual(THREE);
});

test("filters: Undo of a filter removed before Sort puts it after the filter that was before it", async () => {
  const w = await three();
  w.editing.change(0, { freq: 9000 });
  await w.click("filter-remove:2");
  w.editing.sort();
  await tick();
  await undo();
  expect(freqs(w)).toEqual([8000, 9000, 1000]);
});

test("filters: in an editor of its own, the ✕ of the last filter removes it with the focus on it", async () => {
  const w = await openFilters(also, { filters: [THREE[0]], parts: { handles: undefined, floating: undefined } });
  await w.click("filter-remove:1");
  expect([w.filters(), focused()]).toEqual([[], "filter-add"]);
});

// ---------------------------------------------------------------- the focus

test("filters: ✕ gives the focus to the next filter's ✕, or to the filter before it for the last filter, or to Add filter when no filters are left; the page stays where it is (the focus went to no control)", async () => {
  // (that the page stays where it is: tests\layout\eq\filters-editor.test.ts)
  const w = await three();
  const seen = [];
  for (const n of [1, 2, 1]) {
    await w.click(`filter-remove:${n}`);
    seen.push([focused(), freqs(w)]);
  }
  expect(seen).toEqual([
    ["filter-remove:1", [1000, 8000]],
    ["filter-remove:1", [1000]],
    ["filter-add", []],
  ]);
});

test("filters: On keeps the focus on the filter's new On tick box, and ✕ of the last filter gives it to the filter before it; the page stays where it is (the focus went to no control)", async () => {
  const w = await openFilters(also, { filters: THREE.map((f) => ({ ...f, enabled: true })) });
  await w.click("filter-on:2");
  expect([focused(), w.filters()[1].enabled]).toEqual(["filter-on:2", false]);
  await w.click("filter-remove:3");
  expect([focused(), w.filters().length]).toEqual(["filter-remove:2", 2]);
});

test("Sort keeps the focus on the control of the same name", async () => {
  const w = await openFilters(also, { filters: [TEN[3], TEN[0], TEN[5]] });
  w.at("gain", 1).focus();
  w.editing.sort();
  await tick();
  expect([focused(), w.value("gain", 1)]).toEqual(["filter-gain:1", "-4.7"]);
});

// ----------------------------------------------------------------

test("a step of one filter draws only that filter's column again, and 100 filters can be edited", async () => {
  const w = await openFilters(also, { filters: many(100) });
  expect(columns(w)).toBe(100);
  const others = [...w.c.querySelectorAll(".column")].filter((_, i) => i !== 49);
  const seen = await Promise.all(others.slice(40, 60).map((el) => redraws(el, () => {})));
  expect(seen.every((r) => r.changes === 0)).toBe(true);
  let changed = 0;
  const watch = new MutationObserver((records) => (changed += records.length));
  for (const el of others) watch.observe(el, { subtree: true, childList: true, attributes: true, characterData: true });
  await key(w.at("slider", 50), "ArrowUp");
  await waitFor(() => expect(argsOf("eq_edit").length).toBe(1));
  changed += watch.takeRecords().length;
  watch.disconnect();
  expect(changed).toBe(0);
  await w.click("filter-remove:100");
  expect([columns(w), focused()]).toEqual([99, "filter-remove:99"]);
});
