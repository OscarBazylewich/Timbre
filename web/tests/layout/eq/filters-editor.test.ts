// The filters editor as Edge lays it out: what fits at each window size, its columns, its colours, drags with a real
// pointer, and the keyboard's way through it. Ported from tests\eq_screen\test_filter_editor.py,
// test_filter_editor_focus.py, test_result_narrow.py, test_tab_sequence.py and test_focus_frame_page.py (names kept).

import { afterEach, expect, onTestFinished, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import { focusRing } from "../../../src/lib/api/focus-ring";
import { drawnAgain, dragBy, laidOut, middle, onTop, putBack, rect, SIZES, WINDOWS, type Laid } from "../../eq-filters/laid";
import { many, peak, TEN } from "../../eq-filters/fixture";
import { contrast } from "../../theme/colour";
import { apart, computed, drawn } from "../drawn";

afterEach(putBack);

const THREE = [
  peak(105, 3.5, { type: "LSQ", q: 0.7 }),
  peak(1000, -2, { q: 1.4, enabled: false }),
  peak(8000, -1.5, { type: "HSQ", q: 0.7 }),
];
const TOOLS = ["filter-add", "filter-sort", "filter-undo-all", "live-graph-on"];
const near = (a: number, b: number, by = 1) => Math.abs(a - b) <= by;
const focused = () => (document.activeElement as HTMLElement).dataset.guide ?? "";
/** The line each tool is on, and its left edge. */
const lines = (w: Laid) => {
  const all = TOOLS.map((name) => rect(w.guide(name)!));
  const tops = [...new Set(all.map((r) => Math.round(r.top + r.height / 2)))].sort((a, b) => a - b);
  return all.map((r) => [tops.indexOf(Math.round(r.top + r.height / 2)), Math.round(r.left)]);
};
const inStrip = (w: Laid, el: Element) => {
  const [r, strip, labels] = [rect(el), rect(w.strip!), rect(w.strip!.querySelector(".labels")!)];
  return r.left >= labels.right - 0.5 && r.right <= strip.right + 0.5;
};

test("the filters fit every window size: the page never scrolls sideways, the columns scroll under the dB, which stay, and nothing in a column is cut or lies over another part", async () => {
  const w = await laidOut(1200, 760, { filters: [...TEN, peak(12345.678, -35.25, { q: 26.5 })] });
  w.editing.undoChanges = () => {};
  const seen = [];
  for (const [width, height] of SIZES) {
    await w.size(width, height);
    const strip = w.strip!;
    strip.scrollLeft = 0;
    const labels = rect(strip.querySelector(".labels")!).left;
    strip.scrollLeft = 10000;
    await drawnAgain();
    const last = [...w.c.querySelectorAll(".column")].at(-1)!;
    const parts = [...last.querySelectorAll<HTMLElement>("[data-guide]")];
    const over = parts.filter((a, i) =>
      parts.slice(i + 1).some((b) => {
        const [p, q] = [rect(a), rect(b)];
        return p.left < q.right - 0.5 && q.left < p.right - 0.5 && p.top < q.bottom - 0.5 && q.top < p.bottom - 0.5;
      }),
    );
    const cut = parts.filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.dataset.guide);
    seen.push([
      width,
      w.stage.scrollWidth - w.stage.clientWidth,
      strip.scrollHeight - strip.clientHeight,
      near(rect(strip.querySelector(".labels")!).left, labels, 0.5),
      inStrip(w, last),
      over,
      cut,
      TOOLS.concat("undo-changes").filter((name) => rect(w.guide(name)!).right > rect(w.stage).right),
    ]);
  }
  expect(seen).toEqual(SIZES.map(([width]) => [width, 0, 0, true, true, [], [], []]));
});

