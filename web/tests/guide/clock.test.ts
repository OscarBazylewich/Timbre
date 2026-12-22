// A demo's time: its waits and moves with the speed, Pause and Stop demo.

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { Clock, eased, Stopped } from "../../src/lib/guide/clock";

beforeEach(() => void vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "requestAnimationFrame", "cancelAnimationFrame", "performance"] }));
afterEach(() => void vi.useRealTimers());

const watch = (p: Promise<void>) => {
  const s = { is: "waits" };
  p.then(
    () => (s.is = "done"),
    (e: unknown) => (s.is = e instanceof Stopped ? "stopped" : `failed: ${String(e)}`),
  );
  return s;
};
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

test("a wait follows the speed, also one changed in the middle of it", async () => {
  const clock = new Clock(2);
  const a = watch(clock.wait(1000));
  await pass(499);
  expect(a.is).toBe("waits");
  await pass(1);
  expect(a.is).toBe("done");
  const b = watch(clock.wait(1000));
  await pass(250);
  clock.speed = 0.5;
  await pass(999);
  expect(b.is).toBe("waits");
  await pass(1);
  expect(b.is).toBe("done");
});

test("Pause holds a wait and a move for as long as it lasts; Continue goes on from there", async () => {
  const clock = new Clock();
  const seen: number[] = [];
  const move = watch(clock.frames(320, (part) => seen.push(part)));
  const wait = watch(clock.wait(400));
  await pass(160);
  clock.hold();
  const at = seen.at(-1)!;
  await pass(5000);
  expect([seen.at(-1), move.is, wait.is]).toEqual([at, "waits", "waits"]);
  // (one begun while it is held waits too)
  const late = watch(clock.wait(10));
  await pass(100);
  clock.go();
  await pass(200);
  expect([seen.at(-1), move.is, wait.is, late.is]).toEqual([1, "done", "waits", "done"]);
  await pass(100);
  expect(wait.is).toBe("done");
  expect(seen).toEqual(seen.toSorted((a, b) => a - b));
});

test("Stop demo ends every wait and move at once, and nothing begins after", async () => {
  const clock = new Clock();
  let drawn = 0;
  const all = [watch(clock.wait(100)), watch(clock.frames(100, () => drawn++))];
  await pass(20);
  clock.stop();
  const was = drawn;
  const after = watch(clock.wait(1));
  await pass(1000);
  expect([...all, after].map((s) => s.is)).toEqual(["stopped", "stopped", "stopped"]);
  expect(drawn).toBe(was);
});

test("a move whose drawing fails ends with that error; one that takes no time is drawn once, whole", async () => {
  const clock = new Clock();
  const bad = watch(clock.frames(100, () => { throw new Error("no"); }));
  const seen: number[] = [];
  const quick = watch(clock.frames(0, (part) => seen.push(part)));
  await pass(20);
  expect([bad.is, quick.is, seen]).toEqual(["failed: Error: no", "done", [1]]);
  expect([eased(0), eased(0.5), eased(1)]).toEqual([0, 0.5, 1]);
});
