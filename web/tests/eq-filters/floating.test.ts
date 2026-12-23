// "The graph while you edit": where place.ts puts it, and that its tick box and its place are kept. Ported from
// tests\eq_screen\test_live_graph.py, test_live_graph_place.py and test_live_graph_cancel.py. The graph itself, with a
// real page around it: tests\layout\eq\filters-floating.test.ts.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { beforeEach, expect, test } from "vitest";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { CURSORS, dragged, edgesAt, LEAST, LIVE, meet, placeOf, type Around, type Box } from "../../src/screens/eq/filters/place";
import { savesDone } from "../../src/screens/main/settings/saves";
import { argsOf } from "../eq/fixture";
import { also, cmdError } from "../kit";
import { openFilters } from "./fixture";

beforeEach(() => closeBubble("say"));

const box = (x: number, y: number, w: number, h: number): Box => ({ x, y, w, h });
/** The page at 1200 x 760: the graph column 872 px wide, the filters scrolled in under it. */
const around = (o: Partial<Around> = {}): Around => ({
  page: box(0, 0, 1200, 650),
  stage: box(0, 0, 872, 650),
  graphAway: true,
  graph: box(24, -400, 824, 300),
  filters: box(24, 150, 824, 500),
  control: null,
  cancel: null,
  undo: null,
  adjust: null,
  mine: null,
  ...o,
});

test("the floating graph shows only with the graph out of sight and the filters in sight", () => {
  expect(placeOf(around())).toMatchObject(LIVE);
  expect(placeOf(around({ graphAway: false }))).toBeNull();
  expect(placeOf(around({ filters: null }))).toBeNull();
  expect(placeOf(around({ filters: box(24, 700, 824, 500) }))).toBeNull();
});

test("it goes at the top right, clear of the filters if it can be, else of the control in use", () => {
  const top = box(300, 12, 560, 250);
  const bottom = box(300, 388, 560, 250);
  expect(placeOf(around())).toEqual(top);
  // (the filters over the lower half only; over the upper half only)
  expect(placeOf(around({ filters: box(24, 300, 824, 600) }))).toEqual(top);
  expect(placeOf(around({ filters: box(24, -200, 824, 560) }))).toEqual(bottom);
  // (the control in use under the first place; under both at the right)
  expect(placeOf(around({ filters: box(24, 0, 824, 650), control: box(400, 100, 32, 194) }))).toEqual(bottom);
  expect(placeOf(around({ filters: box(24, 0, 824, 650), control: box(700, 100, 32, 400) }))!.x).toBe(12);
});

test("it makes way for Undo changes, which a message names: clear of it and of the control in use where it can be, else of the control, where it covers the fewest rows; a place you gave it stays", () => {
  const undo = box(729, 102, 119, 32);
  const filters = box(24, 94, 824, 503);
  expect(placeOf(around({ filters }))).toEqual(box(300, 12, 560, 250));
  // (at the bottom right it covered nearly all of the sliders)
  expect(placeOf(around({ filters, undo }))).toEqual(box(12, 12, 560, 250));
  // (the slider of the first filter in use; one at the bottom right; one that each place clear of the button covers)
  expect(placeOf(around({ filters, undo, control: box(236, 190, 32, 194) }))).toEqual(box(300, 388, 560, 250));
  expect(placeOf(around({ filters, undo, control: box(600, 400, 32, 194) }))).toEqual(box(12, 12, 560, 250));
  expect(placeOf(around({ filters, undo: box(400, 102, 119, 32), control: box(400, 400, 32, 194) }))).toEqual(box(300, 12, 560, 250));
  // (clear of the filters is best, wherever the button is; the button scrolled away is in nobody's way)
  expect(placeOf(around({ filters: box(24, -200, 824, 560), undo }))).toEqual(box(300, 388, 560, 250));
  const away = around({ filters: box(24, -60, 824, 503) });
  expect(placeOf(away)).toEqual(box(300, 388, 560, 250));
  expect(placeOf({ ...away, undo: box(729, -52, 119, 32) })).toEqual(placeOf(away));
  expect(placeOf(around({ filters, undo, mine: box(500, 20, 560, 250) }))).toEqual(box(500, 20, 560, 250));
});

test("with no corner clear of the control in use at its own size, it takes its smallest size in a corner that is, clear of Undo changes too where it can be", () => {
  // (the graph column of a 1920 x 1200 laptop at 175 %)
  const low = { page: box(0, 0, 1077, 378), stage: box(0, 0, 777, 378), filters: box(16, 60, 745, 503) };
  const control = box(340, 150, 60, 28);
  const { w, h } = LEAST;
  expect(placeOf(around({ ...low, control }))).toEqual(box(445, 12, w, h));
  expect(placeOf(around({ ...low, control, undo: box(640, 70, 119, 32) }))).toEqual(box(12, 12, w, h));
  expect(placeOf(around({ ...low, control: box(300, 150, 60, 28), undo: box(640, 70, 119, 32) }))).toEqual(box(445, 186, w, h));
  // (each corner clear of the control is over the button)
  expect(placeOf(around({ ...low, control: box(300, 60, 60, 260), undo: box(400, 170, 360, 32) }))).toEqual(box(445, 12, w, h));
  // (clear of the control at its own size: that size)
  expect(placeOf(around({ ...low, control: box(40, 150, 60, 28) }))).toEqual(box(205, 12, LIVE.w, LIVE.h));
  // (no corner clear of it at any size: its own size)
  expect(placeOf(around({ ...low, control: box(20, 60, 740, 280) }))).toMatchObject(LIVE);
  // (clear of Adjust the target's window too)
  expect(placeOf(around({ ...low, control, adjust: box(420, 60, 350, 300) }))).toEqual(box(12, 12, w, h));
});

