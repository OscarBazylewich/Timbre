// The handles on the EQ graph as Edge lays them out: on their own curves, their numbers, and drags with a real pointer.
// Ported from tests\eq_screen\test_eq_graph_handles.py (names kept).

import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { drawnAgain, dragBy, laidOut, meets, middle, putBack, rect, SIZES, type Laid } from "../../eq-filters/laid";
import { many, peak } from "../../eq-filters/fixture";
import { computed, nextFrame } from "../drawn";

afterEach(putBack);

const plotOf = (w: Laid) => w.guide("eq-graph")!.querySelector<HTMLElement>(".plot")!;
const range = (w: Laid) => Math.max(...w.marks("eq-graph"));
/** Where a frequency and a dB are on the EQ graph, by its own marks. */
function placeOf(w: Laid, hz: number, db: number) {
  const plot = plotOf(w);
  const r = rect(plot);
  const [left, top, width, height] = [r.left + plot.clientLeft, r.top + plot.clientTop, plot.clientWidth, plot.clientHeight];
  const marks = [...plot.parentElement!.querySelectorAll<HTMLElement>(".axis-y .num")];
  const [a, b] = [marks[0], marks.at(-1)!];
  const [ya, yb, va, vb] = [middle(a).y, middle(b).y, Number(a.textContent), Number(b.textContent)];
  return {
    x: left + (Math.log10(hz / 20) / 3) * width,
    y: marks.length > 1 ? ya + ((db - va) / (vb - va)) * (yb - ya) : top + height / 2,
  };
}
const numberOf = (h: HTMLElement) => rect(h.querySelector(".number")!);
const near = (a: number, b: number, by: number) => Math.abs(a - b) <= by;

test("handles: one per filter of the EQ shown, on its own curve at its frequency (a shelf half way up: half its gain), numbered as in the sliders; a switched-off one drawn hollow", async () => {
  const w = await laidOut(1200, 760, {
    filters: [peak(1000, 4), peak(100, 6, { type: "LSQ" }), peak(8000, -3, { type: "HSQ", enabled: false })],
  });
  const wanted = [[1000, 4], [100, 3], [8000, -1.5]].map(([hz, db]) => placeOf(w, hz, db));
  const seen = w.handles().map((h, i) => {
    const m = middle(h);
    return [h.querySelector(".number")!.textContent!.trim(), near(m.x, wanted[i].x, 1), near(m.y, wanted[i].y, 1.5)];
  });
  expect(seen).toEqual([["1", true, true], ["2", true, true], ["3", true, true]]);
  const fill = (h: HTMLElement) => getComputedStyle(h, "::before").backgroundColor;
  expect(w.handles().map(fill)).toEqual(["var(--g-eq)", "var(--g-eq)", "var(--bg)"].map((c) => computed(c)));
});

test("every handle's number in sight on the EQ graph (112 px high): over its handle, or under it when the graph's top would cut it off (a filter at the top of the scale), as it's dragged up and back down too", async () => {
  const w = await laidOut(1200, 760, { filters: [peak(1000, 2), peak(9850, 8, { q: 5 })] });
  const placed = () => {
    const plot = rect(plotOf(w));
    return w.handles().map((h) => {
      const n = numberOf(h);
      return [n.top >= plot.top - 0.5 && n.bottom <= plot.bottom + 0.5, n.top + n.height / 2 > middle(h).y];
    });
  };
  // (the first at the scale's top: the scale stays while a handle is held)
  w.eq.hold();
  const top = range(w);
  const start = placed();
  w.editing.change(0, { gain: 40 });
  await drawnAgain();
  const up = placed();
  w.editing.change(0, { gain: 2 });
  await drawnAgain();
  expect(top).toBeGreaterThan(0);
  expect([start[0], up[0], placed()[0]]).toEqual([[true, false], [true, true], [true, false]]);
  expect([...start, ...up].every(([inside]) => inside)).toBe(true);
});

test("no handle's number covers another number or a handle, at each window size, with 20 filters", async () => {
  const w = await laidOut(1200, 760, { filters: many(20) });
  for (const [width, height] of SIZES) {
    await w.size(width, height);
    const plot = rect(plotOf(w));
    const numbers = w.handles().map(numberOf);
    const over = numbers.flatMap((a, i) => numbers.slice(i + 1).flatMap((b, k) => (meets(a, b) ? [`${i + 1}, ${i + k + 2}`] : [])));
    // (a handle as it is drawn: an 11 px dot in the middle of its larger place for the pointer)
    const dots = w.handles().map(middle).map(({ x, y }) => new DOMRect(x - 5, y - 5, 10, 10));
    over.push(...numbers.flatMap((a, i) => dots.flatMap((b, k) => (meets(a, b) ? [`${i + 1} over handle ${k + 1}`] : []))));
    const outside = numbers.filter((n) => n.top < plot.top - 1 || n.bottom > plot.bottom + 1).length;
    expect([width, height, over, outside]).toEqual([width, height, [], 0]);
  }
});

