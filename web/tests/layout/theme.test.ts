// The theme as Edge draws it: the token sheet's colours exactly as the page tests' maths reads them, light and dark
// following Windows' app mode live, a menu's note readable, a quiet button's fill seen on any row, a button's
// chevron, an open question's default kept through a change of look, Windows' contrast themes followed and left.
// Ported from tests\ui\test_theme.py. Renamed because a decision changed what they check (the demos' look, T11 and
// T12):
//   "contrast: with a Windows contrast theme on, the app takes its colours (window, text, highlight, the text on a
//    highlighted button), and goes back after; this PC's theme colours are read" (the engine reads them now);
//   "theme: a quiet button (a row's ✕) pointed at or pressed shows a fill of its own wherever it is: on a card, on a
//    row pointed at and on a chosen row (the text's colour at 6 %, 4 % pressed, laid over what's under it, as Windows
//    11's), light and dark; pointed at on a card it looks as before" (the demos' see-through fills now).

import { afterEach, expect, test } from "vitest";
import { createRawSnippet, flushSync } from "svelte";
import { render } from "@testing-library/svelte";
import { commands, userEvent } from "vitest/browser";
import tokensCss from "../../src/theme/tokens.css?raw";
import Button from "../../src/lib/ui/Button.svelte";
import Dialog from "../../src/lib/ui/Dialog.svelte";
import Menu from "../../src/lib/ui/Menu.svelte";
import Select from "../../src/lib/ui/Select.svelte";
import { contrast, looks, over, parse, type Rgba } from "../theme/colour";
import { apart, computed, drawn, hexOf, nextFrame, pixelsOf, windowColour } from "./drawn";

const sheet = looks(tokensCss);
const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

afterEach(async () => {
  await commands.releasePointer();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
});

async function look(scheme: "light" | "dark") {
  await commands.colorScheme(scheme);
  await nextFrame();
}

test("theme: Edge draws each colour of the token sheet as the page tests' maths reads it (mixes in OKLab, see-through fills laid over the window), light and dark", async () => {
  const off: string[] = [];
  let compared = 0;
  for (const scheme of ["light", "dark"] as const) {
    await look(scheme);
    const t = sheet[scheme];
    const bg = parse("var(--bg)", t);
    for (const [name, value] of Object.entries(t)) {
      if (!/^(#|rgb|color-mix|transparent|var\()/.test(value)) continue;
      let want: Rgba;
      try {
        want = over(parse(value, t), bg);
      } catch {
        continue; // (not a colour: a size, a shadow)
      }
      const got = drawn(computed(`var(${name})`), hexOf(bg));
      compared += 1;
      if (apart(got, want) > 1) off.push(`${scheme} ${name}: Edge ${hexOf(got)}, maths ${hexOf(want)}`);
    }
  }
  expect(off).toEqual([]);
  expect(compared).toBeGreaterThan(90);
});

test("theme: light and dark follow Windows' app mode live: the page's colours change as the mode changes, with nothing done by the page", async () => {
  const seen: string[] = [];
  for (const scheme of ["light", "dark", "light"] as const) {
    await look(scheme);
    seen.push(hexOf(drawn(windowColour())), hexOf(drawn(getComputedStyle(document.body).color)));
  }
  expect(seen).toEqual(["#fafafa", "#17171a", "#0a0a0b", "#ececef", "#fafafa", "#17171a"]);
});

test(
  "menus: a note in a menu (an item that can't be chosen: Use on device's “Run first”, the tray's device " +
    "playing) is readable, 4.5:1 on the menu, light and dark",
  async () => {
    const anchor = document.createElement("button");
    document.body.append(anchor);
    render(Menu, {
      props: {
        anchor,
        onclose: () => {},
        items: [
          { kind: "note", text: "Calculate first: there is no EQ to use on a device yet" },
          { text: "Copy filters", onclick: () => {} },
          { text: "Headphones (FiiO KA17)", end: "active", onclick: () => {} },
        ],
      },
    });
    const ratios: string[] = [];
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      const menu = document.querySelector(".menu")!;
      const under = drawn(getComputedStyle(menu).backgroundColor, hexOf(drawn(windowColour())));
      for (const sel of [".mi.head", ".mi .end"]) {
        const text = drawn(getComputedStyle(menu.querySelector(sel)!).color, hexOf(under));
        ratios.push(`${scheme} ${sel} ${contrast(text, under).toFixed(2)}`);
      }
    }
    expect(ratios.filter((r) => Number(r.split(" ").pop()) < 4.5)).toEqual([]);
    expect(ratios.length).toBe(4);
  },
);

test(
  "theme: a drop-down's gray placeholder (Select your EQ app) keeps 4.5:1 on its box, at rest and pointed at (the " +
    "box's fill is stronger then), light and dark",
  async () => {
    const r = render(Select<string>, {
      props: { items: [{ value: "apo", text: "Equalizer APO" }], value: null, placeholder: "Select your EQ app", name: "Your EQ app", width: 300 },
    });
    const box = r.getByRole("combobox", { name: "Your EQ app" });
    const words = box.querySelector(".t.shown")!;
    const ratios: Record<string, number> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      for (const state of ["at rest", "pointed at"] as const) {
        if (state === "pointed at") await userEvent.hover(box);
        else await commands.pointerAway();
        const under = drawn(getComputedStyle(box).backgroundColor, hexOf(drawn(windowColour())));
        const text = drawn(getComputedStyle(words).color, hexOf(under));
        ratios[`${scheme} ${state}`] = Math.round(contrast(text, under) * 100) / 100;
      }
    }
    expect({ words: words.textContent, low: Object.entries(ratios).filter(([, ratio]) => ratio < 4.5), count: Object.keys(ratios).length }).toEqual({
      words: "Select your EQ app",
      low: [],
      count: 4,
    });
  },
);

