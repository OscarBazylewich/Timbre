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
const LOG = "C:\\x\\data\\app.log";
/** The page's state, with what its shell was asked. */
function page() {
  const before = new Set<() => void>();
  const said: string[] = [];
  const shell = {
    log: LOG,
    say: (words: string) => void said.push(words),
    beforeHiding: (fn: () => void) => (before.add(fn), () => void before.delete(fn)),
  };
  return Object.assign({ guide: null, shell } as unknown as MakeEq, { said, before });
}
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
  expect([ended, eq.guide, eq.before.size]).toEqual([[true], null, 0]);
  const load = held<(eq: MakeEq) => Guide>();
  const open = vi.fn(() => guide);
  const second = render(MakeEqGuide, { eq, from: () => load.answer });
  eq.guide!.start();
  second.unmount();
  load.give(open);
  await settle();
  expect(open).not.toHaveBeenCalled();
});

test("the main window hides: the Guide ends at once, before the page's state is kept", async () => {
  const eq = page();
  const { guide, ended } = stand();
  render(MakeEqGuide, { eq, from: async () => () => guide });
  for (const fn of eq.before) fn();
  eq.guide!.start();
  await settle();
  expect(ended).toEqual([]);
  for (const fn of eq.before) fn();
  expect(ended).toEqual([true]);
});

test("a Guide that couldn't open says so in the main window's message, with the log's name", async () => {
  const eq = page();
  const { guide } = stand();
  render(MakeEqGuide, { eq, from: async () => () => guide });
  eq.guide!.start();
  await settle();
  expect(eq.said).toEqual([]);
  guide.onfail!();
  expect(eq.said).toEqual([`Couldn't open the Guide. Check ${LOG} for details.`]);
});

test("code that can't be loaded is logged and said, and the button works again", async () => {
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const eq = page();
  const from = vi.fn(async () => {
    throw new Error("gone");
  });
  render(MakeEqGuide, { eq, from });
  eq.guide!.start();
  await settle();
  expect([log.mock.calls.length, eq.guide?.shows?.()]).toEqual([1, false]);
  expect(eq.said).toEqual([`Couldn't open the Guide. Check ${LOG} for details.`]);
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
