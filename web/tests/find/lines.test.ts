// Which lines of Find's list are drawn (src\screens\find\lines.ts).

import { expect, test } from "vitest";
import type { Line } from "../../src/lib/api/types/Line.gen";
import { AROUND, HEIGHTS, Parts, drawnLines, lineAt, topsOf } from "../../src/screens/find/lines";

const note: Line = { line: "note", words: "" };
const heading: Line = { line: "heading", words: "" };

test("find: each line starts where the one before ends, whatever its kind", () => {
  expect([...topsOf([heading, note, heading])]).toEqual([0, HEIGHTS.heading, HEIGHTS.heading + HEIGHTS.note, 2 * HEIGHTS.heading + HEIGHTS.note]);
});

test("find: the line at a place is the one that covers it, at its first pixel too, and the last one past the end", () => {
  const tops = topsOf(Array(100).fill(note));
  const h = HEIGHTS.note;
  expect([0, h - 1, h, 50 * h, 99 * h + 5, 1000 * h].map((y) => lineAt(tops, y))).toEqual([0, 0, 1, 50, 99, 99]);
});

test("find: the lines in sight are drawn with a few around them; the one with the focus stays drawn, in its place", () => {
  const tops = topsOf(Array(1000).fill(note));
  const h = HEIGHTS.note;
  const of = (top: number, kept?: number) => drawnLines(tops, top, 10 * h - 1, kept);
  const [start, middle] = [of(0), of(500 * h)];
  expect([start[0], start.at(-1), middle[0], middle.at(-1), middle.length]).toEqual([0, 9 + AROUND, 500 - AROUND, 509 + AROUND, 10 + 2 * AROUND]);
  expect([of(500 * h, 2)[0], of(500 * h, 505).length, of(0, 900).at(-1), drawnLines(topsOf([]), 0, 100, 3)]).toEqual([2, middle.length, 900, []]);
});

test("find: a line keeps its part of the page while it is drawn, also when lines come before it; one that leaves gives its part to one that comes in", () => {
  const file = (name: string): Line => ({ line: "file", file: { name, included: true, tip: "", more: "" } });
  const lines = ["a", "b", "c", "d", "e", "f"].map(file);
  const parts = new Parts();
  const of = (ls: Line[], drawn: number[]) => parts.take(ls, drawn).map((p) => p.part);
  const seen = [of(lines, [0, 1, 2]), of(lines, [1, 2, 3]), of([file("new"), ...lines], [1, 2, 3, 4]), of(lines, [5])];
  expect(seen).toEqual([[0, 1, 2], [1, 2, 0], [3, 1, 2, 0], [0]]);
});

test("find: two lines with one name each have a part of their own", () => {
  const twice: Line[] = [1, 2].map(() => ({ line: "file", file: { name: "a", included: true, tip: "", more: "" } }));
  expect(new Set(new Parts().take(twice, [0, 1]).map((p) => p.part)).size).toBe(2);
});
