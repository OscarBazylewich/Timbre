// The base components' logic and keys (lib\ui): screen-reader names, tooltips, tabs, menus, a button's menu, the
// number box's arrows, tables, tick boxes, folds, symbols. Their look is tested in Edge (tests\layout). Ported from
// tests\ui\test_theme.py. Renamed because the demos' look changed what it checks (the demos' own symbols, drawn by
// the page in their words' colour, so there is nothing to draw again or keep; now "icons: every symbol the app
// names…" here, and their colours through a change of look in tests\layout\look.test.ts, "theme: the kinds of
// button…"):
//   "icons: Windows 11's symbol beside a button's words (the words unchanged), in the theme's text colour and drawn
//    again when the theme changes; it never keeps its button"

import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createRawSnippet } from "svelte";
import { fireEvent, render, within } from "@testing-library/svelte";
import Button from "../../src/lib/ui/Button.svelte";
import Check from "../../src/lib/ui/Check.svelte";
import Field from "../../src/lib/ui/Field.svelte";
import Fold from "../../src/lib/ui/Fold.svelte";
import Icon from "../../src/lib/ui/Icon.svelte";
import Menu from "../../src/lib/ui/Menu.svelte";
import NumberBox, { REPEAT_DELAY_MS, REPEAT_MS } from "../../src/lib/ui/NumberBox.svelte";
import Radio from "../../src/lib/ui/Radio.svelte";
import Segmented from "../../src/lib/ui/Segmented.svelte";
import Table from "../../src/lib/ui/Table.svelte";
import Tabs from "../../src/lib/ui/Tabs.svelte";
import { ICON_NAMES } from "../../src/lib/ui/icons";
import { shownTip, TIP_DELAY_MS } from "../../src/lib/ui/tooltip";
import { stubLayout } from "./stub-layout";

beforeEach(stubLayout);
afterEach(() => {
  vi.useRealTimers();
});

const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

test(
  "names: a button showing only a symbol is named by its tooltip (without its end's period), a text box by its " +
    "placeholder (without its \"…\"), unless the code named it; a button with words is named by them",
  () => {
    const { getByRole } = render(Button, { icon: "delete", tooltip: "Delete from the app." });
    render(Button, { icon: "refresh", tooltip: "Find axes again", name: "Detect the axes again" });
    render(Button, { children: words("Save filters"), tooltip: "Will save: 2 files" });
    render(Field, { placeholder: "Search the help…" });
    render(Field, { placeholder: "e.g., 4-10", name: "Filter counts to try" });
    expect([
      getByRole("button", { name: "Delete from the app" }).tagName,
      document.querySelector("[aria-label='Detect the axes again']") !== null,
      document.querySelectorAll("button")[2].textContent?.trim(),
      document.querySelector("input[aria-label='Search the help']") !== null,
      document.querySelector("input[aria-label='Filter counts to try']") !== null,
    ]).toEqual(["BUTTON", true, "Save filters", true, true]);
  },
);

test("search box: its ✕ empties the box and leaves the keys in it; the box's input event finds it empty, so a search that follows the box (bind:value, oninput) is cleared too", async () => {
  const heard: string[] = [];
  const { container } = render(Field, {
    search: true,
    value: "rig",
    placeholder: "Search Help…",
    oninput: (e: Event) => heard.push((e.target as HTMLInputElement).value),
  });
  const box = container.querySelector("input") as HTMLInputElement;
  await fireEvent.click(container.querySelector("button.clear") as HTMLElement);
  expect({ box: box.value, heard, keys: document.activeElement === box, clear: container.querySelector("button.clear") }).toEqual({
    box: "",
    heard: [""],
    keys: true,
    clear: null,
  });
});