test("eq page: in a window 1000 px wide the filters' tools are on one line, each where a plain row puts it (12 px more between the groups), and the page has no sideways scroll", async () => {
  const w = await laidOut(1000, 760);
  expect(lines(w).map(([line]) => line)).toEqual([0, 0, 0, 0]);
  const [add, sort, undo, live] = TOOLS.map((n) => w.guide(n)!).map((el) => rect(el.closest(".live") ?? el));
  expect([sort.left - add.right, undo.left - sort.right, live.left - undo.right].map(Math.round)).toEqual([6, 6, 18]);
  expect(w.stage.scrollWidth).toBe(w.stage.clientWidth);
});

test("eq page: with less room than its one line needs, the filters' tools take a second line and keep their sequence (from left to right, then the second line), and the Tab sequence follows it: Add filter, Sort, Undo all, then Show the graph while you edit at the left end of the second line", async () => {
  // (the smallest window: 680 px)
  const w = await laidOut(680, 420);
  w.editing.change(0, { gain: 1 });
  await drawnAgain();
  const at = lines(w);
  expect(at.map(([line]) => line)).toEqual([0, 0, 0, 1]);
  expect([at[0][1] < at[1][1], at[1][1] < at[2][1]]).toEqual([true, true]);
  w.guide("filter-add")!.focus();
  const order = [focused()];
  for (let i = 0; i < 3; i++) {
    await userEvent.keyboard("{Tab}");
    order.push(focused());
  }
  expect(order).toEqual(TOOLS);
});

test("a click on Filters brings the sliders whole into sight, with the graph still there (the click showed the tools only, and each time you had to scroll); opened by the app the page stays where it is", async () => {
  const w = await laidOut(1200, 760, { open: false });
  const fold = w.guide<HTMLDetailsElement>("filters-fold")!;
  const seen = () => {
    const [stage, title, slider] = [w.stage, fold.querySelector("summary")!, w.at("slider", 1)].map(rect);
    return [slider.top >= stage.top && slider.bottom <= stage.bottom + 0.5, title.top >= stage.top, w.card()];
  };
  fold.open = true;
  await drawnAgain();
  expect([w.stage.scrollTop, seen()[0]]).toEqual([0, false]);
  await userEvent.click(fold.querySelector("summary")!);
  await drawnAgain();
  expect([fold.open, w.stage.scrollTop]).toEqual([false, 0]);
  await userEvent.click(fold.querySelector("summary")!);
  await drawnAgain();
  expect(seen()).toEqual([true, true, null]);
});

test("with Undo changes showing, a click on Filters leaves the sliders free of the graph that then floats over the page, and Undo changes too (it lay over nearly all of them)", async () => {
  const seen = [];
  for (const [width, height, bar] of [[1200, 632, false], [1200, 632, true], [1200, 760, true]] as const) {
    const w = await laidOut(width, height, { open: false, bar });
    w.editing.undoChanges = () => {};
    await userEvent.click(w.guide("filters-fold")!.querySelector("summary")!);
    await drawnAgain();
    const parts = [...[1, 2, 3, 4].map((n) => w.at("slider", n)), w.guide("undo-changes")!];
    seen.push([width, height, bar, w.card() !== null, parts.filter((el) => !el.contains(onTop(el))).map((el) => el.dataset.guide)]);
    await putBack();
  }
  expect(seen).toEqual([
    [1200, 632, false, true, []],
    [1200, 632, true, true, []],
    // (more than half of the graph was still there: the part without its curves)
    [1200, 760, true, true, []],
  ]);
});

test("at each window size, the warning bar over the page or not, Enter on Filters shows the sliders too, or as much of them as there is room for with the title still in sight", async () => {
  const seen = [];
  for (const { size: [width, height], bar } of WINDOWS) {
    const w = await laidOut(width, height, { open: false, bar });
    const title = w.guide("filters-fold")!.querySelector("summary")!;
    title.focus();
    await userEvent.keyboard("{Enter}");
    await drawnAgain();
    const [stage, head, slider, gain] = [w.stage, title, w.at("slider", 1), w.at("gain", 1)].map(rect);
    const [under, over] = [head.top - stage.top, slider.bottom - stage.bottom];
    // (the title a line and 6 px under the column's top at the most, where the sliders don't fit)
    seen.push([width, height, under >= 0 && gain.bottom <= stage.bottom, over <= 0.5 ? "whole" : under <= 8]);
    await putBack();
  }
  expect(seen).toEqual([
    [680, 420, true, true],
    [1077, 529, true, "whole"],
    [1200, 632, true, "whole"],
    [1200, 760, true, "whole"],
    [1077, 529, true, "whole"],
    [1200, 632, true, "whole"],
    [1200, 760, true, "whole"],
  ]);
});

