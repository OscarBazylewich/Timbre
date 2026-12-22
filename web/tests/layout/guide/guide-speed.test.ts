// How fast the Guide is on Make an EQ's page: a step opens, and the demo's pointer moves (alone on the PC:
// tests\kit\time.ts).

import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { drawnAgain, eqPage, putBack, until } from "../../guide/laid";
import { timeLimit } from "../../kit/time";
import { nextFrame } from "../drawn";

afterEach(putBack);

const nextTime = () => new Promise<number>((r) => requestAnimationFrame(r));
const part = (all: number[], p: number) =>
  Math.round(all.toSorted((a, b) => a - b)[Math.floor((all.length - 1) * p)] * 10) / 10;

test("the Guide opens, and each step of it, within 100 ms", async () => {
  const w = await eqPage();
  const times: number[] = [];
  for (let round = 0; round < 3; round++) {
    let start = performance.now();
    const g = await w.start();
    await nextFrame();
    times.push(performance.now() - start);
    // (Edge's first drawing of the card's letters and its shadow, once in its process: 100 to 200 ms with no graphics
    // card, beside the page's own work)
    if (!round) await drawnAgain(12);
    for (const i of [1, 3, 4, 5, 0]) {
      start = performance.now();
      await g.guide.go(i);
      await nextFrame();
      times.push(performance.now() - start);
      g.guide.stopDemo();
    }
    await g.guide.end();
    await drawnAgain();
  }
  console.info(`The Guide's steps: ${part(times, 0.5)} ms in the middle, ${part(times, 1)} ms at most`);
  expect(part(times, 1)).toBeLessThan(timeLimit(100));
});

test("the pointer of a demo moves once a frame, and a move with all that follows it is drawn within one (16 ms)", async () => {
  const w = await eqPage();
  let moves = 0;
  const g = await w.start({ still: true }, [
    {
      chapter: "",
      title: "Moves",
      text: "Moves",
      target: () => w.guide("graph"),
      // (long enough for the 40 frames on a busy PC: after the move the demo waits a moment, its pointer still)
      demo: [{ run: (demo) => demo.move({ x: 900, y: 500 }, 6000, () => moves++) }],
    },
  ]);
  g.guide.pointer = { x: 30, y: 120 };
  g.guide.play();
  await until(() => moves > 2);
  const frames: number[] = [];
  const at = new Set<string>();
  const from = moves;
  let last = await nextTime();
  while (g.guide.playing && frames.length < 40) {
    const now = await nextTime();
    at.add(g.q("[data-pointer]")!.style.transform);
    frames.push(now - last);
    last = now;
  }
  // (one move in each frame, each at a new place)
  expect([moves - from - 1, at.size]).toEqual([frames.length, frames.length]);
  g.guide.pause();
  const work: number[] = [];
  for (let i = 0; i < 90; i++) {
    const start = performance.now();
    flushSync(() => {
      g.guide.pointer = { x: 100 + i * 5, y: 300 + 40 * Math.sin(i / 9) };
      g.guide.follow();
      g.guide.place();
    });
    void document.body.offsetHeight;
    work.push(performance.now() - start);
    await nextFrame();
  }
  console.info(
    `The pointer: ${part(frames, 0.5)} ms from frame to frame (95 % within ${part(frames, 0.95)}); a move with the card placed again ${part(work, 0.5)} ms (95 % within ${part(work, 0.95)})`,
  );
  expect(part(work, 0.95)).toBeLessThan(timeLimit(16));
});
