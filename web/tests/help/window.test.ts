// The Help window's page (src\screens\help\Window.svelte) with Rust stood in for: where it opens (its args, then the
// newest entry Rust sends), the contents' keys, the search, the links, and the names of its parts. Ported from
// tests\ui\test_help.py (names kept); the window's place among the app's windows is the e2e tests' (help.test.mts).

import { afterEach, expect, test, vi } from "vitest";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { flushSync } from "svelte";
import Window from "../../src/screens/help/Window.svelte";
import { BY_ID } from "../../src/lib/help/data";
import { TIP_DELAY_MS, shownTip } from "../../src/lib/ui/tooltip";
import { also, called, conventionProblems, useKit } from "../kit";
import { OURS, PY } from "./fixture";

useKit({ win_args: {}, help_hover: null, help_open: "in front" });

afterEach(() => cleanup());

async function open(entry?: string) {
  if (entry) also({ win_args: { entry } });
  const r = render(Window);
  await waitFor(() => {
    if (!r.container.querySelector(".help")) throw new Error("not drawn yet");
  });
  const c = r.container;
  return {
    c,
    tree: c.querySelector<HTMLElement>("[role='tree']")!,
    page: c.querySelector<HTMLElement>("[aria-label='Help page']")!,
    box: c.querySelector<HTMLInputElement>("input[data-guide='help-search']")!,
    heading: () => c.querySelector(".help-page h2")?.textContent ?? "",
    rows: () => [...c.querySelectorAll<HTMLElement>("[role='treeitem']")].map((r) => r.dataset.row),
    current: () => c.querySelector<HTMLElement>("[role='treeitem'][aria-selected='true']")?.dataset.row ?? null,
    open: () => [...c.querySelectorAll<HTMLElement>("[role='treeitem'][aria-expanded='true']")].map((r) => r.dataset.row),
  };
}

async function key(el: HTMLElement, k: string) {
  await fireEvent.keyDown(el, { key: k });
}

async function type(box: HTMLInputElement, words: string) {
  box.value = words;
  await fireEvent.input(box);
}

test("Help: the first time at How to make an EQ; opened at an entry, that entry's page with its row chosen and its groups open; the newest entry Rust sends wins; asked with no entry it keeps its page", async () => {
  const first = await open();
  const start = [first.heading(), first.current(), first.open()];
  cleanup();
  const w = await open("set-best-fit-filter-counts");
  const asked = [w.heading(), w.current(), w.open()];
  await emit("help-entry", "q-error");
  flushSync();
  const newest = [w.heading(), w.current()];
  await emit("help-entry", null);
  flushSync();
  expect({ start, asked, newest, kept: w.heading() }).toEqual({
    start: ["How to make an EQ", null, []],
    asked: ["Filter counts to try", "set-best-fit-filter-counts", ["settings", "sg-settings-fit"]],
    newest: [BY_ID.get("q-error")?.title, "q-error"],
    kept: BY_ID.get("q-error")?.title,
  });
});

test("help: the arrow keys in the contents open the entry (or group) they go to; Left and Right close and open a group", async () => {
  const w = await open("start");
  w.tree.focus();
  await key(w.tree, "ArrowDown");
  const down = w.current();
  const downPage = w.heading();
  await key(w.tree, "ArrowRight"); // (a group row: the Right key opens it, as before)
  const opened = w.open().includes("questions");
  await key(w.tree, "ArrowDown");
  const entry = w.current();
  const entryPage = w.heading();
  await key(w.tree, "ArrowUp");
  await key(w.tree, "ArrowLeft"); // (and the Left key closes it)
  const closed = !w.open().includes("questions");
  expect([down, downPage, opened, entry, entryPage, closed]).toEqual([
    "questions",
    PY.ui.questions,
    true,
    "q-error",
    BY_ID.get("q-error")?.title,
    true,
  ]);
});

test("help: the contents given the focus by the keys with no current row make the first row the current one (named for a screen reader), and Down goes on from it; given the focus by a press of the pointer, no row", async () => {
  const w = await open();
  w.tree.focus();
  flushSync();
  const tabbed = [w.current(), w.tree.getAttribute("aria-activedescendant"), w.heading()];
  await key(w.tree, "ArrowDown");
  const down = w.current();
  cleanup();
  const p = await open();
  await fireEvent.pointerDown(p.tree);
  p.tree.focus();
  await fireEvent.pointerUp(p.tree);
  const pressed = [document.activeElement === p.tree, p.current()];
  // (the pointer let go, the keys' focus comes back: the first row is marked then)
  p.tree.blur();
  p.tree.focus();
  flushSync();
  expect({ tabbed, down, pressed, after: p.current() }).toEqual({
    tabbed: ["start", "help-row-start", "How to make an EQ"],
    down: "questions",
    pressed: [true, null],
    after: "start",
  });
});

test("help: Left on a row that a search hid goes to its group and clears the search, in the search box too", async () => {
  const w = await open("q-error");
  await type(w.box, "zzzz");
  const hidden = [w.rows().length, w.current()];
  w.tree.focus();
  await key(w.tree, "ArrowLeft");
  expect({ hidden, box: w.box.value, current: w.current(), heading: w.heading(), open: w.open() }).toEqual({
    hidden: [0, null],
    box: "",
    current: "questions",
    heading: PY.ui.questions,
    open: ["questions"],
  });
});

