// Drop-down lists as Edge draws them (lib\ui\Select.svelte): one look for a short list and a long one, a short list
// showing every choice whole, the gray placeholder, the choice whole at the box's own size and "…" when narrower, the
// long list's size and place. Ported from tests\ui\test_search_combo.py. Renamed because the demos' look changed what
// it checks (T11: demo J's open list marks the chosen row by its words and a tick, no fill and no bar):
//   "drop-down lists: one look, short or long (with its search box): on the menus' colour in a thin border, the
//    chosen row filled with the accent's bar beside it, the long one's list without a box of its own and its look the
//    theme's; light and dark"

import { afterEach, expect, test } from "vitest";
import { flushSync } from "svelte";
import { render } from "@testing-library/svelte";
import { commands, userEvent } from "vitest/browser";
import Select from "../../src/lib/ui/Select.svelte";
import type { SelectItem } from "../../src/lib/ui/select";
import { apart, computed, drawn, hexOf, nextFrame, windowColour } from "./drawn";

const items = (texts: string[]): SelectItem[] => texts.map((text) => ({ value: text, text }));
const LONG = "Truthear GATe (Wide Bore Tips) (L800 IEM)  (10 files)";

afterEach(() => {
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
});

async function look(scheme: "light" | "dark") {
  await commands.colorScheme(scheme);
  await nextFrame();
}

/** The open list's element, and the box's own. */
const openList = () => document.querySelector<HTMLElement>(".select-list")!;
const shownText = (box: Element) => box.querySelector<HTMLElement>(".t.shown")!;

async function open(box: HTMLElement) {
  await userEvent.click(box);
  flushSync();
  await nextFrame();
}

test(
  "drop-down lists: one look, short or long (with its search box): on the menus' colour in a thin line, the " +
    "chosen row in the accent's text colour with a tick at its right (demo J's open list), the long one's rows " +
    "without a box of their own; light and dark",
  async () => {
    const short = render(Select<string>, { props: { items: items(["Best fit", "Website AutoEQ (find best settings)", "Website AutoEQ (one run)"]), value: "Website AutoEQ (find best settings)", name: "Short" } });
    const long = render(Select<string>, { props: { items: items(Array.from({ length: 20 }, (_, i) => `Choice ${i + 1}`)), value: "Choice 2", name: "Long" } });
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      const win = hexOf(drawn(windowColour()));
      const menu = drawn(computed("var(--menu)"), win);
      const line = drawn(computed("var(--line)"), hexOf(menu));
      const accentText = drawn(computed("var(--accent-text)"), hexOf(menu));
      for (const [kind, r] of [
        ["short", short],
        ["long", long],
      ] as const) {
        await open(r.getByRole("combobox", { name: kind === "short" ? "Short" : "Long" }));
        const list = openList();
        const s = getComputedStyle(list);
        const chosen = list.querySelector<HTMLElement>(".mi.selected")!;
        const rows = getComputedStyle(list.querySelector(".rows")!);
        seen[`${scheme} ${kind}`] = {
          surface: apart(drawn(s.backgroundColor, win), menu) <= 1,
          edge: s.borderTopWidth === "1px" && apart(drawn(s.borderTopColor, hexOf(menu)), line) <= 1,
          chosen: apart(drawn(getComputedStyle(chosen).color, hexOf(menu)), accentText) <= 1,
          tick: chosen.querySelector("[data-icon='check']") !== null,
          unfilled: getComputedStyle(chosen).backgroundColor === "rgba(0, 0, 0, 0)",
          rowsBox: rows.backgroundColor === "rgba(0, 0, 0, 0)" && rows.borderTopWidth === "0px",
        };
        await userEvent.keyboard("{Escape}");
      }
    }
    const want = { surface: true, edge: true, chosen: true, tick: true, unfilled: true, rowsBox: true };
    expect(seen).toEqual({ "light short": want, "light long": want, "dark short": want, "dark long": want });
  },
);