test("filters: the editor is as tall as its sliders, at the top of a taller window (an empty band was under them)", async () => {
  const w = await laidOut(1200, 760);
  const [editor, strip, columns] = [w.guide("filters-editor")!, w.strip!, w.strip!.querySelector(".columns")!].map(rect);
  expect(editor.bottom - strip.bottom).toBeLessThanOrEqual(1);
  // (under the columns only the scroll bar)
  expect(strip.bottom - columns.bottom).toBeLessThanOrEqual(16);
});

test("filters: the Sliders view is a graphic EQ's: a slider filled from 0 dB to its gain in the accent (its track the theme's), the dB marked at the left (every 6 dB, 0 among them), each filter numbered as its handle on the EQ graph, the columns side by side from the left, the room left over after the last", async () => {
  // (demo I fills it in the colour of words, not the accent)
  const w = await laidOut(1200, 760, { filters: THREE });
  const slider = w.at("slider", 1);
  const [track, fill, thumb] = [".track", ".fill", ".thumb"].map((s) => slider.querySelector<HTMLElement>(s)!);
  const zero = rect(track).top + rect(track).height / 2;
  expect([near(rect(fill).bottom, zero, 0.6), near(rect(fill).top, middle(thumb).y, 0.6)]).toEqual([true, true]);
  expect([fill, track].map((el) => getComputedStyle(el).backgroundColor)).toEqual([computed("var(--ink)"), computed("var(--track)")]);
  const marks = [...w.c.querySelectorAll<HTMLElement>(".scale > span")];
  expect(marks.map((m) => m.textContent)).toEqual(["+12", "+6", "0", "−6", "−12"]);
  const across = [...w.c.querySelectorAll(".columns > .line")].map((l) => rect(l).top);
  expect(marks.map((m, i) => near(middle(m).y, across[i], 1.5))).toEqual(Array(5).fill(true));
  expect(near(across[2], zero, 1)).toBe(true);
  expect([...w.c.querySelectorAll(".column > .number")].map((n) => n.textContent)).toEqual(["1", "2", "3"]);
  expect(w.handles().map((h) => h.textContent!.trim())).toEqual(["1", "2", "3"]);
  const at = [...w.c.querySelectorAll(".column")].map((c) => rect(c).left);
  expect([at[1] - at[0], at[2] - at[1]]).toEqual([138, 138]);
});

test("filters: a column's tick box and ✕ are in the middle under its slider (the tick box kept room for words, and the ✕ is in a wider button: the two were 9 px to the left)", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  const pair = (middle(w.at("on", 1)).x + middle(w.at("remove", 1)).x) / 2;
  expect(Math.abs(pair - middle(w.at("slider", 1)).x)).toBeLessThanOrEqual(2);
});

test("filters: a column's gain box is in the middle above its slider", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  expect(Math.abs(middle(w.at("gain", 1)).x - middle(w.at("slider", 1)).x)).toBeLessThanOrEqual(1);
  expect(rect(w.at("gain", 1)).bottom).toBeLessThanOrEqual(rect(w.at("slider", 1)).top + 1);
});

