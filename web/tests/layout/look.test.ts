// The controls' look in Edge (theme\controls.css, base.css, focus.css): shapes and the kinds of button, the symbols'
// colours, tick boxes and round buttons, the text roles, boxes, links, chosen text and tooltips, table headings, rows
// chosen and pointed at, the top bar's tabs, the progress line and sliders, pop-ups' corners, the empty list's line.
// The demos decide each value (demo G's controls, demo J's pop-ups: T11); inventory 3's theme lines say what each part
// must do (SH-TH-06 to 13, SH-IC-02, SH-WP-07). Ported from tests\ui\test_theme.py. The focus ring is tested in
// tests\layout\kit\focus-ring.test.ts (G4b's rules took the place of the first ring checked here).
// Renamed because the demos' look changed what it checks (a checked button in the accent's tint and words, not
// filled with the accent; now "theme: the kinds of button…", dark, then light again):
//   "review: checked buttons are drawn as checked (the tracer's tools, Listen's versions)"

import { afterEach, expect, test, vi } from "vitest";
import { createRawSnippet, flushSync } from "svelte";
import { render } from "@testing-library/svelte";
import { commands, userEvent } from "vitest/browser";
import Button from "../../src/lib/ui/Button.svelte";
import Check from "../../src/lib/ui/Check.svelte";
import Field from "../../src/lib/ui/Field.svelte";
import Radio from "../../src/lib/ui/Radio.svelte";
import Select from "../../src/lib/ui/Select.svelte";
import Table from "../../src/lib/ui/Table.svelte";
import { TIP_DELAY_MS } from "../../src/lib/ui/tooltip";
import { contrast } from "../theme/colour";
import { apart, computed, drawn, hexOf, nextFrame, pixelsOf, windowColour } from "./drawn";
import { timeLimit } from "../kit/time";

const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

afterEach(async () => {
  vi.useRealTimers();
  await commands.pointerAway();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
});

function host() {
  const d = document.createElement("div");
  d.style.cssText = "display: flex; flex-wrap: wrap; gap: 8px; align-items: flex-start; padding: 8px";
  document.body.append(d);
  return d;
}

/** A colour of `el` drawn over the window, as "#rrggbb". */
const shown = (css: string) => hexOf(drawn(css, hexOf(drawn(windowColour()))));
const token = (name: string) => shown(computed(`var(${name})`));

/** Chosen text as Edge draws it: some words in `h` chosen (as a drag over them chooses them), then their picture's
 * commonest colour (the fill) and the next (the words). Is the fill the accent, and are the words on-accent? */
async function chosenText(h: HTMLElement): Promise<{ fill: boolean; words: boolean }> {
  const p = document.createElement("p");
  p.id = "chosen-text-under-test";
  p.style.cssText = "display: inline-block; font-size: 22px; line-height: 30px";
  p.textContent = "Lowest error";
  h.append(p);
  const range = document.createRange();
  range.selectNodeContents(p);
  getSelection()!.removeAllRanges();
  getSelection()!.addRange(range);
  await nextFrame();
  const at = await pixelsOf(await commands.picture("#chosen-text-under-test"));
  getSelection()!.removeAllRanges();
  const { width, height } = p.getBoundingClientRect();
  p.remove();
  const counts = new Map<string, number>();
  for (let y = 0; y < Math.floor(height); y++) {
    for (let x = 0; x < Math.floor(width); x++) {
      const c = hexOf(at(x, y));
      counts.set(c, (counts.get(c) ?? 0) + 1);
    }
  }
  const [fill, words] = [...counts].sort((a, b) => b[1] - a[1]).map(([c]) => drawn(c));
  return { fill: apart(fill, drawn(token("--accent"))) <= 2, words: apart(words, drawn(token("--on-accent"))) <= 2 };
}