test(
  "drop-down lists: a short list shows every choice whole, as wide as its longest name (a drop-down narrower " +
    "than it, as a name's in a small window) and all of them in sight",
  async () => {
    const texts = ["Short", LONG, ...Array.from({ length: 13 }, (_, i) => `Choice ${i + 1}`)];
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      const r = render(Select<string>, { props: { items: items(texts), value: "Short", name: "Names", width: 160 } });
      await open(r.getByRole("combobox", { name: "Names" }));
      const list = openList();
      const box = list.getBoundingClientRect();
      const rows = [...list.querySelectorAll<HTMLElement>(".mi")];
      seen[scheme] = {
        count: rows.length,
        whole: rows.every((row) => {
          const words = row.querySelector<HTMLElement>(".grow")!;
          return words.scrollWidth <= words.clientWidth;
        }),
        inSight: rows.every((row) => {
          const b = row.getBoundingClientRect();
          return b.top >= box.top && b.bottom <= box.bottom;
        }),
        wider: box.width > 160,
      };
      await userEvent.keyboard("{Escape}");
      r.unmount();
    }
    const want = { count: 15, whole: true, inSight: true, wider: true };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "drop-down lists: with a placeholder and nothing chosen, a drop-down (short, or long with its search box) " +
    "shows the placeholder in gray (the text boxes' placeholder colour), keeps nothing chosen when sorted, " +
    "opens its list with no row marked as chosen, shows a chosen row in the text's colour, and shows the " +
    "placeholder again with nothing chosen; light and dark",
  async () => {
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      const win = hexOf(drawn(windowColour()));
      const field = hexOf(drawn(computed("var(--field)"), win));
      const muted = drawn(computed("var(--muted)"), field);
      const ink = drawn(computed("var(--ink)"), field);
      for (const [kind, n] of [
        ["short", 3],
        ["long", 20],
      ] as const) {
        const chosen: string[] = [];
        const list = [{ value: "other", text: "Not in the list" }, ...items(Array.from({ length: n }, (_, i) => `App ${n - i}`))];
        const r = render(Select<string>, {
          props: { items: list, value: null, placeholder: "Select your EQ app", name: "Your EQ app", sort: true, pinned: 1, width: 300, onchoose: (v: string) => chosen.push(v) },
        });
        const box = r.getByRole("combobox", { name: "Your EQ app" });
        const first = [shownText(box).textContent, apart(drawn(getComputedStyle(shownText(box)).color, field), muted) <= 1];
        await open(box);
        const pop = openList();
        const order = [...pop.querySelectorAll(".mi .grow")].slice(0, 2).map((g) => g.textContent);
        const marked = pop.querySelectorAll(".mi.active, .mi.selected, [aria-selected='true']").length;
        const search = pop.querySelector("input[placeholder='Search…']") !== null;
        await userEvent.click(pop.querySelectorAll(".mi")[2]);
        flushSync();
        const picked = [shownText(box).textContent, apart(drawn(getComputedStyle(shownText(box)).color, field), ink) <= 1, [...chosen]];
        await r.rerender({ value: null });
        flushSync();
        seen[`${scheme} ${kind}`] = { first, order, marked, search, picked, again: shownText(box).textContent };
        r.unmount();
      }
    }
    const want = (search: boolean) => ({
      first: ["Select your EQ app", true],
      order: ["Not in the list", "App 1"],
      marked: 0,
      search,
      picked: ["App 2", true, ["App 2"]],
      again: "Select your EQ app",
    });
    expect(seen).toEqual({ "light short": want(false), "light long": want(true), "dark short": want(false), "dark long": want(true) });
  },
);

const OWN_SIZE = [
  ["6", "12", "24", "48", "96"],
  ["A", "B"],
  ["100000", "1"],
  ["All rigs", "711", "5128"],
  ["Frequency response (not compensated)", "Difference from a target"],
];

/** Each drop-down at its own size, each choice chosen in turn: the choices cut, if any; then the widest one's box
 * made narrower. */
async function ownSize(narrower: (own: number) => number) {
  const host = document.createElement("div");
  host.style.cssText = "display: flex; flex-direction: column; align-items: flex-start; gap: 8px";
  document.body.append(host);
  const cut: string[] = [];
  let narrow = { overflows: false, ellipsis: "" };
  for (const texts of OWN_SIZE) {
    const r = render(Select<string>, { target: host, props: { items: items(texts), value: texts[0], name: texts[0] } });
    const box = r.getByRole("combobox", { name: texts[0] });
    for (const t of texts) {
      await r.rerender({ value: t });
      flushSync();
      const words = shownText(box);
      if (words.textContent !== t || words.scrollWidth > words.clientWidth) cut.push(t);
    }
    if (texts === OWN_SIZE[4]) {
      await r.rerender({ value: texts[0] });
      flushSync();
      box.style.width = `${narrower(box.getBoundingClientRect().width)}px`;
      const words = shownText(box);
      narrow = { overflows: words.scrollWidth > words.clientWidth, ellipsis: getComputedStyle(words).textOverflow };
    }
  }
  host.remove();
  return { cut, narrow };
}

