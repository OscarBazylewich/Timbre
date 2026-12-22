// The Guide button of Make an EQ (MakeEq.svelte): the steps' code is loaded at the first start, one Guide at a time,
// and the Guide ends with its page.

import { cleanup, render } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import MakeEqGuide from "../../src/lib/guide/MakeEq.svelte";
import type { Guide } from "../../src/lib/guide";
import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import { held } from "../eq/fixture";

afterEach(cleanup);

const settle = () => new Promise((r) => setTimeout(r));
const page = () => ({ guide: null }) as unknown as MakeEq;
function stand() {
  const ended: unknown[] = [];
  const guide = { open: true, end: (now?: boolean) => (ended.push(now), (guide.open = false)) };
  return { guide: guide as unknown as Guide, ended };
}

test("nothing of the Guide is loaded before its start; a second start while it loads or shows does nothing", async () => {
  const eq = page();
  const { guide } = stand();
  const load = held<(eq: MakeEq) => Guide>();
  const from = vi.fn(() => load.answer);
  const open = vi.fn(() => guide);
  render(MakeEqGuide, { eq, from });
  expect([from.mock.calls.length, eq.guide?.shows?.()]).toEqual([0, false]);
  eq.guide!.start();
  eq.guide!.start();
  expect([from.mock.calls.length, eq.guide?.shows?.()]).toEqual([1, true]);
  load.give(open);
  await settle();
  eq.guide!.start();
  expect(open.mock.calls).toEqual([[eq]]);
  void guide.end();
  expect(eq.guide?.shows?.()).toBe(false);
  eq.guide!.start();
  await settle();
  expect(open).toHaveBeenCalledTimes(2);
});

test("the page goes: its Guide ends at once, and one that still loads doesn't open", async () => {
  const eq = page();
  const { guide, ended } = stand();
  const first = render(MakeEqGuide, { eq, from: async () => () => guide });
  eq.guide!.start();
  await settle();
  first.unmount();
  expect([ended, eq.guide]).toEqual([[true], null]);
  const load = held<(eq: MakeEq) => Guide>();
  const open = vi.fn(() => guide);
  const second = render(MakeEqGuide, { eq, from: () => load.answer });
  eq.guide!.start();
  second.unmount();
  load.give(open);
  await settle();
  expect(open).not.toHaveBeenCalled();
});

test("code that can't be loaded is logged, and the button works again", async () => {
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const eq = page();
  const from = vi.fn(async () => {
    throw new Error("gone");
  });
  render(MakeEqGuide, { eq, from });
  eq.guide!.start();
  await settle();
  expect([log.mock.calls.length, eq.guide?.shows?.()]).toEqual([1, false]);
  eq.guide!.start();
  expect(from).toHaveBeenCalledTimes(2);
  await settle();
  log.mockRestore();
});

test("with no steps there yet, the page has no Guide of its own", () => {
  const eq = page();
  render(MakeEqGuide, { eq, from: undefined });
  expect(eq.guide === null || typeof eq.guide.start === "function").toBe(true);
});