test("filters: Sliders has a line down between the pre-amp's bar and the first slider, in the theme's line colour, and its column wider than the bar by room at each side", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  const pre = w.c.querySelector<HTMLElement>(".preamp")!;
  const [bar, column, slider] = [rect(pre.querySelector(".meter")!), rect(pre), rect(w.at("slider", 1))];
  const style = getComputedStyle(pre);
  expect([style.borderRightWidth, style.borderRightColor]).toEqual(["1px", computed("var(--line)")]);
  expect([bar.left - column.left > 20, column.right - bar.right > 20, column.right < slider.left]).toEqual([true, true, true]);
});

test("filters: the pre-amp's bar (a slider's empty track), ✕ (a subtle button: the card shows through it) and a switched-off filter's thumb (its ring with a grey dot, not a flat square) in the theme's colours, light and dark, none set in the code", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  const seen = async () => {
    await drawnAgain();
    const ground = drawn(computed("var(--bg)"));
    const thumb = getComputedStyle(w.at("slider", 2).querySelector(".thumb")!);
    const [bar, x, dot] = [
      getComputedStyle(w.c.querySelector(".meter")!).backgroundColor,
      getComputedStyle(w.at("remove", 1)).backgroundColor,
      thumb.backgroundColor,
    ];
    expect([bar, dot, thumb.borderRadius]).toEqual([computed("var(--track)"), computed("var(--disabled)"), "50%"]);
    expect(apart(drawn(x, computed("var(--bg)")), ground)).toBe(0);
    return bar;
  };
  const light = await seen();
  await commands.colorScheme("dark");
  expect(await seen()).not.toBe(light);
});

test("in a contrast theme the sliders, the knobs, the pre-amp's bar, the 0 dB line and the handles stand out from the ground (3:1)", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  await commands.forcedColors(true);
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await drawnAgain();
    const ground = drawn(computed("Canvas"));
    const fill = (s: string) => getComputedStyle(w.c.querySelector(s)!).backgroundColor;
    const colours = {
      track: fill(".column .track"),
      thumb: fill(".column .thumb"),
      fill: fill(".column .fill"),
      meter: fill(".meter"),
      ring: getComputedStyle(w.c.querySelector(".knob .ring")!).stroke,
      mark: getComputedStyle(w.c.querySelector(".knob .mark")!).fill,
      zero: fill(".columns > .line.zero"),
      handle: getComputedStyle(w.handles()[0], "::before").backgroundColor,
    };
    const faint = Object.entries(colours).filter(([, c]) => contrast(drawn(c), ground) < 3);
    expect([scheme, faint]).toEqual([scheme, []]);
  }
});

// ---------------------------------------------------------------- with the pointer

test("filters: a click on a slider's track puts its thumb there (the top: its highest gain; the middle: 0 dB); pressed on the thumb it stays under the pointer as it's dragged; double-click: 0 dB; the filter's gain follows", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  await w.scrolled({ filters: 40 });
  const slider = w.at("slider", 1);
  const gain = () => w.filters()[0].gain;
  const press = (y: number) => userEvent.click(slider, { position: { x: 16, y } });
  const seen = [];
  for (const y of [19, 19 + 78, 19 + 156]) {
    await press(y);
    seen.push(gain());
  }
  expect(seen).toEqual([12, 0, -12]);
  await press(19 + 78);
  // (on the thumb, 3 px off its middle: a press alone doesn't move it)
  await press(19 + 78 + 3);
  expect(gain()).toBe(0);
  await dragBy(slider, 0, -39, { x: 16, y: 19 + 78 + 3 });
  expect(gain()).toBe(6);
  await userEvent.dblClick(slider, { position: { x: 16, y: 40 } });
  expect(gain()).toBe(0);
  // (past its end, and off to the side)
  await dragBy(slider, 200, -500, { x: 16, y: 19 + 78 });
  expect(gain()).toBe(12);
});

