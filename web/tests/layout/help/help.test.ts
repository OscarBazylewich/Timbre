// The Help window's page as Edge lays it out (src\screens\help\Window.svelte, demo J's Help): its colours light and
// dark, the contents' rows (closed groups first, long rows on more lines, never wider than the column), its edges, and
// its page beside the contents at the window's smallest size. Ported from tests\ui\test_help.py. Renamed because the
// demos' look changed what they check (demo J's Help has no cards: the contents and the page are on the window's own
// colour with a line between them, the search box 14 px from the window's edges and the page's words 28 px from
// that line; now "help: its links in the accent's text colour…" and "help: the search box and the contents start…"):
//   "help: its page and contents are cards as the rest of the app, its links in the accent's text colour, the entry
//    asked for alone on the page and chosen in the contents (its group open), light and dark"
//   "help: its words and lists start CARD (16 px) from the window's edges, as every window's"
// The window's own sizes (1000 x 760, at least 680 x 420, within the screen) are Rust's: tests\e2e\help.test.mts.

import { afterEach, expect, test } from "vitest";
import { render } from "@testing-library/svelte";
import { commands, userEvent } from "vitest/browser";
import Window from "../../../src/screens/help/Window.svelte";
import { focusRing } from "../../../src/lib/api/focus-ring";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { computed, nextFrame, windowColour } from "../drawn";

afterEach(() => {
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
});

/** The Help window's page in a host of the window's inner size, at an entry. */
async function open(width: number, height: number, entry?: string) {
  standIn({ win_args: entry ? { entry } : {}, help_hover: null, help_open: "in front" });
  const host = document.createElement("div");
  host.style.cssText = `width: ${width}px; height: ${height}px; position: relative; overflow: hidden`;
  document.body.append(host);
  render(Window, { target: host });
  for (let i = 0; i < 50 && !host.querySelector(".help"); i++) await nextFrame();
  await nextFrame();
  const q = <T extends Element = HTMLElement>(s: string) => host.querySelector<T>(s) as T;
  return { host, q, rows: () => [...host.querySelectorAll<HTMLElement>("[role='treeitem']")] };
}

const rect = (el: Element) => el.getBoundingClientRect();

test("help: its links in the accent's text colour, the entry asked for alone on the page and chosen in the contents (its group open), light and dark", async () => {
  const seen: Record<string, unknown> = {};
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    const w = await open(1000, 760, "rig-tags");
    const links = [...w.host.querySelectorAll(".help-page a")].map((a) => getComputedStyle(a).color);
    const chosen = w.q("[role='treeitem'][aria-selected='true']");
    seen[look] = {
      links: [...new Set(links)].join() === computed("var(--accent-text)", "color") && links.length > 0,
      chosen: chosen.dataset.row,
      fill: getComputedStyle(chosen).backgroundColor === computed("var(--tint)"),
      words: getComputedStyle(chosen).color === computed("var(--accent-text)", "color"),
      group: w.q("[data-row='g-rigs-and-measurements']").getAttribute("aria-expanded"),
      alone: w.host.querySelectorAll(".help-page h2, .help-page h3").length,
      // (the contents and the page on the window's own colour, no card of their own)
      page: [w.q(".help-page"), w.q(".help-nav")].every((x) => getComputedStyle(x).backgroundColor === "rgba(0, 0, 0, 0)") &&
        windowColour() === computed("var(--bg)"),
    };
    w.host.remove();
  }
  const want = { links: true, chosen: "rig-tags", fill: true, words: true, group: "true", alone: 1, page: true };
  expect(seen).toEqual({ light: want, dark: want });
});

test("help: the contents start with their groups closed (a few rows), and no entry is wider than the list", async () => {
  const w = await open(1000, 760);
  const start = [w.rows().length, w.rows().some((r) => r.getAttribute("aria-expanded") === "true")];
  // (Frequent problems open: the long questions; and a group of All settings, two rows in)
  w.q("[data-row='questions'] .chev").click();
  w.q("[data-row='settings'] .chev").click();
  await nextFrame();
  w.q("[data-row='sg-target-adjust-your-target'] .chev").click();
  await nextFrame();
  const tree = rect(w.q("[role='tree']"));
  const wide = w.rows().flatMap((r) => {
    const words = r.querySelector<HTMLElement>(".words") as HTMLElement;
    const b = rect(r);
    const cut = words.scrollWidth > words.clientWidth + 1 || words.scrollHeight > words.clientHeight + 1;
    return b.right > tree.right + 0.5 || cut ? [`${r.dataset.row} ${Math.round(b.right)} ${Math.round(tree.right)}`] : [];
  });
  const lines = w.rows().filter((r) => rect(r).height > 40).length;
  expect({ start, wide, wrapped: lines > 0 }).toEqual({ start: [8, false], wide: [], wrapped: true });
});

