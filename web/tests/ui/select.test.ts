// Drop-down lists (lib\ui\Select.svelte, select.ts; search_combo.py's SearchCombo): their order, where a long list
// opens, the search box and the keys. Their look and sizes are tested in Edge: tests\layout\select.test.ts.
// Ported from tests\ui\test_search_combo.py (place_list's check), with the order and search that test_picker.py
// checked through Find.

import { afterEach, beforeEach, expect, test } from "vitest";
import { fireEvent, render } from "@testing-library/svelte";
import Select from "../../src/lib/ui/Select.svelte";
import { naturalCompare, placeList, sortItems, type SelectItem } from "../../src/lib/ui/select";
import { stubLayout } from "./stub-layout";

beforeEach(stubLayout);
afterEach(() => {
  document.body.innerHTML = "";
});

const items = (texts: string[]): SelectItem[] => texts.map((text) => ({ value: text, text }));

test(
  "drop-down lists: the long list opens below its drop-down when it fits there, else on the side with more " +
    "room and only as high as that room (its search box, at its top, stays on the screen), and not past the " +
    "screen's right",
  () => {
    const screen = { left: 0, top: 0, width: 1920, height: 1040 };
    const seen = {
      "fits below": placeList(100, 32, 200, 500, 400, screen),
      "more room above, not enough": placeList(560, 32, 200, 500, 600, screen),
      "more room below, not enough": placeList(300, 32, 200, 500, 800, screen),
      "fits above": placeList(900, 32, 200, 500, 400, screen),
      "past the right": placeList(100, 32, 1700, 500, 400, screen),
    };
    expect(seen).toEqual({
      "fits below": { x: 200, y: 134, h: 400 },
      "more room above, not enough": { x: 200, y: 0, h: 558 },
      "more room below, not enough": { x: 200, y: 334, h: 706 },
      "fits above": { x: 200, y: 498, h: 400 },
      "past the right": { x: 1420, y: 134, h: 400 },
    });
  },
);

test(
  "drop-down lists: every list A to Z with numbers as numbers (IEM 2 before IEM 10, 0.42 before 0.5), capitals " +
    "and small letters together, runs of spaces as one; the choices pinned on top stay where they are",
  () => {
    const sorted = sortItems(
      items(["Automatic", "Not in the list", "iem 10", "IEM 2", "Zeta", "alpha", "0.5 dB", "0.42 dB", "Wavelet  2", "Wavelet 10"]),
      2,
    ).map((it) => it.text);
    expect(sorted).toEqual([
      "Automatic",
      "Not in the list",
      "0.42 dB",
      "0.5 dB",
      "alpha",
      "IEM 2",
      "iem 10",
      "Wavelet  2",
      "Wavelet 10",
      "Zeta",
    ]);
    expect([naturalCompare("0.707", "0.8") < 0, naturalCompare("Item", "item"), naturalCompare("a  b", "a b")]).toEqual([true, 0, 0]);
  },
);

const APPS = items(Array.from({ length: 20 }, (_, i) => `App ${i + 1}`));

function rows(): string[] {
  return [...document.querySelectorAll("[role='option']")].map((r) => r.textContent!.trim());
}

test(
  "drop-down lists: past 15 choices the list opens with a search box (\"Search…\", its clear button): only rows " +
    "with every word typed stay, \"No results\" when none; ↑ ↓ Page Up/Down move, Enter chooses, Esc closes; a " +
    "shorter list has no search box",
  async () => {
    const chosen: string[] = [];
    const { getByRole } = render(Select<string>, { items: APPS, name: "Your EQ app", value: "App 3", onchoose: (v: string) => chosen.push(v) });
    const box = getByRole("combobox", { name: "Your EQ app" });
    await fireEvent.click(box);
    const search = getByRole("combobox", { name: "Search Your EQ app" }) as HTMLInputElement;
    const opened = { placeholder: search.placeholder, focused: document.activeElement === search, rows: rows().length };
    await fireEvent.input(search, { target: { value: "app 1" } });
    const typed = rows();
    const clear = getByRole("button", { name: "Clear" });
    await fireEvent.input(search, { target: { value: "zzz" } });
    const none = { rows: rows(), says: document.querySelector(".mi.none")?.textContent };
    await fireEvent.click(clear);
    const back = rows().length;
    // (keys: after a search with no result and the clear button, the first row is marked; ↓ 1, Page Down 10, ↑ 1)
    await fireEvent.keyDown(search, { key: "ArrowDown" });
    await fireEvent.keyDown(search, { key: "PageDown" });
    await fireEvent.keyDown(search, { key: "ArrowUp" });
    const marked = document.querySelector(".mi.active")?.textContent?.trim();
    await fireEvent.keyDown(search, { key: "Enter" });
    const afterEnter = { open: box.getAttribute("aria-expanded"), shown: box.querySelector(".t.shown")?.textContent, chosen: [...chosen] };
    await fireEvent.click(box);
    await fireEvent.keyDown(getByRole("combobox", { name: "Search Your EQ app" }), { key: "Escape" });
    expect({ opened, typed, none, back, marked, afterEnter, closedByEsc: box.getAttribute("aria-expanded") }).toEqual({
      opened: { placeholder: "Search…", focused: true, rows: 20 },
      typed: ["App 1", "App 10", "App 11", "App 12", "App 13", "App 14", "App 15", "App 16", "App 17", "App 18", "App 19"],
      none: { rows: [], says: "No results" },
      back: 20,
      marked: "App 11",
      afterEnter: { open: "false", shown: "App 11", chosen: ["App 11"] },
      closedByEsc: "false",
    });
    render(Select<string>, { items: APPS.slice(0, 15), name: "Short", value: "App 1" });
    await fireEvent.click(document.querySelectorAll("[role='combobox']")[1]);
    expect(document.querySelectorAll("input[placeholder='Search…']").length).toBe(0);
  },
);

test(
  "drop-down lists: ↑ ↓ on a closed drop-down choose the next or the one before (as Windows' own), and Space, F4 " +
    "or Alt+↓ open its list, which takes the keys (Esc closes it, the box has the focus again); Enter doesn't open " +
    "it (Enter is the window's); nothing chosen, ↓ chooses the first",
  async () => {
    const chosen: string[] = [];
    const { getByRole } = render(Select<string>, {
      items: items(["Best fit", "Website AutoEQ (one run)", "Manual"]),
      name: "EQ method",
      value: null,
      placeholder: "Select one",
      onchoose: (v: string) => chosen.push(v),
    });
    const box = getByRole("combobox", { name: "EQ method" });
    for (const key of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]) await fireEvent.keyDown(box, { key });
    const opens: string[][] = [];
    for (const k of [{ key: " " }, { key: "F4" }, { key: "ArrowDown", altKey: true }]) {
      box.focus();
      await fireEvent.keyDown(box, k);
      const keys = document.activeElement!;
      opens.push([box.getAttribute("aria-expanded")!, keys.getAttribute("role")!]);
      await fireEvent.keyDown(keys, { key: "Escape" });
      opens.push([box.getAttribute("aria-expanded")!, String(document.activeElement === box)]);
    }
    box.focus();
    await fireEvent.keyDown(box, { key: "Enter" });
    expect({ chosen, opens, enter: box.getAttribute("aria-expanded") }).toEqual({
      chosen: ["Best fit", "Website AutoEQ (one run)", "Manual", "Website AutoEQ (one run)"],
      enter: "false",
      opens: [
        ["true", "listbox"],
        ["false", "true"],
        ["true", "listbox"],
        ["false", "true"],
        ["true", "listbox"],
        ["false", "true"],
      ],
    });
  },
);