test("knobs: dragged 50 px up, a Q is a sixth of its turn higher (in ratio); the filter and its box follow, and no mouse button is left down", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  await w.scrolled({ filters: 40 });
  await dragBy(w.at("q-knob", 1), 0, -50);
  const { q } = w.filters()[0];
  expect(Math.abs(q / (0.7 * (27 / 0.03) ** (100 / 600)) - 1)).toBeLessThan(0.02);
  expect(w.value("q", 1)).toBe(String(q));
  // (the pointer moved with no button: nothing more)
  await userEvent.hover(w.at("freq-knob", 1));
  expect(w.filters()[0].q).toBe(q);
  expect(w.at("q-knob", 1).classList.contains("held")).toBe(false);
});

test("the mouse wheel over the page's sliders and knobs scrolls the page and changes no filter; over the one you clicked last it changes that one, and the page stays", async () => {
  const w = await laidOut(1200, 420, { filters: THREE });
  w.editing.live = false; // (the graph over the page would be under the pointer)
  await drawnAgain();
  const was = JSON.stringify(w.filters());
  for (const [part, name] of [["slider", "gain"], ["freq-knob", "freq"], ["q-knob", "q"]] as const) {
    (document.activeElement as HTMLElement).blur();
    const el = w.at(part, 3);
    el.scrollIntoView({ block: "center" });
    await drawnAgain();
    const at = w.stage.scrollTop;
    await userEvent.wheel(el, { delta: { y: -100 } });
    await expect.poll(() => [part, w.stage.scrollTop < at]).toEqual([part, true]);
    expect(JSON.stringify(w.filters())).toBe(was);
    el.scrollIntoView({ block: "center" });
    await userEvent.click(el);
    const [value, top] = [w.filters()[2][name], w.stage.scrollTop];
    await userEvent.wheel(el, { delta: { y: -100 } });
    await expect.poll(() => [part, w.filters()[2][name] > value]).toEqual([part, true]);
    expect(w.stage.scrollTop).toBe(top);
    w.editing.undoAll();
    await drawnAgain();
  }
});

test("the mouse wheel over a handle while you type in its box: the box shows the new value and keeps the focus, and what you type next is used", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  const cases = [
    { name: "q", n: 3, turner: w.handles()[2], typed: ["2", "4"], then: ["2.2", 4, "4"] },
  ] as const;
  for (const { name, n, turner, typed, then } of cases) {
    const box = w.at(name, n);
    await userEvent.click(box);
    await userEvent.keyboard(`{Control>}a{/Control}${typed[0]}`);
    await expect.poll(() => w.filters()[n - 1][name]).toBe(Number(typed[0]));
    await userEvent.wheel(turner, { delta: { y: -100 } });
    await expect.poll(() => box.value).toBe(then[0]);
    expect([w.filters()[n - 1][name], focused()]).toEqual([Number(then[0]), `filter-${name}:${n}`]);
    await userEvent.keyboard(`{Control>}a{/Control}${typed[1]}`);
    await expect.poll(() => w.filters()[n - 1][name]).toBe(then[1]);
    expect(box.value).toBe(typed[1]);
    await userEvent.keyboard("{Enter}");
    await expect.poll(() => box.value).toBe(then[2]);
    expect(w.filters()[n - 1][name]).toBe(then[1]);
  }
});

test("filters: the test of the sliders leaves no mouse button down for the tests after it", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  await w.scrolled({ filters: 40 });
  await dragBy(w.at("slider", 1), 0, -20);
  const down: number[] = [];
  w.at("slider", 3).addEventListener("pointermove", (e) => down.push(e.buttons));
  await userEvent.hover(w.at("slider", 3));
  expect(down.every((b) => b === 0) && down.length > 0).toBe(true);
});

test("✕ and On leave the page where it is", async () => {
  const w = await laidOut(1200, 760, { filters: TEN });
  await w.scrolled({ filters: 40 });
  const place = () => [w.stage.scrollTop, w.strip!.scrollLeft];
  const before = place();
  for (const name of ["filter-on:2", "filter-remove:3", "filter-remove:3"]) {
    await userEvent.click(w.guide(name)!);
    await drawnAgain();
    expect([name, focused(), place()]).toEqual([name, name, before]);
  }
});

// ---------------------------------------------------------------- with the keyboard