test(
  "theme: controls 32 px tall with 8 px corners (the main action a pill), on a faint fill with no line round " +
    "them and a stronger fill under the pointer; pop-ups with 10 px corners",
  async () => {
    const h = host();
    const plain = render(Button, { target: h, props: { children: words("Sources") } }).getByRole("button");
    const accent = render(Button, { target: h, props: { kind: "accent", children: words("Calculate") } }).getByRole("button", { name: "Calculate" });
    const box = render(Field, { target: h, props: { name: "File name", value: "x" } }).getByRole("textbox");
    const drop = render(Select<string>, { target: h, props: { items: [{ value: "a", text: "Lowest error" }], value: "a", name: "Best result" } }).getByRole("combobox");
    const seen: Record<string, unknown> = {};
    for (const [name, el] of Object.entries({ plain, accent, box, drop })) {
      const s = getComputedStyle(el);
      seen[name] = [el.getBoundingClientRect().height, s.borderTopLeftRadius, s.borderTopWidth];
    }
    const rest = shown(getComputedStyle(plain).backgroundColor);
    await userEvent.hover(plain);
    const pointed = shown(getComputedStyle(plain).backgroundColor);
    await userEvent.click(drop);
    flushSync();
    const pop = getComputedStyle(document.querySelector(".select-list")!).borderTopLeftRadius;
    expect({ seen, faint: rest === token("--field"), stronger: pointed === token("--field-hover") && pointed !== rest, pop }).toEqual({
      seen: { plain: [32, "8px", "0px"], accent: [32, "16px", "0px"], box: [32, "8px", "0px"], drop: [32, "8px", "0px"] },
      faint: true,
      stronger: true,
      pop: "10px",
    });
  },
);

test(
  "theme: the kinds of button: plain, the main action in the accent (its words and symbol on-accent), quiet with " +
    "no fill, a pressed one in the accent's tint and words, Delete's words in red, gray when off; a button's " +
    "symbol in its words' colour; dark, then light again",
  async () => {
    const h = host();
    const make = (props: Record<string, unknown>, text: string) =>
      render(Button, { target: h, props: { icon: "add", children: words(text), ...props } }).getByRole("button", { name: text });
    const kinds = {
      plain: make({}, "Sources"),
      accent: make({ kind: "accent" }, "Calculate"),
      quiet: make({ kind: "quiet" }, "Revert to defaults"),
      pressed: make({ pressed: true }, "2 Selected EQ"),
      danger: make({ kind: "danger" }, "Delete"),
      off: make({ disabled: true }, "Save filters"),
    };
    const fill = (el: HTMLElement) => shown(getComputedStyle(el).backgroundColor);
    const ink = (el: HTMLElement) => shown(getComputedStyle(el).color);
    const symbol = (el: HTMLElement) => shown(getComputedStyle(el.querySelector("svg")!).stroke);
    const seen: Record<string, unknown> = {};
    // (dark, then light: light as it is after the page went dark and back, as test_theme.py's checked buttons were)
    for (const scheme of ["dark", "light"] as const) {
      await commands.colorScheme(scheme);
      await nextFrame();
      seen[scheme] = {
        plain: [fill(kinds.plain) === token("--field"), ink(kinds.plain) === token("--ink"), symbol(kinds.plain) === token("--ink")],
        accent: [fill(kinds.accent) === token("--accent"), ink(kinds.accent) === token("--on-accent"), symbol(kinds.accent) === token("--on-accent")],
        quiet: fill(kinds.quiet) === shown(windowColour()),
        pressed: [
          apart(drawn(fill(kinds.pressed)), drawn(token("--tint"))) <= 1,
          fill(kinds.pressed) !== fill(kinds.plain),
          ink(kinds.pressed) === token("--accent-text"),
          kinds.pressed.getAttribute("aria-pressed"),
        ],
        danger: ink(kinds.danger) === token("--danger"),
        off: [ink(kinds.off) === token("--disabled"), symbol(kinds.off) === token("--disabled")],
      };
    }
    const want = { plain: [true, true, true], accent: [true, true, true], quiet: true, pressed: [true, true, true, "true"], danger: true, off: [true, true] };
    expect(seen).toEqual({ dark: want, light: want });
  },
);

