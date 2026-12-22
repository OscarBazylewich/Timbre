// What the stage draws on the picture, by the calls it makes on the canvas: 1.7.17's paintEvent (trace_window.py) had
// no test of these. That the canvas shows them is tests\layout\tracer\tracer.test.ts's.

import { expect, test } from "vitest";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import { draw, type Scene } from "../../src/screens/tracer/draw";
import { STATES } from "./stand";

const RED = "#d93025";
const BLUE = "#1a73e8";
const GREEN = "#16a34a";

interface Call {
  name: string;
  args: unknown[];
  stroke: string;
  fill: string;
  width: number;
  alpha: number;
  smooth: boolean;
}

/** A canvas that keeps each call with the colours and widths it was made with; a letter is 6 px wide. */
function recorder(): { ctx: CanvasRenderingContext2D; calls: Call[] } {
  const calls: Call[] = [];
  const set: Record<string, unknown> = { globalAlpha: 1, imageSmoothingEnabled: true };
  const ctx = new Proxy(set, {
    get(_, name: string) {
      if (name === "measureText") return (words: string) => ({ width: words.length * 6 });
      if (name in set) return set[name];
      return (...args: unknown[]) =>
        void calls.push({
          name,
          args,
          stroke: String(set.strokeStyle),
          fill: String(set.fillStyle),
          width: Number(set.lineWidth),
          alpha: Number(set.globalAlpha),
          smooth: Boolean(set.imageSmoothingEnabled),
        });
    },
    set(_, name: string, value) {
      set[name] = value;
      return true;
    },
  });
  return { ctx: ctx as unknown as CanvasRenderingContext2D, calls };
}

/** The calls of a picture of 1000 x 600 at the stage's corner, `s` screen pixels to one of its own. */
function drawn(change: Partial<TraceState>, more: Partial<Scene> = {}, s = 1): Call[] {
  const { ctx, calls } = recorder();
  const view = { s, width: 1000, height: 600, toStage: (x: number, y: number): [number, number] => [x * s, y * s] };
  const state = { ...STATES.opened, width: 1000, height: 600, axes: null, labels: [], ...change };
  draw(ctx, { view, image: null, state, traces: [], strong: new Set(), box: null, font: "Poppins", edge: "#888", ...more });
  return calls;
}

const lines = (y1: number, y2: number, x1: number, x2: number, words = ["90 dB", "40 dB", "20 Hz", "20000 Hz"]) => ({
  y1: { at: y1, words: words[0] },
  y2: { at: y2, words: words[1] },
  x1: { at: x1, words: words[2] },
  x2: { at: x2, words: words[3] },
});
const words = (calls: Call[], fill: string) => calls.filter((c) => c.name === "fillText" && c.fill === fill).map((c) => c.args);

test("tracer: each line has its value in a filled label: dB at the picture's left edge, Hz at its bottom; at the right edge, on the line's left", () => {
  const calls = drawn({ lines: lines(50, 500, 100, 990) });
  // (a letter is 6 px, 4 px each side; the last label is 56 px wide)
  const labels = calls.filter((c) => c.name === "roundRect").map((c) => [c.fill, ...c.args]);
  expect(labels).toEqual([
    [RED, 4, 41, 38, 18, 3],
    [RED, 4, 491, 38, 18, 3],
    [BLUE, 103, 577, 38, 18, 3],
    [BLUE, 990 + 3 - (56 + 6), 577, 56, 18, 3],
  ]);
  expect(words(calls, "#fff")).toEqual([
    ["90 dB", 23, 50.5],
    ["40 dB", 23, 500.5],
    ["20 Hz", 122, 586.5],
    ["20000 Hz", 959, 586.5],
  ]);
});

test("tracer: a line whose value is empty says “Enter dB” or “Enter Hz”", () => {
  // (the words are the session's: a new window's lines)
  expect(words(drawn({ lines: STATES.empty.lines }), "#fff").map((a) => a[0])).toEqual(["Enter dB", "Enter dB", "Enter Hz", "Enter Hz"]);
});

