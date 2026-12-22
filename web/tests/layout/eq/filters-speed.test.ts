// How fast the filters are drawn while you edit them, with eight curves on the graph, 20 filters, the editor open and
// the graph floating over it (alone on the PC: tests\kit\time.ts).

import { waitFor } from "@testing-library/svelte";
import { flushSync, tick } from "svelte";
import { afterEach, expect, test } from "vitest";
import { laidOut, middle, putBack, rect, type Laid } from "../../eq-filters/laid";
import { many } from "../../eq-filters/fixture";
import { F, measured, POINTS, told } from "../../eq/fixture";
import { timeLimit } from "../../kit/time";

afterEach(putBack);

const STEPS = 90;
const round = (n: number) => Math.round(n * 10) / 10;

/** Each step once a frame: its own time (script, style and layout), and the time from frame to frame (ms). */
async function run(step: (i: number) => void) {
  const [work, frames]: [number[], number[]] = [[], []];
  let last = await new Promise<number>((r) => requestAnimationFrame(r));
  for (let i = 0; i < STEPS; i++) {
    const start = performance.now();
    flushSync(() => step(i));
    void document.body.offsetHeight;
    work.push(performance.now() - start);
    const now = await new Promise<number>((r) => requestAnimationFrame(r));
    frames.push(now - last);
    last = now;
  }
  const part = (all: number[], p: number) => round(all.toSorted((a, b) => a - b)[Math.floor((all.length - 1) * p)]);
  return { middle: part(work, 0.5), p95: part(work, 0.95), most: part(work, 1), frame: part(frames, 0.95) };
}

async function eightCurves(n: number): Promise<Laid> {
  const w = await laidOut(1200, 760, { filters: many(n) });
  for (const name of ["HD 650", "K 702", "DT 880", "R70x"]) {
    await told({ type: "PreviewAdd", key: name, name, kind: "measurement", vals: measured(name), body: { src: "db", name } });
  }
  w.eq.pins = [{ name: "Mine", gain: F.map(() => 3), colour: "var(--g-c4)", shown: true }];
  await waitFor(() => expect(w.eq.drawing.curves).toHaveLength(8));
  return w;
}

/** The pointer pressed on an element and moved a little each step, as Edge tells it to the page. */
async function draggedAlong(el: Element, by: (i: number) => [number, number]) {
  const at = middle(el);
  const send = (type: string, x: number, y: number) =>
    el.dispatchEvent(new PointerEvent(type, { bubbles: true, cancelable: true, clientX: x, clientY: y, buttons: 1, pointerId: 1 }));
  // (a pointer that isn't real can't be captured)
  (el as HTMLElement).setPointerCapture = () => {};
  send("pointerdown", at.x, at.y);
  const times = await run((i) => {
    const [dx, dy] = by(i);
    send("pointermove", at.x + dx, at.y + dy);
  });
  send("pointerup", at.x, at.y);
  await tick();
  return times;
}

test(`speed: with eight curves of ${POINTS} points and 20 filters, a step of a handle's drag, of a slider and of a knob is drawn within one frame (16 ms)`, async () => {
  const w = await eightCurves(20);
  const up = (i: number): [number, number] => [0, -10 - 40 * Math.sin(i / 9)];
  // (the handles with the graphs in sight; the sliders with the graph floating beside them)
  const before = w.filters();
  const handle = await draggedAlong(w.handles()[4], (i) => [i - 40, 20 * Math.sin(i / 7) + 4]);
  expect(w.filters()).not.toBe(before);
  await w.scrolled(100000);
  expect(w.card()).not.toBeNull();
  const slider = await draggedAlong(w.at("slider", 2), up);
  const knob = await draggedAlong(w.at("freq-knob", 2), up);
  const { gain, freq } = w.filters()[1];
  expect([gain !== before[1].gain, freq !== before[1].freq]).toEqual([true, true]);
  console.log(`speed: handle ${JSON.stringify(handle)}, slider ${JSON.stringify(slider)}, knob ${JSON.stringify(knob)} (ms)`);
  const limit = timeLimit(16);
  expect([handle, slider, knob].map((t) => t.p95 <= limit)).toEqual([true, true, true]);
});

test("speed: 100 filters stay usable: a step of a slider or a handle within two frames (33 ms), and a filter taken out or added within 100 ms", async () => {
  const w = await eightCurves(100);
  const handle = await draggedAlong(w.handles()[40], (i) => [i - 40, 20 * Math.sin(i / 7) + 4]);
  await w.scrolled(100000);
  const slider = await draggedAlong(w.at("slider", 2), (i) => [0, -10 - 40 * Math.sin(i / 9)]);
  const time = (act: () => void) => {
    const start = performance.now();
    flushSync(act);
    void document.body.offsetHeight;
    return round(performance.now() - start);
  };
  const changes = { remove: time(() => w.editing.remove(50)), add: time(() => w.editing.add()), sort: time(() => w.editing.sort()) };
  console.log(`speed: 100 filters: handle ${JSON.stringify(handle)}, slider ${JSON.stringify(slider)}, ${JSON.stringify(changes)} (ms)`);
  expect(rect(w.strip!).width).toBeGreaterThan(0);
  expect([handle.p95 <= timeLimit(33), slider.p95 <= timeLimit(33)]).toEqual([true, true]);
  expect(Object.values(changes).filter((ms) => ms > timeLimit(100))).toEqual([]);
});