test("theme: tick boxes and round buttons in the accent when on, a gray line when off; thin scroll bars", async () => {
  const h = host();
  render(Check, { target: h, props: { checked: true, text: "Low shelf" } });
  render(Check, { target: h, props: { checked: false, text: "High shelf" } });
  render(Radio<string>, { target: h, props: { name: "r", value: "a", group: "a", text: "On" } });
  const [on, off] = [...h.querySelectorAll<HTMLInputElement>("input[type='checkbox']")];
  const radio = h.querySelector<HTMLInputElement>("input[type='radio']")!;
  const s = (el: Element) => getComputedStyle(el);
  expect({
    on: [shown(s(on).backgroundColor) === token("--accent"), s(on).backgroundImage.startsWith("url(")],
    off: [s(off).backgroundColor, shown(s(off).borderTopColor) === token("--strong")],
    radio: [shown(s(radio).borderTopColor) === token("--accent"), s(radio).borderTopWidth],
    bars: s(document.body).scrollbarWidth,
  }).toEqual({ on: [true, true], off: ["rgba(0, 0, 0, 0)", true], radio: [true, "5px"], bars: "thin" });
});

test(
  "theme: text roles (a section's heading 22 px, a card's 15 px, both semibold; small words 12 px; gray, " +
    "secondary, warning, good and error words in their colours); a box's accent line while typing and a red line " +
    "for a wrong value; links in the accent's words; chosen text on the accent",
  async () => {
    const h = host();
    h.innerHTML =
      '<h2 class="sect-title">EQ method</h2><h3 class="card-title">Filters</h3><p class="small">36 EQs</p>' +
      '<p class="muted">m</p><p class="ink2">i</p><p class="warn">w</p><p class="good">g</p><p class="err">e</p><a href="#x">Source</a>';
    const role = (sel: string) => {
      const s = getComputedStyle(h.querySelector(sel)!);
      return [s.fontSize, s.fontWeight];
    };
    const colour = (sel: string) => shown(getComputedStyle(h.querySelector(sel)!).color);
    const typing = render(Field, { target: h, props: { name: "File name" } }).getByRole("textbox");
    const wrong = render(Field, { target: h, props: { name: "Gain", bad: "Enter a number" } }).getByRole("textbox", { name: "Gain" });
    typing.focus();
    const ring = (el: HTMLElement) => getComputedStyle(el).boxShadow;
    expect({
      roles: [role(".sect-title"), role(".card-title"), role(".small")],
      colours: ["muted", "ink2", "warn", "good", "err"].map((c) => colour(`.${c}`) === token(`--${c}`)),
      link: colour("a") === token("--accent-text"),
      typing: ring(typing).includes("1.5px") && ring(typing).includes(hexToRgb(token("--accent"))),
      wrong: ring(wrong).includes(hexToRgb(token("--err"))),
      selection: await chosenText(h),
    }).toEqual({
      roles: [
        ["22px", "600"],
        ["15px", "600"],
        ["12px", "400"],
      ],
      colours: [true, true, true, true, true],
      link: true,
      typing: true,
      wrong: true,
      selection: { fill: true, words: true },
    });
  },
);

function hexToRgb(hex: string): string {
  const n = (i: number) => parseInt(hex.slice(i, i + 2), 16);
  return `rgb(${n(1)}, ${n(3)}, ${n(5)})`;
}

test("theme: a tooltip in the menus' colour with a thin line and 6 px corners, its words small", async () => {
  const h = host();
  const b = render(Button, { target: h, props: { icon: "history", tooltip: "History" } }).getByRole("button", { name: "History" });
  await userEvent.hover(b);
  await expect.poll(() => document.querySelector<HTMLElement>("[data-tooltip]:not([hidden])")?.textContent, { timeout: timeLimit(TIP_DELAY_MS + 1500) }).toBe("History");
  const tip = getComputedStyle(document.querySelector("[data-tooltip]")!);
  expect([shown(tip.backgroundColor) === token("--menu"), tip.borderTopWidth, tip.borderTopLeftRadius, tip.fontSize]).toEqual([true, "1px", "6px", "12px"]);
});