test(
  "tooltips: a control's tooltip shows once the pointer rests on it and goes when the pointer leaves or presses; " +
    "a screen reader has its words as the control's description, unless they are its name already",
  async () => {
    vi.useFakeTimers();
    const { getByRole } = render(Button, { children: words("Save filters"), tooltip: "Will save: 2 files" });
    render(Button, { icon: "history", tooltip: "History" });
    const save = getByRole("button", { name: "Save filters" });
    await fireEvent.pointerEnter(save, { clientX: 20, clientY: 20 });
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS - 1);
    const early = shownTip();
    await vi.advanceTimersByTimeAsync(1);
    const shown = shownTip();
    const box = document.querySelector<HTMLElement>("[data-tooltip]")!;
    await fireEvent.pointerLeave(save);
    const left = shownTip();
    await fireEvent.pointerEnter(save, { clientX: 20, clientY: 20 });
    await vi.advanceTimersByTimeAsync(TIP_DELAY_MS);
    await fireEvent.pointerDown(save);
    expect({
      early,
      shown,
      look: [box.className, box.getAttribute("aria-hidden")],
      left,
      pressed: shownTip(),
      description: save.getAttribute("aria-description"),
      symbol: getByRole("button", { name: "History" }).getAttribute("aria-description"),
    }).toEqual({
      early: null,
      shown: "Will save: 2 files",
      look: ["tip", "true"],
      left: null,
      pressed: null,
      description: "Will save: 2 files",
      symbol: null,
    });
  },
);

test("tabs: ← → (and Home, End) move between the tabs and choose; only the chosen tab is in the Tab order; segments the same", async () => {
  const chosen: string[] = [];
  const items = [
    { value: "eq", text: "Make an EQ" },
    { value: "devices", text: "Devices" },
    { value: "profiles", text: "Profiles" },
  ];
  const tabs = render(Tabs<string>, { items, value: "eq", name: "Screens", onchoose: (v: string) => chosen.push(v) });
  const list = within(tabs.container).getAllByRole("tab");
  const order = list.map((t) => t.tabIndex);
  await fireEvent.keyDown(list[0], { key: "ArrowRight" });
  await fireEvent.keyDown(document.activeElement!, { key: "End" });
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowRight" });
  await fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft" });
  const seg = render(Segmented<string>, {
    items: [
      { value: "auto", text: "Automatic" },
      { value: "manual", text: "Manual" },
    ],
    value: "auto",
    onchoose: (v: string) => chosen.push(v),
  });
  const segs = within(seg.container).getAllByRole("tab");
  await fireEvent.keyDown(segs[0], { key: "ArrowRight" });
  expect({ order, chosen, selected: segs.map((s) => s.getAttribute("aria-selected")) }).toEqual({
    order: [0, -1, -1],
    chosen: ["devices", "profiles", "eq", "profiles", "manual"],
    selected: ["false", "true"],
  });
});

test(
  "menus: ↑ ↓ move over the rows that can be chosen (not a note, a separator or a row that is off), Enter " +
    "chooses and closes, → opens a submenu and ← closes it; the default item is semibold, what is on has a tick " +
    "at its right, a state or a hotkey its words there",
  async () => {
    const done: string[] = [];
    let open = true;
    const anchor = document.createElement("button");
    document.body.append(anchor);
    // ("anchor" is also one of Svelte's own options: the props go by name)
    render(Menu, {
      props: {
        anchor,
        onclose: () => (open = false),
        items: [
        { text: "Open AutoEQ Studio", strong: true, onclick: () => done.push("open") },
        { kind: "separator" },
        { kind: "note", text: "Headphones (FiiO KA17)" },
        { text: "Off", disabled: true },
        { text: "Truthear GATe (Diffuse field)", checked: true, onclick: () => done.push("gate") },
        { text: "Other devices", items: [{ text: "Speakers", onclick: () => done.push("speakers") }] },
        { text: "EQ off, to compare", end: "Ctrl+Alt+Space", onclick: () => done.push("off") },
        ],
      },
    });
    const menu = document.activeElement!;
    const active = () => document.querySelector(".menu .mi.active .grow")?.textContent;
    const steps: (string | null | undefined)[] = [];
    for (const key of ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]) {
      await fireEvent.keyDown(menu, { key });
      steps.push(active());
    }
    await fireEvent.keyDown(menu, { key: "ArrowRight" });
    const sub = document.querySelectorAll(".menu").length;
    await fireEvent.keyDown(document.activeElement!, { key: "ArrowLeft" });
    const back = [document.querySelectorAll(".menu").length, document.activeElement === menu];
    const rows = [...document.querySelectorAll(".menu .mi")];
    const look = {
      strong: rows[0].classList.contains("strong"),
      note: [rows[1].getAttribute("aria-disabled"), rows[1].classList.contains("head")],
      tick: [rows[3].getAttribute("aria-checked"), rows[3].querySelector("[data-icon='check']") !== null],
      end: rows[5].querySelector(".end")?.textContent?.trim(),
    };
    await fireEvent.keyDown(menu, { key: "ArrowDown" });
    await fireEvent.keyDown(menu, { key: "Enter" });
    expect({ steps, sub, back, look, done, open }).toEqual({
      steps: ["Open AutoEQ Studio", "Truthear GATe (Diffuse field)", "Other devices", "EQ off, to compare", "Other devices"],
      sub: 2,
      back: [1, true],
      look: { strong: true, note: ["true", true], tick: ["true", true], end: "Ctrl+Alt+Space" },
      done: ["off"],
      open: false,
    });
  },
);

