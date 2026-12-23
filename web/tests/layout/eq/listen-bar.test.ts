// Listen's bar and Your EQs to compare as Edge lays them out: what fits at each window size, the versions' marks in the
// graph's colours, the columns of the EQs to compare, and the keys with the real focus. Ported from
// tests\listen\test_listen_card.py and test_listen_keeps_the_focus.py (names kept).

import { waitFor } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { commands, userEvent } from "vitest/browser";
import { closeBubble, say } from "../../../src/lib/ui/bubbles.svelte";
import { shownTip } from "../../../src/lib/ui/tooltip";
import { drawnAgain, putBack, rect, SIZES } from "../../eq-filters/laid";
import { focused, pin, pins } from "../../eq-listen/fixture";
import { laidOut, type Laid } from "../../eq-listen/laid";
import { apart, computed, drawn } from "../drawn";

afterEach(putBack);

const LONG = "An EQ with a name that is much too long for any button of the bar or box, 2026 edition";
const controls = (w: Laid) => [...w.bar().querySelectorAll<HTMLElement>("[data-guide]")];
/** Controls that lie over another one, and those past the bar's sides. */
function wrong(w: Laid) {
  const [all, bar] = [controls(w), rect(w.bar())];
  const over = all.filter((a, i) =>
    all.slice(i + 1).some((b) => {
      const [p, q] = [rect(a), rect(b)];
      return p.left < q.right - 0.5 && q.left < p.right - 0.5 && p.top < q.bottom - 0.5 && q.top < p.bottom - 0.5;
    }),
  );
  const out = all.filter((el) => rect(el).left < bar.left || rect(el).right > bar.right + 0.5);
  const cut = all.filter((el) => el.matches("button:not([role='radio'])") && el.scrollWidth > el.clientWidth);
  return [...over, ...out, ...cut].map((el) => el.dataset.guide);
}

test("the chosen sound's name shows whole in a large window, and where the bar has two lines", async () => {
  const w = await laidOut(1440, 860, { list: pins(1) });
  await w.sound("tone");
  const whole = () => {
    const name = w.guide("listen-sound")!.querySelector<HTMLElement>(".shown")!;
    return [name.textContent!.trim(), name.scrollWidth <= name.clientWidth];
  };
  const large = whole();
  await w.size(900, 700);
  expect([w.bar().querySelector(".two") !== null, large, whole()]).toEqual([
    true,
    ["Tone (select a frequency)", true],
    ["Tone (select a frequency)", true],
  ]);
});

test("a message at the window's bottom shows over the bar, not on it, also as the bar grows; with no bar it is at the bottom", async () => {
  const w = await laidOut(1200, 760, { list: pins(1) });
  const message = () => rect(document.querySelector("[data-bubble='say']")!);
  say("Added “Forum EQ” to EQs to compare");
  await w.drawn();
  const one = message().bottom;
  expect(one).toBeLessThanOrEqual(rect(w.bar()).top);
  await w.sound("tone");
  await expect.poll(() => message().bottom <= rect(w.bar()).top && message().bottom < one).toBe(true);
  w.eq.curves = null;
  w.eq.showEq(null);
  await expect.poll(() => w.c.querySelector("[data-guide='listen-play']")).toBeNull();
  await expect.poll(() => 760 - message().bottom).toBeLessThan(40);
  closeBubble("say");
});

test("the bar fits every window size with each sound, the blind test and many versions: nothing is cut, lies over another control or goes past its sides, and it leaves room for the page", async () => {
  const list = [...pins(8), pin("long", LONG, { color: 3 })];
  const w = await laidOut(1200, 760, { list });
  const seen = [];
  for (const source of ["music", "tone", "file"] as const) {
    await w.sound(source);
    if (source === "file") {
      await w.click("listen-blind");
      await w.click("listen-blind-best");
    }
    for (const [width, height] of SIZES) {
      await w.size(width, height);
      const bar = w.bar();
      seen.push([source, width, height, wrong(w), bar.scrollWidth - bar.clientWidth, rect(bar).height <= height * 0.56]);
    }
  }
  expect(seen).toEqual(
    ["music", "tone", "file"].flatMap((source) => SIZES.map(([width, height]) => [source, width, height, [], 0, true])),
  );
});

test("the bar is one line, 60 px high, with two versions in the window as it opens, and two lines where there is less room", async () => {
  const w = await laidOut(1200, 760);
  const tops = () => new Set(["listen-play", "listen-sound", "listen-blind"].map((g) => Math.round(rect(w.guide(g)!).top / 10)));
  expect([rect(w.bar()).height, tops().size]).toEqual([60, 1]);
  await w.size(680, 420);
  expect(tops().size).toBe(2);
  expect(rect(w.bar()).height).toBeLessThan(100);
  await w.size(1200, 760);
  expect(rect(w.bar()).height).toBe(60);
});

test("listen: the versions take as many rows as they need, so many EQs to compare with long names keep the card within Make an EQ (it never scrolls sideways for them)", async () => {
  const w = await laidOut(1040, 760, { list: Array.from({ length: 12 }, (_, i) => pin(`p${i}`, `${i} ${LONG}`)) });
  expect(new Set([1, 5, 9, 14].map((n) => rect(w.version(n)).top)).size).toBeGreaterThan(2);
  expect(w.bar().scrollWidth).toBe(w.bar().clientWidth);
  expect(rect(w.version(14)).width).toBe(240);
  // (a name cut there is whole in its tooltip)
  expect(w.version(14).getAttribute("aria-description")).toBe(`11 ${LONG}`);
  expect(w.version(5).getAttribute("aria-description")).toBe(`2 ${LONG}\nKey 5`);
});