test(
  "theme: a table's headings in the gray words (11.5 px, medium), readable (4.5:1) and with a thin line under " +
    "them; a progress line 3 px high, in the accent on its track; light and dark",
  async () => {
    const h = host();
    const t = render(Table<{ name: string }>, { target: h, props: { columns: [{ key: "name", title: "Name" }], rows: [{ name: "KZ ZS10 Pro" }] } });
    h.insertAdjacentHTML("beforeend", '<span class="progress" style="width: 200px"><span style="width: 62%"></span></span>');
    const th = t.container.querySelector("th")!;
    const bar = h.querySelector<HTMLElement>(".progress")!;
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await commands.colorScheme(scheme);
      await nextFrame();
      const s = getComputedStyle(th);
      const words = drawn(s.color, shown(windowColour()));
      seen[scheme] = {
        heading: [shown(s.color) === token("--muted"), s.fontSize, s.fontWeight, contrast(words, drawn(windowColour())) >= 4.5],
        line: [s.borderBottomStyle, s.borderBottomWidth, shown(s.borderBottomColor) === token("--line")],
        progress: [
          bar.getBoundingClientRect().height,
          shown(getComputedStyle(bar).backgroundColor) === token("--track"),
          shown(getComputedStyle(bar.firstElementChild!).backgroundColor) === token("--accent"),
        ],
      };
    }
    const want = { heading: [true, "11.5px", "500", true], line: ["solid", "1px", true], progress: [3, true, true] };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "theme: a table's chosen row in the accent's soft tint; a list's row, a table's row and a drop-down list's row " +
    "filled when pointed at, and not at rest; chosen text on the accent with on-accent words; light and dark",
  async () => {
    const h = host();
    h.style.width = "520px";
    h.insertAdjacentHTML("beforeend", '<div class="list-row" style="width: 300px"><span></span><span class="name">KZ ZS10 Pro</span></div>');
    const listRow = h.querySelector<HTMLElement>(".list-row")!;
    const t = render(Table<{ name: string }>, {
      target: h,
      props: { columns: [{ key: "name", title: "Name" }], rows: [{ name: "KZ ZS10 Pro" }, { name: "Truthear GATe" }], chosen: 0 },
    });
    const [chosenRow, otherRow] = [...t.container.querySelectorAll<HTMLElement>("tbody tr")];
    const drop = render(Select<string>, {
      target: h,
      props: { items: [{ value: "a", text: "Lowest error" }, { value: "b", text: "Fewest filters" }], value: "a", name: "Best result" },
    }).getByRole("combobox");
    const cell = (row: HTMLElement) => getComputedStyle(row.querySelector("td")!).backgroundColor;
    /** Is `css` drawn as the token `name` is, both laid over `under` (the window unless given)? */
    const as = (css: string, name: string, under = hexOf(drawn(windowColour()))) =>
      apart(drawn(css, under), drawn(computed(`var(${name})`), under)) <= 1;
    const none = "rgba(0, 0, 0, 0)";
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await commands.colorScheme(scheme);
      await nextFrame();
      await commands.pointerAway();
      const rest = { chosen: as(cell(chosenRow), "--tint"), table: cell(otherRow) === none, list: getComputedStyle(listRow).backgroundColor === none };
      await userEvent.hover(otherRow);
      const table = as(cell(otherRow), "--subtle") && cell(otherRow) !== none;
      await userEvent.hover(listRow);
      const list = as(getComputedStyle(listRow).backgroundColor, "--subtle") && getComputedStyle(listRow).backgroundColor !== none;
      await userEvent.click(drop);
      flushSync();
      const pop = document.querySelector<HTMLElement>(".select-list")!;
      const row = [...pop.querySelectorAll<HTMLElement>(".mi")].find((r) => r.textContent?.includes("Fewest filters"))!;
      const before = getComputedStyle(row).backgroundColor === none;
      await userEvent.hover(row);
      const menu = hexOf(drawn(getComputedStyle(pop).backgroundColor, hexOf(drawn(windowColour()))));
      const dropRow = before && as(getComputedStyle(row).backgroundColor, "--subtle-hover", menu) && getComputedStyle(row).backgroundColor !== none;
      await userEvent.keyboard("{Escape}");
      seen[scheme] = { rest, pointed: { table, list, dropRow }, chosenText: await chosenText(h) };
    }
    const want = { rest: { chosen: true, table: true, list: true }, pointed: { table: true, list: true, dropRow: true }, chosenText: { fill: true, words: true } };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "theme: the top bar's tabs have no fill, the chosen one's words in the text colour with the accent's bar under " +
    "it, the others' words gray with no bar; light and dark",
  async () => {
    const h = host();
    h.insertAdjacentHTML(
      "beforeend",
      '<nav class="nav" id="nav-under-test" style="padding-bottom: 10px">' +
        '<button type="button" class="nav-item selected">Make an EQ</button><button type="button" class="nav-item">Devices</button></nav>',
    );
    const nav = h.querySelector<HTMLElement>("#nav-under-test")!;
    const [chosen, other] = [...nav.querySelectorAll<HTMLElement>(".nav-item")];
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await commands.colorScheme(scheme);
      await nextFrame();
      const at = await pixelsOf(await commands.picture("#nav-under-test"));
      const box = nav.getBoundingClientRect();
      // (where the bar is drawn: 4 to 6 px under the tab, from 16 px in at its sides; its middle)
      const under = (tab: HTMLElement) => {
        const r = tab.getBoundingClientRect();
        return at(Math.round((r.left + r.right) / 2 - box.left), Math.round(r.bottom - box.top + 5));
      };
      seen[scheme] = {
        fill: [getComputedStyle(chosen).backgroundColor, getComputedStyle(other).backgroundColor],
        words: [shown(getComputedStyle(chosen).color) === token("--ink"), shown(getComputedStyle(other).color) === token("--ink2")],
        bar: [apart(under(chosen), drawn(token("--accent"))) <= 2, apart(under(other), drawn(windowColour())) <= 2],
      };
    }
    const want = { fill: ["rgba(0, 0, 0, 0)", "rgba(0, 0, 0, 0)"], words: [true, true], bar: [true, true] };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test(
  "theme: a slider is neutral (demo G): its thumb a round dot in the words' colour, never the accent, the track " +
    "filled in the words' colour up to it and in the track's colour after it; light and dark",
  async () => {
    const h = host();
    h.insertAdjacentHTML("beforeend", '<input type="range" class="slider" id="slider-under-test" style="width: 144px">');
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await commands.colorScheme(scheme);
      await nextFrame();
      const at = await pixelsOf(await commands.picture("#slider-under-test"));
      const [cx, cy] = [72, 10];
      const is = (x: number, y: number, name: string) => apart(at(x, y), drawn(token(name))) <= 2;
      seen[scheme] = {
        thumb: is(cx, cy, "--thumb"),
        round: !is(cx + 6, cy - 6, "--thumb") && apart(at(cx + 6, cy - 6), drawn(windowColour())) <= 2,
        notAccent: !is(cx, cy, "--accent"),
        before: is(20, cy, "--ink"),
        after: is(124, cy, "--track"),
      };
    }
    const want = { thumb: true, round: true, notAccent: true, before: true, after: true };
    expect(seen).toEqual({ light: want, dark: want });
  },
);