test(
  "theme: a quiet button (a row's ✕) pointed at or pressed shows a fill of its own wherever it is: on the " +
    "window, on a row pointed at and on a chosen row (a see-through fill laid over what is under it, as the demos' " +
    "quiet buttons), light and dark",
  async () => {
    const seen: Record<string, number> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      for (const row of ["--bg", "--subtle-hover", "--tint"]) {
        const host = document.createElement("div");
        host.style.cssText = `background: var(${row}); padding: 6px 12px; width: 160px`;
        document.body.append(host);
        const { getByRole, unmount } = render(Button, { target: host, props: { kind: "quiet", icon: "close", tooltip: "Remove from this device" } });
        const b = getByRole("button", { name: "Remove from this device" });
        b.id = "quiet-under-test";
        const under = drawn(getComputedStyle(host).backgroundColor, hexOf(drawn(windowColour())));
        await userEvent.hover(b);
        const pointed = drawn(getComputedStyle(b).backgroundColor, hexOf(under));
        await commands.holdPointer("#quiet-under-test");
        const pressed = drawn(getComputedStyle(b).backgroundColor, hexOf(under));
        await commands.releasePointer();
        seen[`${scheme} ${row} pointed at`] = apart(pointed, under);
        seen[`${scheme} ${row} pressed`] = apart(pressed, under);
        unmount();
        host.remove();
      }
    }
    const faint = Object.entries(seen).filter(([, d]) => d < 5);
    expect({ faint, count: Object.keys(seen).length }).toEqual({ faint: [], count: 12 });
  },
);

test(
  "menus: a button with a menu (Add a profile, Use on device, Files) shows Windows 11's chevron, clear of its " +
    "words and its edge, and a menu's submenu Windows 11's chevron pointing right; light and dark",
  async () => {
    const add = render(Button, { props: { icon: "add", children: words("Add a profile"), menu: [{ text: "Import EQ files", onclick: () => {} }] } });
    const files = render(Button, { props: { children: words("Files"), menu: [{ text: "Import an EQ file", onclick: () => {} }] } });
    const anchor = document.createElement("button");
    document.body.append(anchor);
    render(Menu, {
      props: { anchor, onclose: () => {}, items: [{ text: "Other devices", items: [{ text: "Headphones", onclick: () => {} }] }] },
    });
    const seen: Record<string, unknown> = {};
    for (const scheme of ["light", "dark"] as const) {
      await look(scheme);
      for (const [name, r] of [
        ["Add a profile", add],
        ["Files", files],
      ] as const) {
        const b = r.getByRole("button", { name });
        const span = b.querySelector("span")!.getBoundingClientRect();
        const chev = b.querySelector("svg.chev")!.getBoundingClientRect();
        const edge = b.getBoundingClientRect();
        seen[`${scheme} ${name}`] = { gap: chev.left - span.right >= 5, after: edge.right - chev.right >= 10, below: chev.width > 0 };
      }
      const row = document.querySelector(".menu .mi")!;
      const arrow = row.querySelector("svg[data-icon='chevron_right']")!;
      seen[`${scheme} submenu`] = row.getBoundingClientRect().right - arrow.getBoundingClientRect().right <= 16;
    }
    expect(seen).toEqual({
      "light Add a profile": { gap: true, after: true, below: true },
      "light Files": { gap: true, after: true, below: true },
      "light submenu": true,
      "dark Add a profile": { gap: true, after: true, below: true },
      "dark Files": { gap: true, after: true, below: true },
      "dark submenu": true,
    });
  },
);

