// Other measurements as Edge lays it out, on laptops at 150 % and 175 % too. Ported from
// tests\eq_screen\test_compare_window.py (names kept); its words and what it does: tests\others.

import { emit } from "@tauri-apps/api/event";
import { afterEach, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import Window from "../../../src/screens/others/Window.svelte";
import { answer, item, NOTE, OthersStand } from "../../others/stand";
import { OTHERS, OTHERS_NOTED } from "../../others/seen";
import { computed, drawn } from "../drawn";
import { all, closed, guide, openWindow, problems, q, rect, seen, size, still } from "./laid";

afterEach(closed);

const open = async (width = 940, height = 860, change: Partial<OthersStand> = {}) => {
  const stand = new OthersStand({ found: () => OTHERS, ...change });
  await openWindow(Window, stand.handlers(), width, height);
  return stand;
};
const LONG = "A measurement with a very long name - B&K 5128 (IEC 60318-4), 10 seatings, wide bore tips, 2026-11-30, second unit";

test("restyle: Which measurement fits a laptop's screen at 150 % and 175 % (its size and its smallest above the taskbar): the chart and the measurements' list give up height, nothing over another, Close in sight; on a big screen it opens and shrinks as before", async () => {
  // (the window's own sizes are Rust's: rust\app\src\rules.rs. Its smallest at 175 % is the screen's room)
  const bad: Record<string, string[]> = {};
  const high: number[] = [];
  const cases = { full: OTHERS, noted: OTHERS_NOTED, long: answer([0, 1, 2].map((k) => item(k, { name: LONG, source: LONG })), { note: NOTE, query: LONG, target: `${LONG}.txt` }) };
  for (const [name, found] of Object.entries(cases)) {
    await open(940, 860, { found: () => found });
    for (const [w, h] of [[940, 860], [940, 640], [940, 537], [700, 690], [700, 537]]) {
      await size(w, h);
      if (problems().length) bad[`${name} ${w} x ${h}`] = problems();
      if (name === "full" && w === 940) high.push(rect(q(".chart")).height);
      if (rect(q(".found")).height < 120) bad[`${name} ${w} x ${h}: the list`] = [String(rect(q(".found")).height)];
    }
    await closed();
  }
  expect(bad).toEqual({});
  expect([high[0], high[2] < high[0] && high[2] >= 90]).toEqual([230, true]);
});

test("restyle: Which measurement at its smallest gives every part its room (the chart whole with its scale, the model's box its own width, nothing over another)", async () => {
  await open(700, 690, { found: () => OTHERS_NOTED });
  const scale = all("[data-guide='others-chart'] .axis-y > span, [data-guide='others-chart'] .axis-x > span").map((t) => rect(t));
  const chart = rect(q(".chart"));
  // (a refusal's words, and the fold open: the list keeps its room)
  await userEvent.click(q("[data-guide='others-ranked'] summary"));
  await emit("wait", { got: "timeout", from: "others", words: "No picture came in 10 minutes. To add it later, open it again, or take a screenshot of the graph and drop it on the main window." });
  await still();
  expect([problems(), rect(guide("others-model").closest(".textbox")!).width > 300, rect(q(".found")).height >= 90]).toEqual([[], true, true]);
  expect([scale.length > 12, scale.every((t) => t.top >= chart.top && t.bottom <= chart.bottom + 1 && t.left >= 0 && t.right <= innerWidth)]).toEqual([true, true]);
});

test("restyle: Which measurement's boxes (each measurement, each average) start their words where a card's do: as far inside as Make an EQ's cards, at the left and the top", async () => {
  // (demo J's cards: 12 px in at the left, 10 at the top)
  await open();
  const inside = (box: Element, words: Element) => [rect(words).left - rect(box).left, Math.round(rect(words).top - rect(box).top)];
  const averages = all(".average").map((a) => inside(a, q(".name", a)));
  const cards = all(".card:not(.average)").map((c) => [rect(q(".rank", c)).left - rect(c).left, Math.round(rect(q(".words", c)).top - rect(c).top)]);
  expect([averages.length > 0, new Set(averages.map(String)), new Set(cards.map(String))]).toEqual([true, new Set(["12,10"]), new Set(["12,10"])]);
});

test("ui: Other measurements of this model has its curve names in a line above the chart, in its card (UI-RULES 32)", async () => {
  await open();
  const names = all("[data-guide='others-names'] .one").map(rect);
  expect([new Set(names.map((r) => r.top)).size, names.every((r) => r.bottom <= rect(guide("others-chart")).top)]).toEqual([1, true]);
});

test("ui: Which measurement's labels (Model, Rig of your target) in one column, the model's box and the rig's list after them, in line, each beside its label", async () => {
  await open();
  const labels = all(".form > span").map(rect);
  const boxes = [guide("others-model").closest(".textbox")!, guide("others-rig")].map(rect);
  const middle = (r: DOMRect) => Math.round(r.top + r.height / 2);
  expect(new Set(labels.map((r) => r.left)).size).toBe(1);
  expect([new Set(boxes.map((r) => r.left)).size, boxes[0].left > Math.max(...labels.map((r) => r.right))]).toEqual([1, true]);
  expect(labels.map((r, i) => Math.abs(middle(r) - middle(boxes[i])) <= 1)).toEqual([true, true]);
});

test("ui: Which measurement to use: no margin of its own around the list of measurements", async () => {
  await open();
  const [card, chart] = [rect(q(".card")), rect(guide("others-chart"))];
  expect([card.left, Math.abs(card.right - chart.right) < 1]).toEqual([rect(guide("others-names")).left, true]);
});

test("Which measurement: the links of its links line take the link colour of the theme of the moment (made in light then changed to dark, and the opposite)", async () => {
  await open();
  const colours = async (scheme: "light" | "dark") => {
    await commands.colorScheme(scheme);
    await still();
    const links = all(".link").map((l) => drawn(getComputedStyle(l).color));
    return [links.length, new Set([...links, drawn(computed("var(--accent-text)", "color"))].map((c) => JSON.stringify(c))).size, JSON.stringify(links[0])];
  };
  const [light, dark, again] = [await colours("light"), await colours("dark"), await colours("light")];
  expect([light.slice(0, 2), dark.slice(0, 2), light[2] !== dark[2], again]).toEqual([[2, 1], [2, 1], true, light]);
});

test("in a contrast theme the first measurement's words stay on the window's own colour, its border Windows' highlight", async () => {
  await open();
  await commands.forcedColors(true);
  await still();
  const look = getComputedStyle(q(".card.first"));
  expect([look.backgroundColor, look.borderTopColor]).toEqual([computed("Canvas"), computed("Highlight")]);
});

test("a Use that is refused has the focus back once its message is closed, and the list is where it was (off while it works, it lost the focus)", async () => {
  // (Edge takes the focus from a button that goes off; jsdom, in tests\others, leaves it)
  await open(940, 860, { refuses: "refused" });
  const list = q(".found");
  for (const name of ["others-use-average:", "others-use:h4"]) {
    const button = guide<HTMLButtonElement>(name);
    button.scrollIntoView({ block: "center" });
    const before = list.scrollTop;
    await userEvent.click(button);
    await still();
    await userEvent.click(all("dialog .btn").find(seen)!);
    await still();
    expect([q("dialog"), document.activeElement === button, list.scrollTop]).toEqual([null, true, before]);
  }
});