test("theme: in a contrast theme a slider's track shows, up to its thumb and after it", async () => {
  const h = host();
  h.insertAdjacentHTML("beforeend", '<input type="range" class="slider" id="slider-under-test" style="width: 144px">');
  await commands.forcedColors(true);
  await nextFrame();
  const at = await pixelsOf(await commands.picture("#slider-under-test"));
  const seen = { before: hexOf(at(20, 10)), after: hexOf(at(124, 10)), window: hexOf(at(20, 2)) };
  const want = { before: token("--ink"), after: token("--track"), window: shown(windowColour()) };
  await commands.forcedColors(false);
  expect(seen).toEqual(want);
  expect(new Set([seen.before, seen.after, seen.window]).size).toBe(3);
});

test("theme: in a contrast theme gray words have the theme's text colour, as its gray means what is off; a placeholder and what is off keep that gray", async () => {
  const h = host();
  h.innerHTML =
    '<p>t</p><p class="muted">m</p><p class="ink2">i</p><button class="btn" disabled>o</button><input class="textbox" placeholder="p"><span class="combo placeholder">c</span>';
  await commands.forcedColors(true);
  await nextFrame();
  const colour = (sel: string, part?: string) => shown(getComputedStyle(h.querySelector(sel)!, part).color);
  const seen = {
    muted: colour(".muted") === colour("p"),
    second: colour(".ink2") === colour("p"),
    off: colour(".btn") === shown(computed("GrayText", "color")),
    placeholder: colour(".textbox", "::placeholder") === shown(computed("GrayText", "color")),
    list: colour(".combo") === shown(computed("GrayText", "color")),
    apart: colour("p") !== colour(".btn"),
  };
  await commands.forcedColors(false);
  expect(seen).toEqual({ muted: true, second: true, off: true, placeholder: true, list: true, apart: true });
});