test("buttons: a button with a menu shows a chevron at its right and opens its menu; a click elsewhere closes it", async () => {
  const chosen: string[] = [];
  const { getByRole } = render(Button, {
    children: words("Add a profile"),
    icon: "add",
    menu: [
      { text: "Import EQ files", onclick: () => chosen.push("import") },
      { text: "Make an EQ", onclick: () => chosen.push("make") },
    ],
  });
  const b = getByRole("button", { name: "Add a profile" });
  const parts = [...b.children].map((el) => el.getAttribute("data-icon") ?? el.textContent);
  await fireEvent.click(b);
  const opened = [b.getAttribute("aria-expanded"), document.querySelectorAll("[role='menu']").length];
  await fireEvent.pointerDown(document.body);
  const closed = document.querySelectorAll("[role='menu']").length;
  await fireEvent.click(b);
  await fireEvent.click(document.querySelectorAll("[role='menuitem']")[1]);
  expect({ parts, opened, closed, chosen, after: b.getAttribute("aria-expanded") }).toEqual({
    parts: ["add", "Add a profile", "chevron_down"],
    opened: ["true", 1],
    closed: 0,
    chosen: ["make"],
    after: "false",
  });
});

test("menu: a ticked row closes it as any other, unless the row stays: then the next one can be chosen in the same menu", async () => {
  const seen = [];
  for (const stays of [undefined, true]) {
    const chosen: string[] = [];
    const menu = ["L", "R"].map((text) => ({ text, stays, checked: true, onclick: () => chosen.push(text) }));
    const { getByRole, unmount } = render(Button, { children: words("Files"), menu });
    await fireEvent.click(getByRole("button", { name: "Files" }));
    for (const i of [0, 1]) {
      const row = document.querySelectorAll("[role='menuitemcheckbox']")[i];
      if (row) await fireEvent.click(row);
    }
    seen.push(chosen);
    unmount();
  }
  expect(seen).toEqual([["L"], ["L", "R"]]);
});

test(
  "number box: its two small arrows (named \"<label> higher\" and \"lower\", tooltips \"Increase (or press ↑)\" " +
    "and \"Decrease (or press ↓)\", not in the Tab order) step it once, then again and again while held",
  async () => {
    vi.useFakeTimers();
    const steps: number[] = [];
    const { getByRole } = render(NumberBox, { name: "Bass", value: "3.0", arrows: true, onstep: (d: 1 | -1) => steps.push(d) });
    const up = getByRole("button", { name: "Bass higher" });
    const down = getByRole("button", { name: "Bass lower" });
    await fireEvent.pointerDown(up);
    await vi.advanceTimersByTimeAsync(REPEAT_DELAY_MS + 2 * REPEAT_MS);
    await fireEvent.pointerUp(up);
    await vi.advanceTimersByTimeAsync(1000);
    const held = steps.length;
    await fireEvent.pointerDown(down);
    await fireEvent.pointerUp(down);
    expect({
      held,
      steps: steps.slice(held),
      tabs: [up.tabIndex, down.tabIndex],
      tips: [up.getAttribute("aria-description"), down.getAttribute("aria-description")],
      box: getByRole("textbox", { name: "Bass" }).getAttribute("inputmode"),
    }).toEqual({ held: 4, steps: [-1], tabs: [-1, -1], tips: ["Increase (or press ↑)", "Decrease (or press ↓)"], box: "decimal" });
  },
);

