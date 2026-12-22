// How fast Listen's bar is drawn as you use it, with eight curves on the graph and nine EQs to compare (alone on the PC:
// tests\kit\time.ts).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { putBack } from "../../eq-filters/laid";
import { pins } from "../../eq-listen/fixture";
import { laidOut } from "../../eq-listen/laid";
import { key } from "../../eq/fixture";
import { timeLimit } from "../../kit/time";

afterEach(putBack);

const STEPS = 60;

/** Each step's own time (script, style and layout), one step a frame: 95 % of them are under this (ms). */
async function p95(step: (i: number) => void): Promise<number> {
  const times: number[] = [];
  for (let i = 0; i < STEPS; i++) {
    const start = performance.now();
    flushSync(() => step(i));
    void document.body.offsetHeight;
    times.push(performance.now() - start);
    await new Promise((r) => requestAnimationFrame(r));
  }
  return Math.round(times.toSorted((a, b) => a - b)[Math.floor((STEPS - 1) * 0.95)] * 10) / 10;
}

test("speed: while it plays, a step of the volume, of the tone with its mark on the graph, and a version's key are each drawn within one frame (16 ms) and sent at once", async () => {
  const w = await laidOut(1200, 760, { list: pins(9), choices: { src: "tone" }, result: true });
  await waitFor(() => expect(w.eq.drawing.curves.length).toBeGreaterThan(8));
  await w.click("listen-play");
  const slide = (guide: string, value: (i: number) => number) => {
    const el = w.guide<HTMLInputElement>(guide)!;
    return p95((i) => void fireEvent.input(el, { target: { value: String(value(i)) } }));
  };
  const volume = await slide("listen-volume", (i) => -60 + i);
  await w.done();
  expect(w.player.last("set")).toEqual({ volume: -1 });
  const tone = await slide("listen-tone", (i) => 100 * i);
  await w.done();
  expect(w.eq.marker).toBe(w.player.last("set")!.tone_hz);
  const before = w.player.count("set");
  const version = await p95((i) => key(String((i % 9) + 1)));
  await w.done();
  expect(w.player.count("set") - before).toBe(STEPS);
  console.log(`speed: volume ${volume}, tone ${tone}, version ${version} (ms)`);
  const limit = timeLimit(16);
  expect([volume, tone, version].map((t) => t <= limit)).toEqual([true, true, true]);
});