test("help: Enter in the contents opens the chosen entry", async () => {
  const w = await open("start");
  w.tree.focus();
  // (a row made the current one without opening it: a search's result, the search then cleared by hand)
  await type(w.box, "rig change database");
  await type(w.box, "");
  await fireEvent.click(w.c.querySelector<HTMLElement>("[data-row='start']")!);
  const startPage = w.heading();
  await key(w.tree, "End");
  const last = w.current();
  await key(w.tree, "Enter");
  expect([startPage, last !== "start", w.heading() === (BY_ID.get(last ?? "")?.title ?? PY.ui.settings)]).toEqual([
    "How to make an EQ",
    true,
    true,
  ]);
});

test("help: a search keeps the entries with its words, each group with one open; F1's entry (a setting) opens its group and is alone on the page; the page is named for a screen reader (“Help page”)", async () => {
  const w = await open("start");
  await type(w.box, "filter");
  const rows = w.c.querySelectorAll<HTMLElement>("[role='treeitem']");
  const groups = [...rows].filter((r) => r.hasAttribute("aria-expanded"));
  const found = [...rows].filter((r) => !r.hasAttribute("aria-expanded") && r.dataset.row !== "start");
  const search = [
    found.length > 0,
    groups.every((g) => g.getAttribute("aria-expanded") === "true"),
    found.every((r) => JSON.stringify(BY_ID.get(r.dataset.row ?? "")).toLowerCase().includes("filter")),
  ];
  await type(w.box, "");
  await emit("help-entry", "set-best-fit-filter-counts");
  flushSync();
  const setting = [w.current(), w.open().includes("sg-settings-fit"), w.page.querySelectorAll("h2, h3").length];
  expect({ search, setting, name: w.page.getAttribute("aria-label") }).toEqual({
    search: [true, true, true],
    setting: ["set-best-fit-filter-counts", true, 1],
    name: PY.ui.page,
  });
});

test("Help: a Related link opens its entry, its groups open and its row chosen, from the page's top; a search that hid it is cleared", async () => {
  const w = await open("set-best-fit-filter-counts");
  await type(w.box, "pre-amp clipping");
  w.page.scrollTop = 40;
  await emit("help-entry", "set-best-fit-filter-counts");
  flushSync();
  const cleared = w.box.value;
  const link = w.page.querySelector<HTMLAnchorElement>("a[href='#simplest']")!;
  w.page.scrollTop = 40;
  await fireEvent.click(link);
  expect([cleared, w.heading(), w.current(), w.open().includes("g-best-fit-and-the-error"), w.page.scrollTop, location.hash]).toEqual([
    "",
    BY_ID.get("simplest")?.title,
    "simplest",
    true,
    0,
    "",
  ]);
});

test("Help: the search box's ✕ clears the search: the box empty with the keys in it, all the rows back (the groups closed but the one of the entry shown), the page where it was", async () => {
  // (1.7.17's contents after "rig" was typed at How to make an EQ, then cleared)
  const want = PY.searches.find((s) => s.q === "rig" && s.cleared)!;
  const w = await open("start");
  await type(w.box, "rig");
  const heading = w.heading();
  w.page.scrollTop = 40;
  await fireEvent.click(w.c.querySelector<HTMLElement>(".textbox.search button.clear")!);
  flushSync();
  expect({
    box: w.box.value,
    focus: document.activeElement === w.box,
    rows: w.rows().filter((id) => !OURS.has(id ?? "")),
    open: w.open(),
    clear: w.c.querySelector(".textbox.search button.clear"),
    page: [w.heading(), w.page.scrollTop],
  }).toEqual({ box: "", focus: true, rows: want.rows, open: want.open, clear: null, page: [heading, 40] });
});

test("Help: the search box, the contents and the page are named as 1.7.17 names them, and every control has its name for the Guide", async () => {
  const w = await open("sg-settings-fit");
  expect({
    placeholder: w.box.placeholder,
    contents: w.tree.getAttribute("aria-label"),
    page: w.page.getAttribute("aria-label"),
    problems: conventionProblems(w.c),
  }).toEqual({ placeholder: PY.ui.placeholder, contents: PY.ui.contents, page: PY.ui.page, problems: [] });
});

test("Help: a click on a row opens its page; a click on a group's chevron opens or closes the group only", async () => {
  const w = await open("start");
  await fireEvent.click(w.c.querySelector<HTMLElement>("[data-row='g-eq-and-filters'] .chev")!);
  const byChevron = [w.open(), w.heading()];
  await fireEvent.click(w.c.querySelector<HTMLElement>("[data-row='q-error']") ?? w.c.querySelector<HTMLElement>("[data-row='questions']")!);
  const row = w.heading();
  await fireEvent.dblClick(w.c.querySelector<HTMLElement>("[data-row='questions']")!);
  expect({ byChevron, row, double: w.open() }).toEqual({
    byChevron: [["g-eq-and-filters"], "How to make an EQ"],
    row: PY.ui.questions,
    double: ["questions", "g-eq-and-filters"],
  });
  // (the commands the window called: its args only, no Help asked for by itself)
  expect(called().map((x) => x.name)).toEqual(["win_args"]);
});

test("Help: a row of the contents shows its words as its tooltip, a long question's too (its words go on to more lines, never cut)", async () => {
  const w = await open("q-many");
  const row = w.c.querySelector<HTMLElement>("[data-row='q-many']")!;
  vi.useFakeTimers();
  try {
    row.dispatchEvent(new PointerEvent("pointerenter", { clientX: 10, clientY: 10 }));
    vi.advanceTimersByTime(TIP_DELAY_MS + 10);
    const tip = shownTip();
    row.dispatchEvent(new PointerEvent("pointerleave"));
    expect([tip, row.textContent?.trim(), row.hasAttribute("aria-description")]).toEqual([
      BY_ID.get("q-many")?.title,
      BY_ID.get("q-many")?.title,
      false,
    ]);
  } finally {
    vi.useRealTimers();
  }
});