test(
  "number box: a held arrow stops stepping when its box goes, when its arrows are taken away and when the box is " +
    "turned off (Qt's repeating arrow goes with its box, and one turned off is let go)",
  async () => {
    vi.useFakeTimers();
    const seen: Record<string, { held: number; after: number }> = {};
    for (const how of ["box gone", "arrows taken away", "box off"] as const) {
      const steps: number[] = [];
      const r = render(NumberBox, { name: "Bass", value: "3.0", arrows: true, onstep: (d: 1 | -1) => steps.push(d) });
      await fireEvent.pointerDown(r.getByRole("button", { name: "Bass higher" }));
      await vi.advanceTimersByTimeAsync(REPEAT_DELAY_MS + REPEAT_MS);
      const held = steps.length;
      if (how === "box gone") r.unmount();
      else await r.rerender(how === "box off" ? { disabled: true } : { arrows: false });
      await vi.advanceTimersByTimeAsync(2000);
      seen[how] = { held, after: steps.length - held };
      if (how !== "box gone") r.unmount();
    }
    const want = { held: 3, after: 0 };
    expect(seen).toEqual({ "box gone": want, "arrows taken away": want, "box off": want });
  },
);

test("number box: a box that is off has its arrows off too, and an arrow answers the left button only (as Qt's)", async () => {
  vi.useFakeTimers();
  const steps: string[] = [];
  const off = render(NumberBox, { name: "Bass", value: "3.0", arrows: true, disabled: true, onstep: () => steps.push("off") });
  const offArrows = ["Bass higher", "Bass lower"].map((name) => off.getByRole("button", { name }) as HTMLButtonElement);
  await fireEvent.pointerDown(offArrows[0]);
  const on = render(NumberBox, { name: "Treble", value: "0", arrows: true, onstep: (d: 1 | -1) => steps.push(String(d)) });
  const up = on.getByRole("button", { name: "Treble higher" });
  // (the right button, the middle one, then the left)
  for (const button of [2, 1, 0]) {
    await fireEvent.pointerDown(up, { button });
    await fireEvent.pointerUp(up, { button });
  }
  await vi.advanceTimersByTimeAsync(1000);
  expect({
    box: (off.getByRole("textbox", { name: "Bass" }) as HTMLInputElement).disabled,
    arrows: offArrows.map((b) => b.disabled),
    steps,
  }).toEqual({ box: true, arrows: [true, true], steps: ["1"] });
});

test("table: a click or ↑ ↓ Home End choose a row, a double-click or Enter opens it; with no rows, its gray line", async () => {
  const opened: number[] = [];
  const rows = [{ name: "Galaxy Buds2 Pro (Harman)" }, { name: "Truthear GATe (Diffuse field)" }, { name: "KZ ZS10 Pro" }];
  const { getByRole, component } = render(Table<{ name: string }>, {
    columns: [{ key: "name", title: "Name" }],
    rows,
    name: "Profiles",
    onopen: (i: number) => opened.push(i),
  });
  const grid = getByRole("grid", { name: "Profiles" });
  const chosen = () => grid.querySelector("tr.selected td")?.textContent?.trim();
  await fireEvent.click(grid.querySelectorAll("tbody tr")[1]);
  const clicked = chosen();
  await fireEvent.keyDown(grid, { key: "ArrowDown" });
  const down = chosen();
  await fireEvent.keyDown(grid, { key: "Home" });
  await fireEvent.keyDown(grid, { key: "Enter" });
  await fireEvent.dblClick(grid.querySelectorAll("tbody tr")[2]);
  const empty = render(Table<{ name: string }>, { columns: [{ key: "name", title: "Name" }], rows: [], empty: "No EQs yet. Saved or copied EQs appear here." });
  expect({
    clicked,
    down,
    opened,
    selected: grid.querySelector("tr.selected")?.getAttribute("aria-selected"),
    line: empty.container.querySelector("[data-empty]")?.textContent,
    component: typeof component,
  }).toEqual({
    clicked: "Truthear GATe (Diffuse field)",
    down: "KZ ZS10 Pro",
    opened: [0, 2],
    selected: "true",
    line: "No EQs yet. Saved or copied EQs appear here.",
    component: "object",
  });
});