test("tracer: the grid lines used between the main lines have a small mark and their value (Hz at the top, dB at the left); a value that would lie on the one before is left out, its mark stays", () => {
  const axes = {
    left: 100,
    top: 50,
    x: [[100, 20], [300, 100], [310, 110], [331, 120], [900, 20000]],
    x_words: ["100", "110", "1k"],
    y: [[50, 90], [200, 80], [212, 79], [213, 78.5], [500, 40]],
    y_words: ["80", "79", "78.5"],
  } as unknown as NonNullable<TraceState["axes"]>;
  const calls = drawn({ axes, lines: lines(50, 500, 100, 900) });
  const marks = (colour: string) =>
    calls.flatMap((c, i) => {
      const [to, end] = [calls[i + 1], calls[i + 2]];
      const short = c.name === "moveTo" && to?.name === "lineTo" && Math.abs(Number(to.args[0]) - Number(c.args[0]) + Number(to.args[1]) - Number(c.args[1])) === 10;
      return short && end.name === "stroke" && c.stroke === colour ? [[...c.args, ...to.args, end.width]] : [];
    });
  expect([marks(BLUE), words(calls, BLUE)]).toEqual([
    [
      [300, 50, 300, 60, 1.5],
      [310, 50, 310, 60, 1.5],
      [331, 50, 331, 60, 1.5],
    ],
    // ("100" takes 302 to 324: "110" at 312 would lie on it, "1k" at 333 doesn't)
    [
      ["100", 302, 70],
      ["1k", 333, 70],
    ],
  ]);
  expect([marks(RED), words(calls, RED)]).toEqual([
    [
      [100, 200, 110, 200, 1.5],
      [100, 212, 110, 212, 1.5],
      [100, 213, 110, 213, 1.5],
    ],
    [
      ["80", 113, 204],
      ["78.5", 113, 217],
    ],
  ]);
});

test("tracer: a green box is drawn round each axis label that the app read, 2 px of the picture outside it", () => {
  const calls = drawn({ labels: [[10, 20, 40, 32], [500, 580, 530, 592]] }, {}, 2);
  expect(calls.filter((c) => c.name === "strokeRect" && c.stroke === GREEN).map((c) => [...c.args, c.width])).toEqual([
    [16, 36, 68, 32, 1.5],
    [996, 1156, 68, 32, 1.5],
  ]);
});

test("tracer: the curves in their colours: the selected one last, 2.5 px and opaque, the others 1.5 px at 75 %", () => {
  const flat = (y: number) => [y, y, y];
  const calls = drawn({ cur: 1 }, { traces: [1, 2, 3, 4, 5, 6, 7].map(flat) });
  const last = calls.filter((c) => c.name === "stroke").slice(-7);
  expect(last.map((c) => [c.stroke, c.width, c.alpha])).toEqual([
    ["#ff00d4", 1.5, 0.75],
    ["#ff8a00", 1.5, 0.75],
    ["#8e44ff", 1.5, 0.75],
    ["#00b35f", 1.5, 0.75],
    ["#e6b800", 1.5, 0.75],
    ["#ff00d4", 1.5, 0.75],
    ["#00a8e8", 2.5, 1],
  ]);
});

test("tracer: a curve's gap of up to 40 px is drawn over, as the save joins it; a wider one stays open", () => {
  const ys = Array<number | null>(100).fill(null);
  for (const x of [5, 45, 86]) ys[x] = 10;
  const calls = drawn({ cur: 0 }, { traces: [ys] });
  const path = calls.slice(calls.findLastIndex((c) => c.name === "beginPath") + 1, -1);
  expect(path.map((c) => [c.name, ...c.args])).toEqual([
    ["moveTo", 5.5, 10.5],
    ["lineTo", 45.5, 10.5],
    ["moveTo", 86.5, 10.5],
  ]);
});

test("tracer: the picture is drawn smooth under 2 times its size, and with sharp pixels from 2 times", () => {
  const image = {} as CanvasImageSource;
  const smooth = [0.5, 1.99, 2, 8].map((s) => drawn({}, { image }, s).find((c) => c.name === "drawImage")?.smooth);
  expect(smooth).toEqual([true, true, false, false]);
});
