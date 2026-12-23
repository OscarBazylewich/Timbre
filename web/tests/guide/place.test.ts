// Where the Guide's parts go, by numbers alone (tour.py's _joined, place_card and _page_to_markers).

import { expect, test } from "vitest";
import { box, disc, EDGE, holesFor, joined, meets, muchLess, pageToMarkers, placeCard, placeShown, type Box } from "../../src/lib/guide/place";

const WIN = { width: 1200, height: 760 };
const CARD = { width: 400, height: 300 };
const NONE = { avoid: [], own: [], pointer: null, markers: [], now: null };
const cardAt = (p: { x: number; y: number }): Box => box(p.x, p.y, CARD.width, CARD.height);

test("lit parts that touch in line are one, others stay apart, one inside another is left out", () => {
  const [a, b] = [box(100, 100, 200, 40), box(102, 143, 199, 40)];
  expect(joined([a, b])).toEqual([{ left: 100, top: 100, right: 301, bottom: 183 }]);
  expect(joined([box(100, 100, 200, 40), box(100, 145, 200, 40)])).toHaveLength(2);
  expect(joined([box(100, 100, 200, 40), box(303, 104, 90, 40)])).toHaveLength(1);
  expect(joined([box(100, 100, 200, 40), box(303, 120, 90, 40)])).toHaveLength(2);
  // (three in a row, given out of order)
  expect(joined([box(0, 0, 50, 20), box(0, 48, 50, 20), box(0, 24, 50, 20)])).toEqual([box(0, 0, 50, 68)]);
  expect(holesFor([box(100, 100, 400, 300), box(120, 120, 50, 20)], WIN)).toEqual([box(94, 94, 412, 312)]);
});

test("a hole has 6 px round its control, stays 2 px inside the window, and a control scrolled away has none", () => {
  expect(holesFor([box(0, 0, 100, 50)], WIN)).toEqual([{ left: 2, top: 2, right: 106, bottom: 56 }]);
  expect(holesFor([{ left: 10, top: 90, right: 60, bottom: 80 }], WIN)).toEqual([]);
});

test("the card goes beside what is lit, else under it, else over it, inside the window", () => {
  const side = placeCard({ ...NONE, card: CARD, win: WIN, lit: [box(100, 100, 200, 60)] });
  expect(side).toEqual({ x: 314, y: 100, cost: 0 });
  const wide = placeCard({ ...NONE, card: CARD, win: WIN, lit: [box(10, 60, 1180, 200)] });
  expect(wide).toEqual({ x: 10, y: 274, cost: 0 });
  const low = placeCard({ ...NONE, card: CARD, win: WIN, lit: [box(10, 500, 1180, 200)] });
  expect(low).toEqual({ x: 10, y: 186, cost: 0 });
  // (nowhere free: inside the window all the same)
  const all = placeCard({ ...NONE, card: CARD, win: WIN, lit: [box(0, 0, 1200, 760)] });
  expect([all.x >= EDGE, all.y >= EDGE, all.cost > 0]).toEqual([true, true, true]);
});

test("the card stays where it is while that is as good, and goes off a control in use, a marker and the pointer", () => {
  const lit = [box(100, 100, 200, 60)];
  const now = { x: 700, y: 400 };
  const place = (o: Partial<Parameters<typeof placeCard>[0]>) => placeCard({ ...NONE, card: CARD, win: WIN, lit, now, ...o });
  expect(place({})).toMatchObject(now);
  const used = box(720, 420, 100, 40);
  expect(meets(cardAt(place({ avoid: [[used, 1]] })), used)).toBe(false);
  expect(meets(cardAt(place({ markers: [{ x: 750, y: 450 }] })), disc({ x: 750, y: 450 }))).toBe(false);
  expect(place({ pointer: { x: 750, y: 450 } })).not.toMatchObject(now);
  // (of two that it can't both keep off, the one that weighs more stays free)
  const [low, high] = [box(0, 0, 1200, 380), box(0, 380, 1200, 380)];
  expect(place({ lit: [], avoid: [[low, 1], [high, 8]] }).y).toBeLessThan(80 + EDGE);
  expect(place({ lit: [], avoid: [[low, 8], [high, 1]] }).y).toBeGreaterThanOrEqual(380);
});

test("the card keeps off all that is lit where it can, however much of what the step asks to keep free it then covers; of the places clear of what is lit, the one that covers the least of that", () => {
  // (a lit row with 8 px too little over it, and the graph under it)
  const [row, graph] = [box(8, 300, 822, 40), box(8, 350, 1184, 310)];
  const place = (o: Partial<Parameters<typeof placeCard>[0]>) => cardAt(placeCard({ ...NONE, card: CARD, win: WIN, lit: [row], ...o }));
  const at = place({ own: [graph] });
  expect([meets(at, row), at.top]).toEqual([false, 452]);
  // (no place is clear of what is lit: both count)
  const all = [box(0, 0, 1200, 760), box(0, 560, 1200, 10)];
  expect(place({ lit: all, own: [box(0, 0, 1200, 380)] }).top).toBeGreaterThanOrEqual(380);
});

test("a smaller card is worth it when it hides fewer markers, or as many and covers far less of the rest", () => {
  const card = (marks: number, rest: number) => marks * 1e8 + rest;
  expect(muchLess(card(1, 0), card(1, 2000))).toBe(true);
  expect(muchLess(card(1, 1900), card(1, 2000))).toBe(false);
  expect(muchLess(card(1, 5000), card(2, 0))).toBe(true);
  expect(muchLess(card(2, 0), card(1, 5000))).toBe(false);
  expect(muchLess(card(1, 0), card(1, 0))).toBe(false);
  expect([muchLess(0, 2000), muchLess(1900, 2000)]).toEqual([true, false]);
});

test("a list goes under its box, over it with no room there, and never out of the window", () => {
  const size = { width: 200, height: 300 };
  expect(placeShown(size, box(50, 100, 150, 32), WIN, { gap: 2 })).toEqual({ x: 50, y: 134 });
  expect(placeShown(size, box(50, 600, 150, 32), WIN, { gap: 2 })).toEqual({ x: 50, y: 298 });
  expect(placeShown(size, box(1100, 100, 80, 32), WIN, { gap: 2 }).x).toBe(992);
  expect(placeShown(size, null, WIN, { gap: 2 })).toEqual({ x: 500, y: 230 });
});

test("the page scrolls to show the most markers, what is lit staying in sight, and no further than it needs", () => {
  const view = box(0, 100, 400, 300);
  const mark = (top: number) => ({ top, height: 30, y: 0.5 });
  const page = { view, at: 0, most: 500, lit: [{ top: 120, height: 40, width: 200 }] };
  // (all in sight already)
  expect(pageToMarkers({ ...page, marks: [mark(150), mark(300)] })).toBeNull();
  // (the second comes into sight with the lit part still whole)
  expect(pageToMarkers({ ...page, marks: [mark(150), mark(380)] })).toBe(18);
  // (it can't: the lit part stays)
  expect(pageToMarkers({ ...page, marks: [mark(150), mark(700)] })).toBeNull();
  // (no marker in sight: 60 % of what is lit is enough)
  expect(pageToMarkers({ ...page, lit: [{ top: 110, height: 250, width: 200 }], marks: [mark(440)] })).toBe(78);
});