test("tick boxes and round buttons: a click on their words ticks them; one round button of a group is on", async () => {
  const check = render(Check, { text: "Low shelf", sub: "default" });
  const box = check.getByRole("checkbox", { name: /Low shelf/ }) as HTMLInputElement;
  await fireEvent.click(check.getByText("Low shelf"));
  const ticked = box.checked;
  const picked: string[] = [];
  render(Radio<string>, { name: "eq", value: "off", group: "gate", text: "Off", onchange: (v: string) => picked.push(v) });
  render(Radio<string>, { name: "eq", value: "gate", group: "gate", text: "Truthear GATe (Diffuse field)" });
  const radios = document.querySelectorAll<HTMLInputElement>("input[type='radio']");
  const before = [...radios].map((r) => r.checked);
  await fireEvent.click(radios[0]);
  expect({ ticked, before, picked }).toEqual({ ticked: true, before: [false, true], picked: ["off"] });
});

test("fold: its title opens and closes it, a chevron at its left; its gray summary shows while closed", async () => {
  const toggles: boolean[] = [];
  const { container } = render(Fold, { title: "Settings", summary: "Fit range 20 Hz–10 kHz", ontoggle: (o: boolean) => toggles.push(o) });
  const details = container.querySelector("details")!;
  const summary = details.querySelector("summary")!;
  const parts = [...summary.children].map((el) => el.getAttribute("data-icon") ?? el.textContent);
  details.open = true;
  details.dispatchEvent(new Event("toggle"));
  expect({ parts, open: details.open, toggles }).toEqual({
    parts: ["chevron_right", "Settings", "Fit range 20 Hz–10 kHz"],
    open: true,
    toggles: [true],
  });
});

test("icons: every symbol the app names is drawn in the colour of its words, one per button; a screen reader skips it unless it says something (\"Warning\")", () => {
  const empty: string[] = [];
  for (const name of ICON_NAMES) {
    const { container, unmount } = render(Icon, { name });
    const svg = container.querySelector("svg")!;
    if (!svg.classList.contains("i") || svg.children.length === 0 || svg.getAttribute("aria-hidden") !== "true") empty.push(name);
    unmount();
  }
  const said = render(Icon, { name: "warning", said: "Warning" }).container.querySelector("svg")!;
  const b = render(Button, { icon: "add", children: words("Add filter") }).getByRole("button", { name: "Add filter" });
  expect({
    empty,
    count: ICON_NAMES.length,
    said: [said.getAttribute("role"), said.getAttribute("aria-label")],
    perButton: b.querySelectorAll("svg").length,
  }).toEqual({ empty: [], count: ICON_NAMES.length, said: ["img", "Warning"], perButton: 1 });
});

/** Every name of icons.py's GLYPHS that 1.7.17 shows: on its buttons (icons.put: Settings' Set up, Change folder,
 * Save a backup and Load a backup, the tracer's Open and Fit, Listen's file, Find's Trace, the graph's Clear), in a
 * label (glyph_label), the tracer's tools (TOOL_SYMBOLS), the graph's eyes, the Guide's card and its ✕ (tour.py); and
 * the title bar's own (titlebar.py: minimize, maximize, restore down). */
