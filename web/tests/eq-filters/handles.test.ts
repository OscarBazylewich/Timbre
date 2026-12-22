// The handles on the EQ graph: what the pointer, the wheel, the menu and a double-click do to the filters. Ported from
// tests\eq_screen\test_eq_graph_handles.py, test_filter_editor_focus.py, test_features_page.py and test_help_tags.py
// (names kept). Where they stand, and a drag with a real pointer: tests\layout\eq\filters-handles.test.ts.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { numberWidth, placeNumbers } from "../../src/screens/eq/filters/values";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { also } from "../kit";
import { openFilters, peak, type Open, type Page } from "./fixture";

const THREE = [peak(1000, 4), peak(100, 3, { q: 2 }), peak(8000, -3, { type: "HSQ", q: 0.7, enabled: false })];

beforeEach(() => {
  boxes.clear();
  closeBubble("say"); // (it is the program's, not the page's)
  // (it takes only a real pointer's)
  vi.spyOn(HTMLElement.prototype, "setPointerCapture").mockImplementation(() => {});
});

afterEach(() => void vi.restoreAllMocks());

/** The EQ graph's plot, 900 x 130 px from the window's corner (jsdom gives everything no size). */
async function handled(o: Open = {}) {
  const w = await openFilters(also, { filters: THREE, ...o });
  const plot = w.guide("eq-graph")!.querySelector<HTMLElement>(".plot")!;
  plot.getBoundingClientRect = () => new DOMRect(0, 0, 900, 130);
  Object.defineProperties(plot, { clientWidth: { value: 900 }, clientHeight: { value: 130 } });
  return { ...w, plot, filters: w.filters };
}
const x = (hz: number) => (Math.log10(hz / 20) / 3) * 900;
const menu = () => document.querySelector<HTMLElement>("[role='menu']");
const rows = () => [...menu()!.querySelectorAll<HTMLElement>("[role^='menuitem']")];
const choose = async (w: Page, n: number, words: string) => {
  await fireEvent.contextMenu(w.handles()[n - 1], { clientX: 10, clientY: 10 });
  await fireEvent.click(rows().find((r) => r.textContent!.trim() === words)!);
  await tick();
};
const columns = (w: Page) => w.c.querySelectorAll(".column").length;

test("handles: right-click shows the filter's type with its check mark, and no On; choosing changes it, and Remove takes the filter away (the sliders and the handles follow)", async () => {
  const w = await handled();
  await fireEvent.contextMenu(w.handles()[0], { clientX: 10, clientY: 10 });
  expect(rows().map((r) => [r.textContent!.trim(), r.ariaChecked === "true"])).toEqual([
    ["Peak", true],
    ["Low shelf", false],
    ["High shelf", false],
    ["Remove", false],
  ]);
  await fireEvent.click(rows()[1]);
  await waitFor(() => expect(menu()).toBeNull());
  expect(w.filters()[0]).toEqual({ ...THREE[0], type: "LSQ" });
  await choose(w, 2, "Remove");
  expect([w.filters().map((f) => f.freq), w.handles().length, columns(w)]).toEqual([[1000, 8000], 2, 2]);
});

test("handles: Remove in a handle's menu says “Removed filter 2” with Undo, and Undo puts that filter back in its place (the sliders and the handles follow)", async () => {
  const w = await handled();
  await choose(w, 2, "Remove");
  await waitFor(() => expect(document.querySelector(".bubble")?.textContent).toContain("Removed filter 2"));
  expect([w.filters().length, w.handles().length]).toEqual([2, 2]);
  await fireEvent.click(document.querySelector(".bubble .undo")!);
  await tick();
  expect([w.filters(), w.handles().length, columns(w)]).toEqual([THREE, 3, 3]);
});

test("a handle's menu closes when the filters change under it", async () => {
  const w = await handled();
  await fireEvent.contextMenu(w.handles()[2], { clientX: 10, clientY: 10 });
  expect(menu()).not.toBeNull();
  w.editing.remove(0);
  await tick();
  expect(menu()).toBeNull();
});