test("help: the search box and the contents start 14 px from the window's left and top edges, the page's words 28 px from the line beside the contents, as demo J's Help", async () => {
  const w = await open(1000, 760, "set-best-fit-filter-counts");
  const win = rect(w.host);
  const box = rect(w.q(".textbox.search"));
  const nav = rect(w.q(".help-nav"));
  const heading = rect(w.q(".help-page h2"));
  const tree = rect(w.q("[role='tree']"));
  expect({
    left: Math.round(box.left - win.left),
    top: Math.round(box.top - win.top),
    contents: Math.round(tree.left - win.left),
    column: Math.round(nav.width),
    words: Math.round(heading.left - nav.right),
  }).toEqual({ left: 14, top: 14, contents: 14, column: 270, words: 28 });
});

test("help: a group opened or closed in the contents moves neither the page nor the contents; a row chosen comes in sight and its page shows from its top", async () => {
  const frames = async () => {
    for (let i = 0; i < 3; i++) await nextFrame();
  };
  const chevron = async (w: Awaited<ReturnType<typeof open>>, row: string) => {
    w.q(`[data-row='${row}'] .chev`).click();
    await frames();
  };
  // (the page: a long entry scrolled down, then Frequent problems opened and closed)
  const a = await open(1000, 500, "load-eq");
  const page = a.q(".help-page");
  page.scrollTop = 300;
  const set = page.scrollTop;
  await chevron(a, "questions");
  const opened = page.scrollTop;
  await chevron(a, "questions");
  const closed = page.scrollTop;
  a.host.remove();
  // (the contents: opened at a setting far down, so they start scrolled to it; then at their top, a group opened)
  const b = await open(1000, 420, "set-best-fit-filter-counts");
  const tree = b.q("[role='tree']");
  const inSight = (row: string) => {
    const r = rect(b.q(`[data-row='${row}']`));
    return r.top >= rect(tree).top - 0.5 && r.bottom <= rect(tree).bottom + 0.5;
  };
  const start = [tree.scrollTop > 0, inSight("set-best-fit-filter-counts")];
  tree.scrollTop = 0;
  await chevron(b, "g-curves-and-sound");
  const group = [tree.scrollTop, b.q("[data-row='g-curves-and-sound']").getAttribute("aria-expanded")];
  b.q(".help-page").scrollTop = 50;
  tree.dispatchEvent(new KeyboardEvent("keydown", { key: "End", bubbles: true }));
  await frames();
  const last = b.rows().at(-1)?.dataset.row ?? "";
  const chosen = [b.q("[role='treeitem'][aria-selected='true']").dataset.row === last, inSight(last), b.q(".help-page").scrollTop];
  expect({ page: [set, opened, closed], start, group, chosen }).toEqual({
    page: [300, 300, 300],
    start: [true, true],
    group: [0, "true"],
    chosen: [true, true, 0],
  });
});

test("help: Tab from the search box into the contents with no current row makes the first row the current one, ringed while the keys are in use, as 1.7.17's tree; a click below the rows gives the contents the focus with no row marked", async () => {
  const w = await open(1000, 760);
  const stopRing = focusRing();
  try {
    await userEvent.click(w.q("input[data-guide='help-search']"));
    await userEvent.keyboard("{Tab}");
    await nextFrame();
    const tree = w.q("[role='tree']");
    const current = w.host.querySelector<HTMLElement>("[role='treeitem'][aria-selected='true']");
    const tabbed = {
      focus: document.activeElement === tree,
      current: current?.dataset.row ?? null,
      ring: current ? getComputedStyle(current).outlineStyle : "none",
      named: tree.getAttribute("aria-activedescendant"),
    };
    w.host.remove();
    const v = await open(1000, 760);
    const tree2 = v.q("[role='tree']");
    await userEvent.click(tree2, { position: { x: 40, y: rect(tree2).height - 8 } });
    await nextFrame();
    const clicked = { focus: document.activeElement === tree2, current: v.host.querySelector("[aria-selected='true']") };
    expect({ tabbed, clicked }).toEqual({
      tabbed: { focus: true, current: "start", ring: "solid", named: "help-row-start" },
      clicked: { focus: true, current: null },
    });
  } finally {
    stopRing();
  }
});

test("help: at the window's smallest size (680 x 420) the page beside the contents is still wide enough to read (300 px or more), and the contents and the page scroll in their own column", async () => {
  const w = await open(680, 420, "load-eq");
  const page = w.q(".help-page");
  const tree = w.q("[role='tree']");
  w.q("[data-row='questions'] .chev").click();
  w.q("[data-row='g-curves-and-sound'] .chev").click();
  await nextFrame();
  expect({
    page: rect(page).width >= 300,
    pageScrolls: page.scrollHeight > page.clientHeight && rect(page).bottom <= rect(w.host).bottom + 0.5,
    treeScrolls: tree.scrollHeight > tree.clientHeight && rect(tree).bottom <= rect(w.host).bottom + 0.5,
    box: rect(w.q(".textbox.search")).width > 200,
  }).toEqual({ page: true, pageScrolls: true, treeScrolls: true, box: true });
});