test("handles: dragged with the mouse, a filter's frequency and gain follow it (the sliders and numbers too) while the same handle stays in hand and the scale stays put (a draw asked for meanwhile, e.g. curves loaded in the background, waits); let go, the graph is drawn again with it there", async () => {
  const w = await laidOut(1200, 760, { filters: [peak(1000, 4), peak(100, 3)] });
  const [h] = w.handles();
  const seen: { held: boolean; same: boolean; scale: number; off: number; box: string }[] = [];
  const watch = (e: PointerEvent) => {
    if (!w.eq.held) return;
    const [m, f] = [middle(w.handles()[0]), w.filters()[0]];
    seen.push({
      held: h.classList.contains("held"),
      same: w.handles()[0] === h,
      scale: range(w),
      off: Math.max(Math.abs(m.x - e.clientX), Math.abs(m.y - e.clientY)),
      box: `${w.value("freq", 1)} ${w.value("gain", 1)}`,
    });
    expect(seen.at(-1)!.box).toBe(`${f.freq} ${f.gain >= 0 ? "+" : ""}${f.gain.toFixed(1)}`);
    // (curves loaded in the background)
    if (seen.length === 4) void w.eq.loadCurves();
  };
  const top = range(w);
  const to = placeOf(w, 1585, 1);
  const from = middle(h);
  // (seen once the page has drawn the move)
  const later = (e: PointerEvent) => void nextFrame().then(() => watch(e));
  document.addEventListener("pointermove", later);
  await dragBy(h, to.x - from.x, to.y - from.y);
  document.removeEventListener("pointermove", later);
  await drawnAgain();
  const f = w.filters()[0];
  expect([near(f.freq, 1585, 25), near(f.gain, 1, 0.2)]).toEqual([true, true]);
  expect(seen.length).toBeGreaterThan(2);
  expect(seen.every((s) => s.same && s.scale === top)).toBe(true);
  expect(w.eq.held).toBeNull();
  const m = middle(w.handles()[0]);
  const at = placeOf(w, f.freq, f.gain);
  expect([near(m.x, at.x, 1), near(m.y, at.y, 1.5)]).toEqual([true, true]);
});

test("with 30 filters, a press on a handle, or a right-click on it, brings its filter's column whole into sight beside the dB (it was far to the side); the page doesn't move, and a column in sight already stays where it is", async () => {
  const w = await laidOut(1200, 760, { filters: many(30) });
  await w.scrolled(60);
  const strip = w.strip!;
  /** Is the column whole in sight, and how far is it from the dB? */
  const column = (n: number) => {
    const [col, view, labels] = [w.c.querySelectorAll(".column")[n - 1], strip, strip.querySelector(".labels")!].map(rect);
    return [col.left >= labels.right - 0.5 && col.right <= view.right + 0.5, Math.round(col.left - labels.right)];
  };
  const seen: unknown[] = [column(22)[0]];
  await userEvent.click(w.handles()[21], { force: true });
  seen.push(column(22), w.stage.scrollTop);
  const at = strip.scrollLeft;
  await userEvent.click(w.handles()[23], { force: true });
  seen.push(column(24)[0], strip.scrollLeft === at);
  await userEvent.click(w.handles()[1], { button: "right" });
  await drawnAgain();
  seen.push(document.querySelectorAll("[role='menu']").length, column(2), w.stage.scrollTop);
  expect(seen).toEqual([false, [true, 0], 60, true, true, 1, [true, 0], 60]);
});

test("a press on a handle with the filters closed scrolls nothing", async () => {
  const w = await laidOut(1200, 760, { filters: many(30), open: false });
  await userEvent.click(w.handles()[21], { force: true });
  w.guide<HTMLDetailsElement>("filters-fold")!.open = true;
  await drawnAgain();
  expect([w.strip!.scrollLeft, w.stage.scrollTop]).toEqual([0, 0]);
});

test("a handle dragged out of the graph stops at the limits of an edit and of the scale; a shelf's gain is twice how high its handle stands", async () => {
  const w = await laidOut(1200, 760, { filters: [peak(1000, 4), peak(200, 0, { type: "LSQ" })] });
  const top = range(w);
  await dragBy(w.handles()[0], 700, 0);
  expect(w.filters()[0].freq).toBe(20000);
  await dragBy(w.handles()[0], -1150, 0);
  expect(w.filters()[0].freq).toBe(20);
  await w.eq.loadCurves();
  await drawnAgain();
  const to = placeOf(w, 200, -2);
  const from = middle(w.handles()[1]);
  await dragBy(w.handles()[1], 0, to.y - from.y);
  expect([top > 0, near(w.filters()[1].gain, -4, 0.4), w.filters()[1].freq]).toEqual([true, true, 200]);
});

test("a handle's menu opens at the pointer and stays in the window, the smallest too; its keys choose", async () => {
  const w = await laidOut(680, 420, { filters: [peak(1000, 4), peak(17000, 3)] });
  await w.scrolled(200);
  await userEvent.click(w.handles()[1], { button: "right" });
  await drawnAgain();
  const menu = rect(document.querySelector("[role='menu']")!);
  expect([menu.left >= 0, menu.right <= innerWidth, menu.top >= 0, menu.bottom <= innerHeight]).toEqual(Array(4).fill(true));
  await userEvent.keyboard("{ArrowDown}{ArrowDown}{Enter}");
  expect(w.filters()[1].type).not.toBe("PK");
  expect(document.querySelector("[role='menu']")).toBeNull();
});

test("the mouse wheel over a handle turns its Q and scrolls nothing", async () => {
  const w = await laidOut(680, 420, { filters: [peak(1000, 4), peak(100, 3)] });
  await w.scrolled(200);
  const before = w.stage.scrollTop;
  await userEvent.wheel(w.handles()[0], { delta: { y: -100 } });
  await drawnAgain();
  expect(w.filters()[0].q).toBeGreaterThan(1);
  expect(w.stage.scrollTop).toBe(before);
});

test("in a contrast theme a handle keeps the EQ's colour, and one that is off stays hollow", async () => {
  await page.viewport(1200, 760);
  const w = await laidOut(1200, 760, { filters: [peak(1000, 4), peak(100, 3, { enabled: false })] });
  await commands.forcedColors(true);
  await drawnAgain();
  const [on, off] = w.handles().map((h) => getComputedStyle(h, "::before").backgroundColor);
  expect([on === off, getComputedStyle(w.handles()[1], "::before").borderTopWidth]).toEqual([false, "2px"]);
});