test("theme: a button that is off is gray whatever its kind, also a symbol alone, and nothing changes under the pointer; light and dark", async () => {
  const h = host();
  const kinds = ["", "quiet", "danger", "icon-only"];
  h.innerHTML = kinds.map((k) => `<button class="btn ${k}" disabled><svg class="i" viewBox="0 0 16 16"></svg></button>`).join("");
  const look = (b: Element) => [getComputedStyle(b).color, getComputedStyle(b).backgroundColor].map(shown);
  const seen: Record<string, unknown> = {};
  for (const scheme of ["light", "dark"] as const) {
    await commands.colorScheme(scheme);
    for (const [i, b] of [...h.querySelectorAll("button")].entries()) {
      await commands.pointerAway();
      b.style.transition = "none";
      await nextFrame();
      const away = look(b);
      await userEvent.hover(b, { force: true });
      await nextFrame();
      seen[`${scheme} ${kinds[i] || "plain"}`] = [away[0] === token("--disabled"), b.matches(":hover"), look(b).join() === away.join()];
    }
  }
  expect(seen).toEqual(Object.fromEntries(Object.keys(seen).map((k) => [k, [true, true, true]])));
  expect(Object.keys(seen)).toHaveLength(8);
});

test("window parts: an empty table's gray line is in its middle", async () => {
  const h = host();
  h.style.width = "500px";
  const t = render(Table<{ name: string }>, {
    target: h,
    props: { columns: [{ key: "name", title: "Name" }], rows: [], empty: "No EQs yet. Saved or copied EQs appear here." },
  });
  const box = t.container.querySelector(".table-box")!.getBoundingClientRect();
  const line = t.container.querySelector("[data-empty]")!;
  const range = document.createRange();
  range.selectNodeContents(line);
  const text = range.getBoundingClientRect();
  const middle = (a: number, b: number) => (a + b) / 2;
  expect({
    across: Math.abs(middle(text.left, text.right) - middle(box.left, box.right)) <= 2,
    down: Math.abs(middle(text.top, text.bottom) - middle(box.top, box.bottom)) <= 2,
    gray: shown(getComputedStyle(line).color) === token("--muted"),
  }).toEqual({ across: true, down: true, gray: true });
});