test(
  "theme: a Yes/No question that is open keeps No as its default, with the focus, when the look changes (Yes " +
    "became the default, and Enter would have deleted)",
  async () => {
    const answers: string[] = [];
    const host = document.createElement("div");
    document.body.append(host);
    render(Dialog, {
      target: host,
      props: {
        open: true,
        title: "Delete",
        verb: "Yes",
        cancel: "No",
        danger: true,
        onverb: () => answers.push("Yes"),
        oncancel: () => answers.push("No"),
        children: words("Delete it?"),
      },
    });
    flushSync();
    const states: (string | undefined)[] = [document.activeElement?.textContent?.trim()];
    for (const scheme of ["dark", "light"] as const) {
      await look(scheme);
      states.push(document.activeElement?.textContent?.trim());
    }
    await userEvent.keyboard("{Enter}");
    expect({ states, answers }).toEqual({ states: ["No", "No", "No"], answers: ["No"] });
  },
);

// (a test for each theme: a picture for each button takes seconds while the other files' tests run beside it)
test.each(["light", "dark"] as const)("contrast: every kind of button shows a fill of its own while it is pointed at, its words still 4.5:1 on it, and one that is off shows none, in a %s contrast theme", async (scheme) => {
  const shown = [
    { kind: "plain" }, { kind: "accent" }, { kind: "quiet" }, { kind: "danger" }, { kind: "plain", pressed: true },
    { kind: "plain", icon: "close" }, { kind: "quiet", icon: "close" }, { kind: "plain", disabled: true },
  ] as const;
  const h = document.createElement("div");
  document.body.append(h);
  h.id = "buttons";
  h.style.cssText = "display: flex; gap: 8px";
  for (const props of shown) {
    render(Button, { target: h, props: { ...props, ...("icon" in props ? { tooltip: "Close" } : { children: words("Close") }) } });
  }
  const buttons = [...h.querySelectorAll<HTMLElement>(".btn")];
  for (const b of buttons) b.style.transition = "none";
  await commands.forcedColors(true);
  const bad: unknown[] = [];
  await commands.pointerAway();
  await look(scheme);
  // (in from the button's left edge, on its middle: no words there)
  const fills = async () => {
    const at = await pixelsOf(await commands.picture("#buttons"));
    const from = h.getBoundingClientRect();
    return buttons.map((b) => at(Math.round(b.getBoundingClientRect().left - from.left) + 6, Math.round(from.height / 2)));
  };
  const still = await fills();
  for (const [i, b] of buttons.entries()) {
    await userEvent.hover(b, { force: true });
    await nextFrame();
    const pointed = (await fills())[i];
    const ink = drawn(getComputedStyle(b).color);
    const off = b.matches(":disabled");
    if (apart(still[i], pointed) > 4 === off || (!off && contrast(ink, pointed) < 4.5)) {
      bad.push([shown[i], hexOf(still[i]), hexOf(pointed), hexOf(ink)]);
    }
  }
  await commands.colorScheme("light");
  await commands.forcedColors(false);
  await commands.pointerAway();
  expect(bad).toEqual([]);
});

test(
  "contrast: with a Windows contrast theme on, the page takes its colours (window, text, highlight, the text on a " +
    "highlighted button), and goes back after",
  async () => {
    const { getByRole } = render(Button, { props: { kind: "accent", children: words("Calculate") } });
    const b = getByRole("button", { name: "Calculate" });
    await commands.pointerAway();
    const read = () => [
      hexOf(drawn(windowColour())),
      hexOf(drawn(getComputedStyle(document.body).color)),
      hexOf(drawn(getComputedStyle(b).backgroundColor)),
      hexOf(drawn(getComputedStyle(b).color)),
    ];
    await commands.forcedColors(true);
    await nextFrame();
    const on = read();
    const windows = ["Canvas", "CanvasText", "Highlight", "HighlightText"].map((c) => hexOf(drawn(computed(c))));
    await commands.forcedColors(false);
    await nextFrame();
    expect({ on, back: read() }).toEqual({ on: windows, back: ["#fafafa", "#17171a", "#6d3fc4", "#ffffff"] });
  },
);