test("eq page: with a result, Tab goes through the sliders column by column (the gain box, the slider, the two knobs, the frequency and Q boxes, Type, On and ✕ of each filter), then to File name; Shift+Tab on File name goes to the last filter's ✕", async () => {
  // (File name is the result's, W7: here only that Tab leaves the filters, and Shift+Tab comes back)
  const w = await laidOut(1200, 760, { filters: [TEN[0], TEN[1]] });
  const parts = ["gain", "slider", "freq-knob", "q-knob", "freq", "q", "type", "on", "remove"];
  const all = [1, 2].flatMap((n) => parts.map((p) => `filter-${p}:${n}`));
  w.at("gain", 1).focus();
  const order = [focused()];
  while (order.length < all.length) {
    await userEvent.keyboard("{Tab}");
    order.push(focused());
  }
  expect(order).toEqual(all);
  await userEvent.keyboard("{Tab}");
  expect(w.guide("filters-editor")!.contains(document.activeElement)).toBe(false);
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect(focused()).toBe("filter-remove:2");
});

test("eq page: with more filters than the sliders show, Tab to a filter out of their sight brings its gain box into sight", async () => {
  const w = await laidOut(1200, 760, { filters: many(20) });
  for (const n of [4, 5, 12]) {
    w.at("remove", n).focus();
    await userEvent.keyboard("{Tab}");
    await drawnAgain();
    expect([focused(), inStrip(w, w.at("gain", n + 1))]).toEqual([`filter-gain:${n + 1}`, true]);
  }
  // (and back: out from under the dB)
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  for (let i = 0; i < 45; i++) await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  await drawnAgain();
  expect(inStrip(w, document.activeElement!)).toBe(true);
});

test("eq page: the ✕ button (Tab) and the type's drop-down list (Shift+Tab) in the first column of the sliders get the focus frame, whole on its four sides", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  onTestFinished(focusRing());
  w.at("on", 1).focus();
  for (const [keys, name] of [["{Tab}", "filter-remove:1"], ["{Shift>}{Tab}{/Shift}{Shift>}{Tab}{/Shift}", "filter-type:1"]]) {
    await userEvent.keyboard(keys);
    await drawnAgain();
    const el = document.activeElement!;
    const [r, strip] = [rect(el), rect(w.strip!)];
    const style = getComputedStyle(el);
    expect([focused(), style.outlineStyle, style.outlineWidth]).toEqual([name, "solid", "2px"]);
    // (3 px round it, inside what the strip shows)
    expect([r.left - 3 >= strip.left, r.right + 3 <= strip.right, r.top - 3 >= strip.top, r.bottom + 3 <= strip.bottom]).toEqual(
      Array(4).fill(true),
    );
  }
});

test("eq page: a gain slider of the filter editor keeps its own ring round its thumb and gets no focus frame (it says that it draws its own keyboard focus: the property ownFocus)", async () => {
  const w = await laidOut(1200, 760, { filters: THREE });
  onTestFinished(focusRing());
  w.at("gain", 1).focus();
  await userEvent.keyboard("{Tab}");
  await drawnAgain();
  const ring = (el: Element) => getComputedStyle(el).outlineStyle;
  expect([focused(), ring(w.at("slider", 1)), ring(w.at("slider", 1).querySelector(".thumb")!)]).toEqual(["filter-slider:1", "none", "solid"]);
  await userEvent.keyboard("{Tab}");
  const knob = w.at("freq-knob", 1);
  expect([focused(), ring(knob), getComputedStyle(knob.querySelector(".focus")!).stroke]).toEqual([
    "filter-freq-knob:1",
    "none",
    computed("var(--ink)", "color"),
  ]);
});

test("Add filter shows the new filter: the columns scroll to it", async () => {
  const w = await laidOut(1200, 760);
  await userEvent.click(w.guide("filter-add")!);
  await drawnAgain();
  expect([w.filters().length, inStrip(w, w.at("gain", 11))]).toEqual([11, true]);
});
