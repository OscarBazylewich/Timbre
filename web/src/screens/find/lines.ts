// Which lines of Find's list are drawn: only those in sight and a few around them, however many there are. Every kind
// of line has one height, so where each stands is known without drawing it.

import type { Line } from "../../lib/api/types/Line.gen";

/** (px, as List.svelte's lines are drawn) */
export const HEIGHTS: Record<Line["line"], number> = { row: 50, heading: 32, file: 34, note: 34 };
/** Lines drawn past each edge of the list: a scroll step shows lines that are there already. */
export const AROUND = 4;

/** Where each line starts, and last where the list ends. */
export function topsOf(lines: readonly Line[]): Float64Array {
  const tops = new Float64Array(lines.length + 1);
  for (let i = 0; i < lines.length; i++) tops[i + 1] = tops[i] + HEIGHTS[lines[i].line];
  return tops;
}

/** The line at `y`: the last one that starts at or before it. */
export function lineAt(tops: Float64Array, y: number): number {
  let [low, high] = [0, Math.max(0, tops.length - 2)];
  while (low < high) {
    const mid = (low + high + 1) >> 1;
    if (tops[mid] <= y) low = mid;
    else high = mid - 1;
  }
  return low;
}

/** The lines drawn for a list scrolled to `top` that shows `height` px, in their order; `kept`: one more (the line
 * that has the focus: gone from the page, it would drop the focus). */
export function drawnLines(tops: Float64Array, top: number, height: number, kept = -1): number[] {
  const count = tops.length - 1;
  if (count < 1) return [];
  const first = Math.max(0, lineAt(tops, top) - AROUND);
  const last = Math.min(count - 1, lineAt(tops, top + height) + AROUND);
  const drawn = Array.from({ length: last - first + 1 }, (_, i) => first + i);
  if (kept < 0 || kept >= count || (kept >= first && kept <= last)) return drawn;
  return kept < first ? [kept, ...drawn] : [...drawn, kept];
}

/** What a line is, whatever lines come before it: a list drawn again finds its rows by it. */
export function idOf(line: Line, i: number): string {
  if (line.line === "row") return line.row.key;
  return line.line === "file" ? `file:${line.file.name}` : `${line.line}:${i}`;
}

/** The part of the page that draws each line in sight. A line that leaves the list gives its part to one that comes
 * in: filling it again takes a third of the time of making one, so a pull of the scroll bar keeps up. A line keeps
 * its part while it is drawn (with the focus that is in it). */
export class Parts {
  #of = new Map<string, number>();

  take(lines: readonly Line[], drawn: readonly number[]): { i: number; part: number }[] {
    const was = this.#of;
    const now = new Map<string, number>();
    const ids = drawn.map((i) => {
      const id = idOf(lines[i], i);
      const own = now.has(id) ? `${id} ${i}` : id;
      now.set(own, was.get(own) ?? -1);
      return own;
    });
    const used = new Set(now.values());
    let next = 0;
    for (const [id, part] of now) {
      if (part >= 0) continue;
      while (used.has(next)) next++;
      now.set(id, next++);
    }
    this.#of = now;
    return drawn.map((i, k) => ({ i, part: now.get(ids[k])! }));
  }
}
