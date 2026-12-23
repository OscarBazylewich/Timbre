// Where "The graph while you edit" floats (eq_page_live.py): in the page's own place, px from its left and top.

import { within } from "./values";

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const LIVE = { w: 560, h: 250 };
/** The smallest you can make it. */
export const LEAST = { w: 320, h: 180 };
/** From the edges of what the page shows. */
const EDGE = 12;
/** Its edges give it a size this far in. */
export const GRIP = 8;
/** What must still show of the filters beside it or under it: about a column. */
const BESIDE = 160;

/** What two boxes have in common. */
export function common(a: Box, b: Box): Box {
  const [x, y] = [Math.max(a.x, b.x), Math.max(a.y, b.y)];
  return { x, y, w: Math.max(0, Math.min(a.x + a.w, b.x + b.w) - x), h: Math.max(0, Math.min(a.y + a.h, b.y + b.h) - y) };
}
const size = ({ w, h }: Box): number => w * h;
export const meet = (a: Box, b: Box): boolean => size(common(a, b)) > 0;

export interface Around {
  /** where it can be put: the page over the Listen bar */
  page: Box;
  /** the graph column, which scrolls */
  stage: Box;
  /** less than ENOUGH_SEEN of the graph is in sight */
  graphAway: boolean;
  /** the graph itself */
  graph: Box | null;
  /** the filters, their control in use, and the Cancel of a job that runs (null: not there, or out of sight) */
  filters: Box | null;
  control: Box | null;
  cancel: Box | null;
  /** Undo changes, which a message tells you to click */
  undo: Box | null;
  /** Adjust the target's window */
  adjust: Box | null;
  /** the place you gave it */
  mine: Box | null;
}

/** The corners of the graph column for a box of that size, the best first: those clear of Adjust's window, else the one
 * that covers it the least. */
function corners(stage: Box, { w, h }: { w: number; h: number }, adjust: Box | null): Box[] {
  const [left, right] = [stage.x + EDGE, stage.x + stage.w - EDGE - w];
  const [top, bottom] = [stage.y + EDGE, stage.y + stage.h - EDGE - h];
  const all = [[right, top], [right, bottom], [left, top], [left, bottom]].map(([x, y]): Box => ({ x, y, w, h }));
  if (!adjust) return all;
  const clear = all.filter((p) => !meet(p, adjust));
  return clear.length ? clear : [all.reduce((a, b) => (size(common(b, adjust)) < size(common(a, adjust)) ? b : a))];
}

/** Its place now, or null where it doesn't show: the graph in sight, neither the filters nor Adjust's window there, no
 * room, or over the Cancel of a job. */
export function placeOf(at: Around): Box | null {
  const { page, stage, mine, adjust, control, undo } = at;
  const seen = (box: Box | null) => (box && meet(box, stage) ? common(box, stage) : null);
  const [filters, graph] = [seen(at.filters), seen(at.graph)];
  const graphUnder = adjust !== null && graph !== null && size(common(graph, adjust)) * 2 >= size(graph);
  if (!(at.graphAway || graphUnder) || !(filters || adjust)) return null;
  let place: Box;
  if (mine) {
    if (page.w < LEAST.w || page.h < LEAST.h) return null;
    const [w, h] = [Math.min(Math.max(mine.w, LEAST.w), page.w), Math.min(Math.max(mine.h, LEAST.h), page.h)];
    const fit = (v: number, from: number, room: number) => within(v, { min: from, max: from + room });
    place = { x: fit(mine.x, page.x, page.w - w), y: fit(mine.y, page.y, page.h - h), w, h };
  } else {
    const [w, h] = [Math.min(LIVE.w, stage.w - 2 * EDGE), LIVE.h];
    const roomy = stage.w >= w + 2 * EDGE + BESIDE || stage.h >= h + 2 * EDGE + BESIDE;
    if (w < LEAST.w || stage.h < h + 3 * EDGE || !roomy) return null;
    const places = corners(stage, { w, h }, adjust);
    // (clear of the filters if it can be; else of the control in use and Undo changes; else of the control only; else
    // the same two at its smallest size. Of several, where it covers the fewest rows of the filters)
    const covers = (p: Box) => (filters ? common(p, filters) : { w: 0, h: 0 });
    const rows = (p: Box) => (covers(p).w ? covers(p).h : 0);
    const fewest = (of: Box[]) => (of.length ? of.reduce((a, b) => (rows(b) < rows(a) ? b : a)) : undefined);
    const clear = (of: Box[]) => {
      const free = control ? of.filter((p) => !meet(p, control)) : of;
      return fewest(undo ? free.filter((p) => !meet(p, undo)) : free) ?? fewest(free);
    };
    place =
      places.find((p) => !filters || !meet(p, filters)) ??
      clear(places) ??
      clear(corners(stage, LEAST, adjust)) ??
      fewest(places)!;
  }
  return at.cancel && meet(place, at.cancel) ? null : place;
}

/** The edges under a point of a box of that size: "" (none), or of "l" or "r", then "t" or "b". */
export function edgesAt(x: number, y: number, { w, h }: { w: number; h: number }): string {
  return (x < GRIP ? "l" : x >= w - GRIP ? "r" : "") + (y < GRIP ? "t" : y >= h - GRIP ? "b" : "");
}
export const CURSORS: Readonly<Record<string, string>> = {
  l: "ew-resize",
  r: "ew-resize",
  t: "ns-resize",
  b: "ns-resize",
  lt: "nwse-resize",
  rb: "nwse-resize",
  rt: "nesw-resize",
  lb: "nesw-resize",
};

/** Its place after a drag by dx, dy: moved (edges ""), or those edges moved; never out of the page, never smaller than
 * LEAST. */
export function dragged(edges: string, from: Box, dx: number, dy: number, page: Box): Box {
  const [right, bottom] = [page.x + page.w, page.y + page.h];
  if (!edges) {
    const x = within(from.x + dx, { min: page.x, max: Math.max(page.x, right - from.w) });
    const y = within(from.y + dy, { min: page.y, max: Math.max(page.y, bottom - from.h) });
    return { ...from, x, y };
  }
  let [x0, y0, x1, y1] = [from.x, from.y, from.x + from.w, from.y + from.h];
  if (edges.includes("l")) x0 = Math.min(Math.max(x0 + dx, page.x), x1 - LEAST.w);
  if (edges.includes("r")) x1 = Math.max(Math.min(x1 + dx, right), x0 + LEAST.w);
  if (edges.includes("t")) y0 = Math.min(Math.max(y0 + dy, page.y), y1 - LEAST.h);
  if (edges.includes("b")) y1 = Math.max(Math.min(y1 + dy, bottom), y0 + LEAST.h);
  return { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
}
