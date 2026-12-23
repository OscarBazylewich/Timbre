// How fast Make an EQ's graph draws, with as many curves as it can have (alone on the PC: tests\kit\time.ts).

import { cleanup, waitFor } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { F, FILTERS, measured, openEq, POINTS, Studio, told } from "../../eq/fixture";
import { giveParts } from "../../eq/parts";
import { timeLimit } from "../../kit/time";
import { nextFrame } from "../drawn";

afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

const round = (n: number) => Math.round(n * 10) / 10;
const preview = (name: string) =>
  told({ type: "PreviewAdd", key: name, name, kind: "measurement", vals: measured(name), body: { src: "db", name } });

async function opened() {
  giveParts();
  await page.viewport(1200, 760);
  const studio = new Studio();
  standIn(studio.handlers());
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openEq({ target: host });
  await nextFrame();
  await nextFrame();
  return { ...w, studio };
}

test(`speed: with eight curves of ${POINTS} points, a move of the pointer and a step of a handle are drawn within one frame (16 ms)`, async () => {
  const w = await opened();
  for (const name of ["HD 650", "K 702", "DT 880", "R70x"]) await preview(name);
  w.eq.pins = [{ name: "Mine", gain: F.map(() => 3), colour: "var(--g-c4)", shown: true }];
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => expect(w.curves()).toHaveLength(8));
  await waitFor(() => expect(w.curves()).toContain("with"));

  const STEPS = 90;
  const numbers = Array.from({ length: STEPS }, (_, i) =>
    w.studio.numbers(FILTERS.map((f, k) => (k === 1 ? { ...f, gain: 3 + i / 20 } : f))),
  );
  /** Each step once a frame: its own time (script, style and layout), and the time from frame to frame. */
  const run = async (step: (i: number) => void) => {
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
    const sorted = (all: number[]) => all.toSorted((a, b) => a - b);
    const part = (all: number[], p: number) => round(sorted(all)[Math.floor((all.length - 1) * p)]);
    return { middle: part(work, 0.5), p95: part(work, 0.95), most: part(work, 1), frame: part(frames, 0.95) };
  };
  const plot = w.guide("graph")!.querySelector(".plot")!;
  const r = plot.getBoundingClientRect();
  const move = await run((i) =>
    plot.dispatchEvent(new PointerEvent("pointermove", { bubbles: true, clientX: r.left + ((i + 1) / (STEPS + 1)) * r.width })),
  );
  w.eq.hold();
  const drag = await run((i) => (w.eq.numbers = numbers[i]));
  w.eq.letGo();
  console.log(`speed: a move of the pointer ${JSON.stringify(move)}, a step of a handle ${JSON.stringify(drag)} (ms)`);
  const limit = timeLimit(16);
  expect([move.p95 <= limit, drag.p95 <= limit, move, drag]).toEqual([true, true, move, drag]);
});
