// How the picture lies on the stage, the Hz and dB beside the pointer, and the line that a press takes.

import { expect, test } from "vitest";
import { dbAt, hzAt, readout } from "../../src/screens/tracer/axes";
import { lineAt } from "../../src/screens/tracer/draw";
import { View } from "../../src/screens/tracer/view.svelte";
import { STATES } from "./stand";

const axes = STATES.opened.axes as NonNullable<typeof STATES.opened.axes>;

function placed(): View {
  const v = new View();
  v.resize(820, 600);
  v.picture(1200, 720);
  return v;
}

const near = (a: number[], b: number[]) => a.every((x, i) => Math.abs(x - b[i]) < 1e-9);

test("tracer: a new picture is fitted into the stage with 10 px round it, and again when the window's size changes", () => {
  const v = placed();
  expect(near([v.s, v.ox, v.oy], [2 / 3, 10, 60])).toBe(true);
  v.resize(1220, 600);
  expect(near([v.s, v.ox, v.oy], [580 / 720, (1220 - (1200 * 580) / 720) / 2, 10])).toBe(true);
});

test("tracer: zoom keeps the point under the pointer in its place (with no pointer, the stage's middle), from 0.05 to 40 times", () => {
  const v = placed();
  const before = v.toPicture(300, 200);
  v.zoom(2.5, 300, 200);
  expect(near(v.toPicture(300, 200), before)).toBe(true);
  const middle = v.toPicture(410, 300);
  v.zoom(0.8);
  expect(near(v.toPicture(410, 300), middle)).toBe(true);
  v.zoom(1e9);
  const most = v.s;
  v.zoom(1e-9);
  expect([most, v.s]).toEqual([40, 0.05]);
});

test("tracer: a picture that you zoomed or moved stays there when the window's size changes; Show all fits it again", () => {
  const v = placed();
  v.moveTo(-40, 25);
  v.resize(700, 500);
  expect([v.ox, v.oy, v.auto]).toEqual([-40, 25, false]);
  v.fit();
  expect([v.auto, v.ox]).toEqual([true, 10]);
});

test("tracer: the Hz (on a log scale) and dB under the pointer, straight between the grid lines and on past the ends", () => {
  expect([hzAt(axes, 96), hzAt(axes, 1160)].map((x) => Math.round(x))).toEqual([20, 20000]);
  expect([dbAt(axes, 76), dbAt(axes, 104), dbAt(axes, 692)]).toEqual([90, 87.5, 35]);
  expect(Math.abs(hzAt(axes, 127) - Math.sqrt(600))).toBeLessThan(1e-9);
  expect([hzAt(axes, 60) < 20, hzAt(axes, 1190) > 20000]).toEqual([true, true]);
});

test("tracer: the words beside the pointer", () => {
  const at = (hz: number, db: number) => {
    const two = { ...axes, x: [[0, hz], [10, hz * 2]], y: [[0, db], [10, db - 1]] } as typeof axes;
    return readout(two, 0, 0);
  };
  expect([at(42.34, 3.42), at(512.4, -0.06), at(1254, 0), at(12340, 90)]).toEqual([
    "42.3 Hz · +3.4 dB",
    "512 Hz · -0.1 dB",
    "1.25 kHz · +0.0 dB",
    "12.3 kHz · +90.0 dB",
  ]);
});

test("tracer: a line is taken within 6 px of it, the nearest one, a red one before a blue one as near", () => {
  const v = placed();
  const lines = STATES.opened.lines;
  const [x1, y1] = v.toStage(lines.x1.at, lines.y1.at);
  expect([
    lineAt(v, lines, 400, y1 + 5.9),
    lineAt(v, lines, 400, y1 + 6.1),
    lineAt(v, lines, x1 - 5, 300),
    lineAt(v, lines, x1 + 2, y1 + 3),
    lineAt(v, lines, x1 + 3, y1 + 3),
  ]).toEqual(["y1", null, "x1", "x1", "y1"]);
});
