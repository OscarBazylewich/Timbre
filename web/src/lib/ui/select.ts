// The drop-down lists' rules (search_combo.py): every list A to Z with numbers in number order, a search box past
// SEARCH_FROM choices, and where a list opens.

/** A list with more choices than this opens with the search box (one screen of rows, about). */
export const SEARCH_FROM = 15;
/** The long list shows at most this many rows, and is at most this wide (px). */
export const LONG_ROWS = 14;
export const LONG_WIDTH = 520;

export interface SelectItem<V = string> {
  value: V;
  text: string;
  /** its tooltip in the list */
  tip?: string;
}

/** Words folded for comparing, as Python's casefold() for the letters names hold. */
export function fold(s: string): string {
  return s.toLowerCase().replace(/ß/g, "ss").replace(/ς/g, "σ");
}

/** A sort key: any case, the numbers in a name compared as numbers (decimals too: 0.42 before 0.5, 0.707 before
 * 0.8), runs of spaces as one. Words at the even places, numbers at the odd ones. */
export function naturalKey(s: string): (string | number)[] {
  const parts = fold(String(s)).split(/\s+/).filter(Boolean).join(" ").split(/(\d+(?:\.\d+)?)/);
  return parts.map((t, i) => (i % 2 ? Number(t) : t));
}

/** Two texts compared by their code points, as Python compares strings. */
function codePoints(a: string, b: string): number {
  const x = [...a];
  const y = [...b];
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const d = (x[i].codePointAt(0) ?? 0) - (y[i].codePointAt(0) ?? 0);
    if (d) return d;
  }
  return x.length - y.length;
}

export function naturalCompare(a: string, b: string): number {
  const x = naturalKey(a);
  const y = naturalKey(b);
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const p = x[i];
    const q = y[i];
    const d = typeof p === "number" && typeof q === "number" ? p - q : codePoints(String(p), String(q));
    if (d) return d;
  }
  return x.length - y.length;
}

/** The choices A to Z, numbers as numbers; the first `pinned` (a choice that belongs on top: "Automatic", the
 * generic EQ apps, Start from's sources) stay where they are. A new list: the one given is left as it is. */
export function sortItems<T extends { text: string }>(items: readonly T[], pinned = 0): T[] {
  const top = items.slice(0, pinned);
  const rest = items.slice(pinned).sort((a, b) => naturalCompare(a.text, b.text));
  return [...top, ...rest];
}

/** Does the row hold every word typed (any case)? */
export function matches(text: string, typed: string): boolean {
  const t = fold(text);
  return fold(typed)
    .split(/\s+/)
    .filter(Boolean)
    .every((w) => t.includes(w));
}

/** The room a list may use: the window's area (a page's list can't leave its window). */
export interface Room {
  left: number;
  top: number;
  width: number;
  height: number;
}

/** Where a drop-down's list goes: its x, y and height. Below the drop-down (its top and height) when its h fits
 * there; else on the side with more room, only as high as that room, so its search box, the list's top, is never
 * out of the room (above a drop-down low in a high window, the list's top went past the screen's); and not past the
 * room's right or left. */
export function placeList(top: number, height: number, x: number, w: number, h: number, room: Room) {
  const gap = 2;
  const below = room.top + room.height - (top + height + gap);
  const above = top - gap - room.top;
  let y = top + height + gap;
  if (h > below) {
    if (above > below) {
      h = Math.min(h, above);
      y = top - gap - h;
    } else {
      h = below;
    }
  }
  x = Math.max(room.left, Math.min(x, room.left + room.width - w));
  return { x, y, h };
}
