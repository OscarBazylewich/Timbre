// Where the Guide's parts go (tour.py's _joined, _holes, place_card, _page_to_markers): numbers in, numbers out. All
// in px of the window.

export interface Point {
  x: number;
  y: number;
}
export interface Box {
  left: number;
  top: number;
  right: number;
  bottom: number;
}
export interface Size {
  width: number;
  height: number;
}

/** the room round a lit control */
const PAD = 6;
/** two lit parts whose sides are this close, and that are this near, are one */
const JOIN = 8;
const NEAR = 4;
/** what the Guide shows keeps this far from the window's edges */
export const EDGE = 8;
/** from a lit part to the card */
const CARD_GAP = 14;
/** a marker's disc with its outline, and the room the card leaves round it */
export const MARK_R = 13;
const MARK_GAP = 3;
/** a marker's control shows this far from the page's top and bottom, or this much of a tall one */
const MARK_EDGE = 8;
const MARK_STRIP = 60;
const MARK_COST = 1e8;

export const box = (left: number, top: number, width: number, height: number): Box => ({
  left,
  top,
  right: left + width,
  bottom: top + height,
});
export const width = (b: Box): number => b.right - b.left;
export const height = (b: Box): number => b.bottom - b.top;
export const middle = (b: Box): Point => ({ x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 });
export const grown = (b: Box, by: number): Box => ({
  left: b.left - by,
  top: b.top - by,
  right: b.right + by,
  bottom: b.bottom + by,
});
export const cut = (a: Box, b: Box): Box => ({
  left: Math.max(a.left, b.left),
  top: Math.max(a.top, b.top),
  right: Math.min(a.right, b.right),
  bottom: Math.min(a.bottom, b.bottom),
});
export const round = (a: Box, b: Box): Box => ({
  left: Math.min(a.left, b.left),
  top: Math.min(a.top, b.top),
  right: Math.max(a.right, b.right),
  bottom: Math.max(a.bottom, b.bottom),
});
export const holds = (a: Box, b: Box): boolean =>
  a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom;
export const meets = (a: Box, b: Box): boolean =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
const shared = (a: Box, b: Box): number => (meets(a, b) ? width(cut(a, b)) * height(cut(a, b)) : 0);
export const disc = ({ x, y }: Point, more = 0): Box => grown({ left: x, top: y, right: x, bottom: y }, MARK_R + more);
const clamp = (v: number, low: number, high: number): number => Math.max(low, Math.min(v, high));

/** Lit parts that touch or almost touch side by side, or one over the other, with their sides in line: one part (as
 * two, their round corners met in a notch). */
export function joined(parts: readonly Box[]): Box[] {
  const out = [...parts];
  for (let i = 0; i < out.length; i++) {
    for (let j = i + 1; j < out.length; j++) {
      const [a, b] = [out[i], out[j]];
      const stacked =
        Math.abs(a.left - b.left) <= JOIN &&
        Math.abs(a.right - b.right) <= JOIN &&
        a.top <= b.bottom + NEAR &&
        b.top <= a.bottom + NEAR;
      const beside =
        Math.abs(a.top - b.top) <= JOIN &&
        Math.abs(a.bottom - b.bottom) <= JOIN &&
        a.left <= b.right + NEAR &&
        b.left <= a.right + NEAR;
      if (!stacked && !beside) continue;
      out[i] = round(a, b);
      out.splice(j, 1);
      i = -1;
      break;
    }
  }
  return out;
}

/** The lit holes for these controls: padded, inside the window, none inside another. */
export function holesFor(controls: readonly Box[], win: Size): Box[] {
  const room = grown(box(0, 0, win.width, win.height), -2);
  let out: Box[] = [];
  for (const c of controls) {
    if (width(c) <= 0 || height(c) <= 0) continue;
    const hole = cut(grown(c, PAD), room);
    if (width(hole) <= 4 || height(hole) <= 4 || out.some((h) => holds(h, hole))) continue;
    out = [...out.filter((h) => !holds(hole, h)), hole];
  }
  return joined(out);
}

export interface CardPlace {
  card: Size;
  win: Size;
  lit: readonly Box[];
  /** what the demo uses, each with its weight */
  avoid: readonly (readonly [Box, number])[];
  /** more that the step asks to keep free */
  own: readonly Box[];
  pointer: Point | null;
  markers: readonly Point[];
  /** where the card is; null: it may go anywhere */
  now: Point | null;
}

/** Where the card covers least: of what is lit (3 times), of what the demo uses and of the pointer (4 times); before
 * all that, of the markers. What the step asks to keep free only chooses between places clear of all that is lit; with
 * none it counts once. Beside, under and over each lit part, then round the window's edges, then round each
 * marker. It stays where it is while that is as good. */