test("handles: the mouse wheel over a handle changes its filter's Q (10 % a notch, up: narrower), its Q box following", async () => {
  const w = await handled();
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    for (let i = 0; i < 2; i++) await fireEvent.wheel(w.handles()[0], { deltaY: -100 });
    expect([w.filters()[0].q, w.value("q", 1), w.eq.held !== null]).toEqual([1.21, "1.21", true]);
    // (the scales fit the EQ again once the wheel stops)
    vi.advanceTimersByTime(500);
    expect(w.eq.held).toBeNull();
    await fireEvent.wheel(w.handles()[0], { deltaY: -100, ctrlKey: true });
    expect(w.filters()[0].q).toBe(1.21);
  } finally {
    vi.useRealTimers();
  }
});

test("handles: a double-click on the EQ graph where there's no handle adds a peak there (Q 1); on a handle it adds none", async () => {
  const w = await handled();
  await fireEvent.dblClick(w.handles()[0], { clientX: x(1000), clientY: 40 });
  expect(w.filters()).toEqual(THREE);
  await fireEvent.dblClick(w.plot, { clientX: x(300), clientY: 65 });
  const added = w.filters()[3];
  expect([w.filters().length, w.handles().length, { ...added, freq: 300 }]).toEqual([4, 4, peak(300, 0)]);
  expect(Math.abs(added.freq - 300)).toBeLessThanOrEqual(1);
});

test("filters: a double-click on the EQ graph adds a filter, and the focus stays on the graph (it went to Add filter)", async () => {
  // (the graph takes no focus in this app: it stays where it was)
  const w = await handled();
  w.guide("graph-view")!.focus();
  await fireEvent.dblClick(w.plot, { clientX: x(300), clientY: 65 });
  expect([w.filters().length, (document.activeElement as HTMLElement).dataset.guide]).toEqual([4, "graph-view"]);
});