const SHOWN_IN_1_7_17 = [
  "add", "backup", "cancel", "change_folder", "chrome_close", "close", "copy", "delete", "devices", "download", "edit",
  "eq", "erase", "find", "fit", "folder", "guide", "help", "hide", "history", "import", "info", "list", "more", "move",
  "open", "open_new", "pause", "pen", "pin", "play", "power", "profiles", "refresh", "remove", "rename", "restore", "run",
  "save", "settings", "sort", "stop", "tools", "trace", "undo", "view", "warning", "zoom_in", "zoom_out",
  "minimize", "maximize", "restore_down",
];

test(
  "icons: every symbol 1.7.17 shows has its name here (SH-IC-02's change_folder, backup, restore and tools; the " +
    "tracer's Open, Fit and tools; Listen's file; Find's Trace; the graph's eyes; the Guide's ✕; the title bar's)",
  () => {
    expect(SHOWN_IN_1_7_17.filter((name) => !(ICON_NAMES as string[]).includes(name))).toEqual([]);
  },
);

test("components: each passes its data-guide and data-help to its main control (the Guide and Help find a control by them)", async () => {
  const { default: Card } = await import("../../src/lib/ui/Card.svelte");
  const { default: Dialog } = await import("../../src/lib/ui/Dialog.svelte");
  const { default: Footer } = await import("../../src/lib/ui/Footer.svelte");
  const { default: InfoMark } = await import("../../src/lib/ui/InfoMark.svelte");
  const { default: MessageLine } = await import("../../src/lib/ui/MessageLine.svelte");
  const { default: ScrollArea } = await import("../../src/lib/ui/ScrollArea.svelte");
  const { default: Select } = await import("../../src/lib/ui/Select.svelte");
  const { default: WarningBar } = await import("../../src/lib/ui/WarningBar.svelte");
  const tag = { "data-guide": "the-guide", "data-help": "the-help" };
  const cases: [string, () => Element | null][] = [];
  const add = (name: string, component: unknown, props: Record<string, unknown>, find: (c: HTMLElement) => Element | null) => {
    const { container } = render(component as typeof Button, { props: { ...props, ...tag } as never });
    cases.push([name, () => find(container)]);
  };
  add("Button", Button, { children: words("Save filters") }, (c) => c.querySelector("button"));
  add("Field", Field, { name: "File name" }, (c) => c.querySelector("input"));
  add("NumberBox", NumberBox, { name: "Gain" }, (c) => c.querySelector("input"));
  add("Select", Select, { items: [{ value: "a", text: "A" }], name: "List" }, (c) => c.querySelector("[role='combobox']"));
  add("Check", Check, { text: "Low shelf" }, (c) => c.querySelector("input"));
  add("Radio", Radio, { name: "r", value: "a", text: "A" }, (c) => c.querySelector("input"));
  add("Segmented", Segmented, { items: [{ value: "a", text: "A" }] }, (c) => c.querySelector("[role='tablist']"));
  add("Tabs", Tabs, { items: [{ value: "a", text: "A" }] }, (c) => c.querySelector("[role='tablist']"));
  add("Fold", Fold, { title: "Settings" }, (c) => c.querySelector("details"));
  add("Card", Card, { title: "Filters" }, (c) => c.querySelector("section"));
  add("InfoMark", InfoMark, { words: "A note." }, (c) => c.querySelector("button"));
  add("Table", Table, { columns: [{ key: "name", title: "Name" }], rows: [] }, (c) => c.querySelector("table"));
  add("WarningBar", WarningBar, { text: "A warning." }, (c) => c.querySelector(".infobar"));
  add("Dialog", Dialog, { open: true, inline: true, title: "Rename", verb: "Rename", onverb: () => {} }, (c) => c.querySelector("dialog"));
  add("Footer", Footer, {}, (c) => c.querySelector(".win-foot"));
  add("MessageLine", MessageLine, {}, (c) => c.querySelector(".message-line"));
  add("ScrollArea", ScrollArea, {}, (c) => c.querySelector(".scroll-area"));
  const missing = cases.filter(([, find]) => {
    const el = find();
    return el?.getAttribute("data-guide") !== "the-guide" || el?.getAttribute("data-help") !== "the-help";
  });
  expect({ missing: missing.map(([name]) => name), count: cases.length }).toEqual({ missing: [], count: 17 });
});