test("listen: drawing the versions again keeps one button group (one more was left behind with each redraw)", async () => {
  const w = await laidOut(1040, 760, { list: pins(2) });
  for (let i = 0; i < 3; i++) await w.click("listen-blind").then(() => w.click("listen-blind-stop"));
  expect(w.bar().querySelectorAll("[role='radiogroup']")).toHaveLength(1);
  expect(w.bar().querySelectorAll("[aria-checked='true']")).toHaveLength(1);
});

test("listen: each version is marked in its curve's colour on the graph (EQ off the measurement's, the selected EQ the blue of “with the EQ”, not Windows' accent; each EQ to compare its own, as beside it in the list), drawn by the theme in light and dark", async () => {
  const w = await laidOut(1200, 760, { list: pins(4), result: true });
  const curves = {
    light: ["--g-meas", "--g-with", "--g-c3", "--g-c5", "--g-c6", "--g-eq"],
    dark: ["--g-meas", "--g-with", "--g-c4", "--g-c6", "--g-eq", "--g-c5"],
  };
  const seen = new Set<string>();
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    await drawnAgain();
    curves[scheme].forEach((token, i) => {
      const want = drawn(computed(`var(${token})`));
      const mark = getComputedStyle(w.version(i + 1)).borderLeftColor;
      expect(apart(drawn(mark), want), `${scheme} ${token}`).toBeLessThanOrEqual(1);
      seen.add(mark);
      if (i < 2) return;
      const beside = getComputedStyle(w.rows()[i - 2].querySelector(".mark")!).backgroundColor;
      expect(apart(drawn(beside), want)).toBeLessThanOrEqual(1);
    });
  }
  expect(seen.size).toBeGreaterThan(curves.light.length);
});

test("Play keeps its width as it says In progress… and Stop", async () => {
  const w = await laidOut(1200, 760);
  const width = () => rect(w.guide("listen-play")!).width;
  const words = [];
  const { sound } = w.listen;
  for (const making of [false, true]) {
    sound.making = making;
    await drawnAgain();
    const play = w.guide("listen-play")!;
    words.push([play.textContent!.trim(), width(), play.scrollWidth <= play.clientWidth]);
  }
  sound.making = false;
  await w.click("listen-play");
  words.push([w.guide("listen-play")!.textContent!.trim(), width(), true]);
  expect(words).toEqual([
    ["Play", 118, true],
    ["In progress…", 118, true],
    ["Stop", 118, true],
  ]);
});

test("listen: your EQs to compare line up in columns (each name box as wide as the others, its notes, Graph and ✕ under the one above, however long the notes)", async () => {
  const note = "from a file whose own name is longer than the panel is wide, by far.txt";
  const list = [pin("a", "Short"), pin("b", LONG, { note, color: 1 }), pin("c", "No note", { note: "", color: 2 })];
  const w = await laidOut(1200, 760, { list, result: true });
  for (const [width, height] of SIZES) {
    await w.size(width, height);
    const column = (part: string) =>
      new Set(w.rows().map((r) => [rect(r.querySelector(part)!).left, part === ".about" ? 0 : rect(r.querySelector(part)!).width].join()));
    expect(["input.textbox", ".about", ".check", ".x"].map((part) => column(part).size), String(width)).toEqual([1, 1, 1, 1]);
    expect(w.panel.scrollWidth).toBe(w.panel.clientWidth);
    for (const add of ["selected", "file", "paste"]) {
      expect(rect(w.guide(`compare-add-${add}`)!).right).toBeLessThanOrEqual(rect(w.panel).right - 18);
    }
  }
  // (a note that is cut is whole in its tooltip)
  await userEvent.hover(w.rows()[1].querySelector(".about")!);
  await waitFor(() => expect(shownTip()).toBe(`1 filter · ${note}`));
});

test("listen: a click on a version's button keeps the focus on that version's button, and Space on it, two times, opens no list and does not move the page (the focus went to Ears, where the next Space opened its list)", async () => {
  const w = await laidOut(1200, 632, { list: pins(2) });
  const scrolled = () => [w.c.querySelector(".stage")!.scrollTop, w.panel.scrollTop, w.bar().scrollTop, scrollY];
  const before = scrolled();
  await userEvent.click(w.version(3));
  expect([focused(), w.active()]).toEqual(["listen-version:a", "a"]);
  await userEvent.keyboard("[Space][Space]");
  await w.drawn();
  expect([focused(), w.active(), document.querySelector("[role='listbox']"), scrolled()]).toEqual([
    "listen-version:a",
    "a",
    null,
    before,
  ]);
});

test("the Tab key goes through the bar in the order it is seen: Play, the version heard, the sound, its controls, the blind test; the arrow keys choose a version and the page stays", async () => {
  const w = await laidOut(1200, 632, { list: pins(2), choices: { src: "tone" } });
  w.guide("listen-play")!.focus();
  const way = [focused()];
  for (let i = 0; i < 9; i++) {
    await userEvent.keyboard("{Tab}");
    way.push(focused());
  }
  expect(way).toEqual([
    "listen-play",
    "listen-version:sel",
    "listen-sound",
    "listen-volume",
    "listen-same-level",
    "listen-blind",
    "listen-tone",
    "listen-tone-from",
    "listen-tone-to",
    way[9],
  ]);
  w.version(2).focus();
  const before = w.bar().scrollTop;
  await userEvent.keyboard("{ArrowRight}");
  await userEvent.keyboard("{ArrowRight}");
  await userEvent.keyboard("{Tab}");
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  expect([focused(), w.active(), w.bar().scrollTop]).toEqual(["listen-version:b", "b", before]);
});