export function placeCard({ card, win, lit, avoid, own, pointer, markers, now }: CardPlace): Point & { cost: number } {
  const at = (x: number, y: number): Box =>
    box(
      Math.max(EDGE, Math.min(x, win.width - card.width - EDGE)),
      Math.max(EDGE, Math.min(y, win.height - card.height - EDGE)),
      card.width,
      card.height,
    );
  const drawn = pointer && box(pointer.x - 12, pointer.y - 10, 76, 52);
  const marks = markers.map((p) => disc(p, MARK_GAP));
  const cost = (r: Box): number => {
    let sum = 0;
    for (const h of lit) sum += shared(r, h) * 3;
    const each = sum ? 1 : 0.001;
    for (const o of own) sum += shared(r, o) * each;
    for (const [a, weight] of avoid) sum += shared(r, a) * weight;
    for (const m of marks) if (meets(r, m)) sum += MARK_COST;
    return drawn ? sum + shared(r, drawn) * 4 : sum;
  };
  const across = [1, 0, 0.5].map((part) => EDGE + (win.width - card.width - 2 * EDGE) * part);
  const down = [1, 0, 0.5].map((part) => EDGE + (win.height - card.height - 2 * EDGE) * part);
  const tries: [number, number][] = [];
  for (const h of lit) {
    const [right, left] = [h.right + CARD_GAP, h.left - CARD_GAP - card.width];
    tries.push([right, h.top], [left, h.top], [h.left, h.bottom + CARD_GAP], [h.left, h.top - CARD_GAP - card.height]);
    tries.push([right, h.bottom - card.height], [left, h.bottom - card.height]);
  }
  for (const y of down) for (const x of across) tries.push([x, y]);
  for (const m of marks) {
    for (const x of [m.right, m.left - card.width]) for (const y of down) tries.push([x, y]);
    for (const y of [m.bottom, m.top - card.height]) for (const x of across) tries.push([x, y]);
  }
  let best = at(...tries[0]);
  let least = Infinity;
  for (const t of tries) {
    const r = at(...t);
    const c = cost(r);
    if (c < least) [best, least] = [r, c];
    if (c === 0) break;
  }
  if (now) {
    const stay = at(now.x, now.y);
    if (cost(stay) <= least) [best, least] = [stay, cost(stay)];
  }
  return { x: Math.round(best.left), y: Math.round(best.top), cost: least };
}

/** Is a smaller card worth it, by placeCard's costs: it hides fewer markers, or as many and covers less than a tenth
 * of the rest. */
export function muchLess(cost: number, than: number): boolean {
  const [now, was] = [cost, than].map((c) => Math.floor(c / MARK_COST));
  return now < was || (now === was && cost % MARK_COST < (than % MARK_COST) * 0.1);
}

/** Where a list, a menu or a window goes: under its control (over it with no room), or in the middle. `side`: at the
 * window's left, the card's room at its right. */
export function placeShown(size: Size, near: Box | null, win: Size, o: { side?: boolean; gap: number }): Point {
  const inside = (x: number, y: number): Point => ({
    x: clamp(x, EDGE, Math.max(EDGE, win.width - size.width - EDGE)),
    y: clamp(y, EDGE, Math.max(EDGE, win.height - size.height - EDGE)),
  });
  if (!near) return inside(o.side ? 16 : (win.width - size.width) / 2, (win.height - size.height) / 2);
  const [under, over] = [near.bottom + o.gap, near.top - o.gap - size.height];
  const y = under + size.height <= win.height - EDGE || over < EDGE ? under : over;
  return inside(o.side ? 16 : near.left, y);
}

export interface MarkedPage {
  /** what the page shows of itself */
  view: Box;
  at: number;
  most: number;
  /** the markers' controls, where they are now: the top, the height, how far down the marker is on it (0 to 1) */
  marks: readonly { top: number; height: number; y: number }[];
  /** what the step lights: the top, the height, the width in the view */
  lit: readonly { top: number; height: number; width: number }[];
}

/** Where a page scrolls so that the most of its markers show, or null: it stays. What is lit stays as much in sight
 * as it is; when no marker shows that way, 60 % of it does (approved by the owner, 2026-11-23). */
export function pageToMarkers({ view, at, most, marks, lit }: MarkedPage): number | null {
  if (height(view) < 2 * MARK_R) return null;
  const litAt = (by: number): number =>
    lit.reduce(
      (sum, l) => sum + Math.max(0, Math.min(l.top - by + l.height, view.bottom) - Math.max(l.top - by, view.top)) * l.width,
      0,
    );
  const shownAt = (by: number): number =>
    marks.filter((m) => {
      const top = m.top - by;
      const [a, b] = [Math.max(top, view.top), Math.min(top + m.height, view.bottom)];
      const y = a + (b - a) * m.y;
      const seen = Math.min(top + m.height, view.bottom - MARK_EDGE) - Math.max(top, view.top + MARK_EDGE);
      return b - a >= 2 && y - MARK_R >= view.top && y + MARK_R <= view.bottom && seen >= Math.min(m.height, MARK_STRIP);
    }).length;
  const litNow = litAt(0);
  type Place = { shown: number; lit: number; to: number };
  const better = (a: Place, b: Place | null): boolean =>
    !b ||
    a.shown > b.shown ||
    (a.shown === b.shown && (a.lit > b.lit || (a.lit === b.lit && Math.abs(a.to - at) < Math.abs(b.to - at))));
  let whole: Place | null = null;
  let part: Place | null = null;
  for (let to = 0; to <= most; to++) {
    const seen = litAt(to - at);
    if (seen < 0.6 * litNow) continue;
    const place = { shown: shownAt(to - at), lit: seen, to };
    if (better(place, part)) part = place;
    if (seen >= litNow && better(place, whole)) whole = place;
  }
  const best = whole?.shown ? whole : part;
  return best && best.shown > shownAt(0) ? best.to : null;
}