test(
  "drop-down lists: at its own size a drop-down shows each of its choices whole (\"48\", not \"…\"); made " +
    "narrower than its choice, the choice ends in “…”; light and dark",
  async () => {
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      seen[scheme] = await ownSize(() => 120);
    }
    const want = { cut: [], narrow: { overflows: true, ellipsis: "ellipsis" } };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "drop-down lists: made only 3 px narrower than its choice, a drop-down shows the choice with “…” at its end " +
    "(not the whole choice cut by the edge); light and dark",
  async () => {
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      seen[scheme] = (await ownSize((own) => own - 3)).narrow;
    }
    const want = { overflows: true, ellipsis: "ellipsis" };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "drop-down lists: a long list is as wide as its longest row up to 520 px, shows up to 14 rows, and opens " +
    "below its drop-down, or above it when there is more room there, inside the window",
  async () => {
    const texts = [`${LONG} ${LONG} ${LONG}`, ...Array.from({ length: 39 }, (_, i) => `App ${i + 1}`)];
    const seen: Record<string, unknown> = {};
    for (const at of ["top", "bottom"] as const) {
      const host = document.createElement("div");
      host.style.cssText = `position: fixed; left: 40px; ${at}: 20px`;
      document.body.append(host);
      const r = render(Select<string>, { target: host, props: { items: items(texts), value: "App 1", name: "Apps", width: 200 } });
      const box = r.getByRole("combobox", { name: "Apps" });
      await open(box);
      const list = openList().getBoundingClientRect();
      const rows = openList().querySelector<HTMLElement>(".rows")!;
      const b = box.getBoundingClientRect();
      seen[at] = {
        width: list.width <= 520 && list.width > 400,
        rows: Math.round(rows.clientHeight / 32),
        side: list.top >= b.bottom ? "below" : list.bottom <= b.top ? "above" : "over",
        inside: list.top >= 0 && list.bottom <= innerHeight && list.left >= 0 && list.right <= innerWidth,
      };
      await userEvent.keyboard("{Escape}");
      host.remove();
    }
    expect(seen).toEqual({
      top: { width: true, rows: 14, side: "below", inside: true },
      bottom: { width: true, rows: 14, side: "above", inside: true },
    });
  },
);

test(
  "drop-down lists: a long list keeps the height it opened with while its search hides rows (search_combo.py " +
    "gives it a fixed size), so one opened above its drop-down stays against it, as one opened below does",
  async () => {
    const texts = Array.from({ length: 40 }, (_, i) => `App ${i + 1}`);
    const seen: Record<string, unknown> = {};
    for (const at of ["top", "bottom"] as const) {
      const host = document.createElement("div");
      host.style.cssText = `position: fixed; left: 40px; ${at}: 20px`;
      document.body.append(host);
      const r = render(Select<string>, { target: host, props: { items: items(texts), value: "App 1", name: "Apps", width: 200 } });
      const box = r.getByRole("combobox", { name: "Apps" });
      await open(box);
      const opened = openList().getBoundingClientRect();
      const b = box.getBoundingClientRect();
      const gap = (list: DOMRect) => (at === "top" ? list.top - b.bottom : b.top - list.bottom);
      const sizes: Record<string, unknown> = { opened: [gap(opened), Math.round(opened.height)] };
      for (const typed of ["App 3", "App 40", "zzz"]) {
        await userEvent.fill(r.getByRole("combobox", { name: "Search Apps" }), typed);
        flushSync();
        await nextFrame();
        const list = openList().getBoundingClientRect();
        sizes[typed] = [gap(list), list.height === opened.height, openList().querySelectorAll(".mi").length];
      }
      seen[at] = sizes;
      await userEvent.keyboard("{Escape}");
      host.remove();
    }
    // ("App 3": App 3, 13, 23 and 30 to 39; "zzz": the "No results" row)
    const want = { opened: [2, 496], "App 3": [2, true, 13], "App 40": [2, true, 1], zzz: [2, true, 1] };
    expect(seen).toEqual({ top: want, bottom: want });
  },
);
