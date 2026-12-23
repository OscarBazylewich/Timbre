// How fast Find's list draws: a key press in its search, its first rows, a step of its scrolling (alone on the PC:
// tests\kit\time.ts). Ported from tests\eq_screen\test_web_lists.py (names kept).

import { cleanup, render } from "@testing-library/svelte";
import { flushSync } from "svelte";
import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { Finder } from "../../../src/screens/find/find.svelte";
import List from "../../../src/screens/find/List.svelte";
import Window from "../../../src/screens/find/Window.svelte";
import { FindStand, madeUp, settled } from "../../find/stand";
import { timeLimit } from "../../kit/time";
import { nextFrame } from "../drawn";

afterEach(async () => {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

const all = (s: string) => [...document.querySelectorAll<HTMLElement>(s)];
const list = () => document.querySelector<HTMLElement>(".f-list")!;

function host(): HTMLElement {
  const div = document.createElement("div");
  div.style.cssText = "position: fixed; inset: 0";
  document.body.append(div);
  return div;
}

async function open(change: Partial<FindStand>): Promise<FindStand> {
  await page.viewport(900, 720);
  const stand = new FindStand(change);
  standIn(stand.handlers({ kind: "measurement" }));
  render(Window, { target: host() });
  for (let i = 0; i < 200 && !all(".f-row").length; i++) await nextFrame();
  await settled();
  await nextFrame();
  await nextFrame();
  return stand;
}

const COUNT = 30_000;
const p95 = (times: number[]) => [...times].sort((a, b) => a - b)[Math.floor(times.length * 0.95)];
const round = (n: number) => Math.round(n * 10) / 10;

test("ui: Find…'s long list makes its first rows at once and the rest after (typing doesn't wait for 120 rows)", async () => {
  // (Rust's answers made before the clock starts: its own search is timed in rust\find's tests)
  const stand = await open({ db: madeUp(COUNT) });
  const words = ["f", "fa", "fak", "fake", "fakeo", "fakeon", "fakeone", "fakeone ", "fakeone 1", "fakeone 12"];
  const filters = { rig: "", form: "", site: "", sure: false, dl: false };
  const answers = new Map(["", ...words].map((w) => [w, stand.rows({ kind: "measurement", tab: "all", words: w, filters })]));
  stand.rows = (ask) => answers.get(ask.words ?? "")!;
  const box = document.querySelector<HTMLInputElement>("[data-guide='find-search']")!;
  const [taken, drawnIn]: [number[], number[]] = [[], []];
  for (let round = 0; round < 3; round++) {
    for (const w of ["", ...words]) {
      box.value = w;
      const start = performance.now();
      box.dispatchEvent(new InputEvent("input", { bubbles: true }));
      taken.push(performance.now() - start);
      await settled();
      void list().offsetHeight;
      drawnIn.push(performance.now() - start);
    }
  }
  const said = { key: round(p95(taken)), list: round(p95(drawnIn)), rows: all(".f-row").length };
  console.log(`speed: Find with ${COUNT} entries, a key press ${JSON.stringify(said)} (ms, 95 of 100)`);
  expect([said.key <= timeLimit(16), said.list <= timeLimit(100), said.rows < 40, said]).toEqual([true, true, true, said]);
});

test("speed: a list of 30,000 rows is first drawn and scrolls a step within a frame", async () => {
  await page.viewport(900, 720);
  const stand = new FindStand({ db: madeUp(COUNT), more: 1000 });
  const answer = stand.rows({ kind: "measurement", tab: "db", words: "", filters: { rig: "", form: "", site: "", sure: false, dl: false } });
  const finder = new Finder(() => {});
  const div = host();
  div.style.display = "flex";
  render(List, { target: div, props: { finder } });
  await nextFrame();
  const start = performance.now();
  flushSync(() => (finder.answer = answer));
  void list().offsetHeight;
  const first = performance.now() - start;
  await nextFrame();
  const [steps, jumps]: [number[], number[]] = [[], []];
  for (let i = 1; i <= 120; i++) {
    // (a turn of the wheel, and every tenth a jump, as the scroll bar dragged)
    const to = list().scrollTop + (i % 10 ? 100 : 100_000);
    const begun = performance.now();
    list().scrollTop = to;
    flushSync(() => list().dispatchEvent(new Event("scroll")));
    void list().offsetHeight;
    (i % 10 ? steps : jumps).push(performance.now() - begun);
    if (i % 10 === 0) await nextFrame();
  }
  const said = { first: round(first), step: round(p95(steps)), jump: round(p95(jumps)) };
  console.log(`speed: Find's list of ${COUNT} rows ${JSON.stringify(said)} (ms)`);
  expect([answer.lines.length, list().scrollTop > 1e6, said.first <= timeLimit(100), said.step <= timeLimit(16), said.jump <= timeLimit(16), said]).toEqual([COUNT, true, true, true, true, said]);
});
