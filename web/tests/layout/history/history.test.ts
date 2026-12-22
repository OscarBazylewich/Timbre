// History as Edge lays it out: a row's words and buttons at each size of its window, its question and its messages.
// Ported from tests\eq_screen\test_history_window.py (names kept); its words and what it does: tests\history.

import { afterEach, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import Window from "../../../src/screens/history/Window.svelte";
import { FEATURES } from "../../eq/fixture";
import { entry, HistoryStand } from "../../history/stand";
import { HISTORY } from "../../others/seen";
import { computed, drawn, hexOf, windowColour } from "../drawn";
import { all, closed, guide, openWindow, problems, q, rect, size, still } from "../others/laid";

afterEach(closed);

const open = async (width = 760, height = 640, change: Partial<HistoryStand> = {}) => {
  const stand = new HistoryStand({ entries: HISTORY, device: "Truthear GATe", shown: FEATURES, ...change });
  await openWindow(Window, stand.handlers(), width, height);
  return stand;
};
const rows = () => all(".h-row");
const LONG = "A headphone with a very long name - B&K 5128 (IEC 60318-4), 10 seatings, wide bore tips, second unit";
const LONG_ONES = [0, 1, 2].map((n) => entry(n, { device: LONG, target: `${LONG} (target)`, mode: "site_sweep", label: "Website best settings (edited)" }));

test("History fits its window at every size, on laptops at 150 % and 175 % too, with long names, an emptied list, its message and its question", async () => {
  // (the window's own sizes are Rust's: rust\app\src\rules.rs)
  const bad: Record<string, string[]> = {};
  const look = async (name: string) => {
    for (const [w, h] of [[760, 640], [760, 537], [520, 380]]) {
      await size(w, h);
      if (problems().length) bad[`${name} ${w} x ${h}`] = problems();
    }
  };
  for (const [name, entries] of Object.entries({ filled: HISTORY, long: LONG_ONES, empty: [] })) {
    await open(760, 640, { entries });
    await look(name);
    if (name === "empty") {
      await closed();
      continue;
    }
    await size(760, 640);
    await userEvent.click(all("[data-guide^='history-more:']")[0]);
    await still();
    await userEvent.click(all("[role='menuitem']").at(-1)!);
    await still();
    await look(`${name}, one removed`);
    await userEvent.click(guide("history-clear"));
    await still();
    const box = rect(q("dialog"));
    if (box.top < 0 || box.bottom > innerHeight || box.left < 0 || box.right > innerWidth) bad[`${name}, its question`] = [JSON.stringify(box)];
    await closed();
  }
  expect(bad).toEqual({});
});

test("history: at its smallest a whole row shows, its buttons in sight (no row could be read)", async () => {
  await open(520, 380);
  const list = rect(guide("history-list"));
  const whole = rows().filter((r) => rect(r).bottom <= list.bottom && all("button", r).every((b) => rect(b).bottom <= list.bottom));
  expect(whole.length).toBeGreaterThanOrEqual(1);
});

test("history: a row's words start at a card's inset inside its border, as the cards' content does, not 5 px further in", async () => {
  // (demo J's rows have no border: their words start under the search box, their shade 8 px around them)
  await open();
  const starts = new Set(all(".day, .h-row .name, .h-row .about").map((el) => {
    const words = document.createRange();
    words.selectNodeContents(el);
    return Math.round(words.getBoundingClientRect().left);
  }));
  expect([starts, rect(rows()[0]).left]).toEqual([new Set([Math.round(rect(guide("history-search").closest(".textbox")!).left)]), 10]);
});

test("history: at its smallest a row's words keep room to be read, the buttons beside them or under them (they were squeezed into a column about 100 px wide, up to 9 lines tall); at its own size the buttons stay beside the words", async () => {
  await open(760, 640, { entries: LONG_ONES });
  const beside = () => rows().map((r) => rect(q(".buttons", r)).top < rect(q(".words", r)).bottom);
  const wide = () => Math.min(...rows().map((r) => rect(q(".words", r)).width));
  expect([beside(), wide() > 400]).toEqual([[true, true, true], true]);
  await size(520, 380);
  expect(wide()).toBeGreaterThanOrEqual(240);
  // (the Guide's frame around it, narrower still)
  await size(400, 380);
  expect([beside(), wide() >= 240]).toEqual([[false, false, false], true]);
});

test("history: a row's target is in the theme's quieter colour, redone when Windows switches light/dark (it kept the colour it was drawn in)", async () => {
  await open();
  const seen = [];
  for (const scheme of ["light", "dark", "light"] as const) {
    await commands.colorScheme(scheme);
    await still();
    const now = new Set(all(".h-row .name .ink2").map((t) => hexOf(drawn(getComputedStyle(t).color, windowColour()))));
    expect(now).toEqual(new Set([hexOf(drawn(computed("var(--ink2)", "color"), windowColour()))]));
    seen.push([...now][0]);
  }
  expect([seen[0] !== seen[1], seen[0] === seen[2]]).toEqual([true, true]);
});

test("a row's ⋯ has the focus back after a menu shut with Esc, and Delete's box gives it back to Clear history", async () => {
  await open();
  const more = all("[data-guide^='history-more:']")[1];
  await userEvent.click(more);
  await still();
  await userEvent.keyboard("{Escape}");
  await still();
  expect([q("[role='menu']"), document.activeElement === more]).toEqual([null, true]);
  await userEvent.click(guide("history-clear"));
  await still();
  await userEvent.keyboard("{Escape}");
  await still();
  expect([q("dialog"), document.activeElement === guide("history-clear")]).toEqual([null, true]);
});