test("handles: with no EQ shown, a double-click on the EQ graph begins an EQ by hand with that filter", async () => {
  const w = await handled({ filters: null });
  await fireEvent.dblClick(w.plot, { clientX: x(2500), clientY: 65 });
  expect([w.eq.shown?.id, w.filters().length, w.filters()[0].gain]).toEqual([expect.stringMatching(/^manual#/), 1, 0]);
  expect(Math.abs(w.filters()[0].freq - 2500)).toBeLessThanOrEqual(5);
  // (By hand begins it once its part is there, told how)
  w.eq.showEq(null);
  const began = vi.fn(() => w.eq.showEq({ id: "hand#1", filters: [] }));
  w.editing.beginManual = began;
  await fireEvent.dblClick(w.plot, { clientX: x(300), clientY: 65 });
  expect([began.mock.calls, w.eq.shown?.id, w.filters().length]).toEqual([[["from EQ graph"]], "hand#1", 1]);
});

test("features: Simple shows no handle on the EQ graph, and the EQ stays", async () => {
  const w = await handled({ app: { features: { mode: "simple", on: [], defaults: true, shown: [] } } });
  expect([w.handles().length, w.filters(), w.guide("eq-graph")!.querySelector("path") !== null]).toEqual([0, THREE, true]);
  // (and a double-click does nothing)
  await fireEvent.dblClick(w.plot, { clientX: x(300), clientY: 65 });
  expect(w.filters()).toEqual(THREE);
});

test("help: a graph handle's tooltip names the items of its right-click menu (its type, Remove; no On)", async () => {
  const w = await handled();
  const does = "Drag: freq & gain · Scroll: Q · Right-click: filter type or remove";
  expect(w.handles().map((h) => h.ariaDescription)).toEqual([
    `Filter 1: Peak, 1.00 kHz, +4.0 dB, Q 1\n${does}`,
    `Filter 2: Peak, 100 Hz, +3.0 dB, Q 2\n${does}`,
    `Filter 3: High shelf, 8.00 kHz, -3.0 dB, Q 0.7 (off)\n${does}`,
  ]);
});

test("handles: a drag whose let-go never comes doesn't stop the graph being drawn: once no mouse button is down (half a second on), it's drawn", async () => {
  // (here at the pointer's next move with no button down, or when the handle loses the pointer)
  const w = await handled();
  const [h] = w.handles();
  for (const end of ["move", "lost"] as const) {
    await fireEvent.pointerDown(h, { button: 0, buttons: 1, clientX: 400, clientY: 40 });
    await fireEvent.pointerMove(h, { buttons: 1, clientX: 430, clientY: 50 });
    expect(w.eq.held).not.toBeNull();
    const before = w.filters();
    if (end === "move") await fireEvent.pointerMove(h, { buttons: 0, clientX: 600, clientY: 90 });
    else await fireEvent.lostPointerCapture(h);
    expect([w.eq.held, w.filters() === before]).toEqual([null, true]);
  }
});

test("a click on a handle, or a press with another button, moves nothing; a drag goes no further once another EQ shows", async () => {
  const w = await handled();
  const [h] = w.handles();
  await fireEvent.pointerDown(h, { button: 0, buttons: 1, clientX: 400, clientY: 40 });
  await fireEvent.pointerMove(h, { buttons: 1, clientX: 401, clientY: 41 });
  await fireEvent.pointerUp(h);
  await fireEvent.pointerDown(h, { button: 2, buttons: 2, clientX: 400, clientY: 40 });
  await fireEvent.pointerMove(h, { buttons: 2, clientX: 450, clientY: 60 });
  expect([w.filters(), w.eq.held]).toEqual([THREE, null]);
  await fireEvent.pointerDown(h, { button: 0, buttons: 1, clientX: 400, clientY: 40 });
  await fireEvent.pointerMove(h, { buttons: 1, clientX: 450, clientY: 60 });
  const other = [peak(50, 1)];
  w.eq.showEq({ id: "1#2", filters: other });
  await tick();
  await fireEvent.pointerMove(w.handles()[0], { buttons: 1, clientX: 500, clientY: 70 });
  expect([w.filters(), w.eq.held]).toEqual([other, null]);
});

test("the handles' numbers: over their handle, under it at the plot's top, and none over another or over a handle while there is room, 20 filters close together too", () => {
  const boxesOf = (points: { x: number; y: number }[], width = 900, height = 92) =>
    placeNumbers(points, width, height).map((p, i) => {
      const [cx, cy, half] = [points[i].x + p.x, points[i].y + p.y, numberWidth(i) / 2];
      return { left: cx - half, right: cx + half, top: cy - 6, bottom: cy + 6 };
    });
  expect(placeNumbers([{ x: 100, y: 50 }, { x: 300, y: 4 }], 900, 92).map((p) => Math.sign(p.y))).toEqual([-1, 1]);
  type B = ReturnType<typeof boxesOf>[number];
  const cover = (a: B, b: B) => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
  const dense = {
    spread: Array.from({ length: 20 }, (_, i) => ({ x: 20 + i * 44, y: 46 + 40 * Math.sin(i * 1.7) })),
    pairs: Array.from({ length: 20 }, (_, i) => ({ x: 30 + 85 * Math.floor(i / 2) + (i % 2) * 6, y: 46 + 20 * Math.sin(i) })),
    heap: Array.from({ length: 6 }, (_, i) => ({ x: 400 + i * 9, y: 46 })),
  };
  for (const [name, points] of Object.entries(dense)) {
    const all = boxesOf(points);
    const over = all.flatMap((a, i) => all.slice(i + 1).flatMap((b, k) => (cover(a, b) ? [`${i + 1} and ${i + k + 2}`] : [])));
    expect([name, over, all.every((b) => b.top >= 0 && b.bottom <= 92)]).toEqual([name, [], true]);
  }
});