test("too little room: it doesn't show, rather than hide the filters", () => {
  // (the window's smallest size)
  expect(placeOf(around({ stage: box(0, 0, 380, 311), page: box(0, 0, 680, 311) }))).toBeNull();
  expect(placeOf(around({ stage: box(0, 0, 872, 280) }))).toBeNull();
});

test("never over the Cancel of a job that runs; there again when the job is over", () => {
  const cancel = box(700, 40, 90, 32);
  expect(placeOf(around({ cancel }))).toBeNull();
  expect(placeOf(around({ cancel: box(1000, 40, 90, 32) }))).not.toBeNull();
  expect(placeOf(around())).not.toBeNull();
});

test("Adjust the target's window over the graph brings it, clear of the window, the filters in sight or not", () => {
  const adjust = box(250, 60, 520, 300);
  const seen = around({ graphAway: false, graph: box(24, 100, 824, 250), filters: null });
  expect(placeOf(seen)).toBeNull();
  const place = placeOf({ ...seen, adjust })!;
  expect([meet(place, adjust), place.y]).toEqual([false, 388]);
  // (the window away from the graph takes it away)
  expect(placeOf({ ...seen, adjust: box(880, 60, 300, 300) })).toBeNull();
});

test("your place is used as you left it, and inside a smaller page", () => {
  expect(placeOf(around({ mine: box(40, 80, 400, 200) }))).toEqual(box(40, 80, 400, 200));
  expect(placeOf(around({ mine: box(5000, 5000, 9000, 9000) }))).toEqual(box(0, 0, 1200, 650));
  expect(placeOf(around({ mine: box(5000, 5000, 400, 200) }))).toEqual(box(800, 450, 400, 200));
  expect(placeOf(around({ mine: box(0, 0, 400, 200), page: box(0, 0, 300, 650) }))).toBeNull();
});

test("dragged by its head it moves, by an edge or a corner it gets that size, inside the page and never smaller than its smallest", () => {
  const page = box(0, 0, 1200, 650);
  const from = box(300, 12, 560, 250);
  expect(dragged("", from, -150, 60, page)).toEqual(box(150, 72, 560, 250));
  expect(dragged("", from, 5000, -5000, page)).toEqual(box(640, 0, 560, 250));
  expect(dragged("rb", from, -90, 70, page)).toEqual(box(300, 12, 470, 320));
  expect(dragged("l", from, 2000, 0, page)).toEqual(box(860 - LEAST.w, 12, LEAST.w, 250));
  expect(dragged("lt", from, -5000, -5000, page)).toEqual(box(0, 0, 860, 262));
  expect(dragged("b", from, 0, -5000, page)).toEqual(box(300, 12, 560, LEAST.h));
  const edges = [[2, 2], [280, 2], [558, 2], [2, 100], [280, 100], [558, 100], [2, 248], [280, 248], [558, 248]];
  expect(edges.map(([x, y]) => edgesAt(x, y, LIVE))).toEqual(["lt", "t", "rt", "l", "", "r", "lb", "b", "rb"]);
  expect(Object.keys(CURSORS).sort()).toEqual(["b", "l", "lb", "lt", "r", "rb", "rt", "t"]);
});

test("Show the graph while you edit is kept, and shown as it was left the next time", async () => {
  const w = await openFilters(also);
  const tick1 = () => w.guide<HTMLInputElement>("live-graph-on")!;
  expect(tick1().checked).toBe(true);
  await fireEvent.click(tick1());
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([{ key: "live_graph", value: false }]));
  expect([tick1().checked, w.editing.live]).toEqual([false, false]);
});

test("the tick box and the place kept from before are the ones shown; a place that isn't one is left out", async () => {
  const ui = { live_graph: false, live_graph_place: [40, 80, 400, 200] } as unknown as AppState["ui"];
  const w = await openFilters(also, { app: { ui } });
  expect([w.editing.live, w.editing.place]).toEqual([false, box(40, 80, 400, 200)]);
  w.editing.setPlace(null);
  await waitFor(() => expect(argsOf("app_set_ui")).toEqual([{ key: "live_graph_place", value: null }]));
  w.unmount();
  const other = await openFilters(also, { app: { ui: { live_graph_place: [1, null, "3"] } as unknown as AppState["ui"] } });
  expect([other.editing.live, other.editing.place]).toEqual([true, null]);
});

test("a restore or a move of the files waits for the tick box, the place and the graph's view that are on their way", async () => {
  const w = await openFilters(also);
  const seen: unknown[] = [];
  for (const save of [() => w.editing.setLive(false), () => w.editing.setPlace(box(40, 80, 400, 200)), () => w.eq.setView({ y: "50" })]) {
    let answer = () => {};
    also({ app_set_ui: () => new Promise<null>((r) => (answer = () => r(null))) });
    const before = argsOf("app_set_ui").length;
    save();
    await waitFor(() => expect(argsOf("app_set_ui").length).toBe(before + 1));
    let done = false;
    const waited = savesDone().then(() => (done = true));
    await new Promise((r) => setTimeout(r));
    seen.push(done);
    answer();
    await waited;
  }
  expect(seen).toEqual([false, false, false]);
});

test("a tick box that couldn't be kept is said", async () => {
  const w = await openFilters(also);
  also({
    app_set_ui: () => {
      throw cmdError("words", "Couldn't save settings: the disk is full");
    },
  });
  w.editing.setLive(false);
  await tick();
  await waitFor(() => expect(document.querySelector(".bubble")?.textContent).toContain("the disk is full"));
});
