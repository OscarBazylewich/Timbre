// Bubbles as Edge lays them out (lib\ui\Bubble.svelte): a bubble whose control scrolls out of view, is hidden or is
// deleted; its shape and place; it follows its control; the ⓘ's size and keys. Ported from tests\ui\test_bubble.py
// (the scrolled-out-of-view check); the rest are the bubble lines of inventory 4 (GH-B10 to B13).

import { afterEach, expect, test, vi } from "vitest";
import { createRawSnippet, flushSync } from "svelte";
import { render } from "@testing-library/svelte";
import { userEvent } from "vitest/browser";
import Button from "../../src/lib/ui/Button.svelte";
import Dialog from "../../src/lib/ui/Dialog.svelte";
import InfoMark from "../../src/lib/ui/InfoMark.svelte";
import Select from "../../src/lib/ui/Select.svelte";
import { closeBubble, say, tell } from "../../src/lib/ui/bubbles.svelte";
import { ARROW } from "../../src/lib/ui/bubble-place";
import { apart, computed, drawn, hexOf, windowColour } from "./drawn";
import { timeLimit } from "../kit/time";

afterEach(() => {
  for (const kind of ["tell", "info", "say"] as const) closeBubble(kind);
  flushSync();
  document.body.querySelectorAll(":scope > .test-area").forEach((d) => d.remove());
});

const bubble = (kind: string) => document.querySelector<HTMLElement>(`[data-bubble="${kind}"]`);
const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

/** A part of the window that scrolls (as the Settings screen), with a row of controls at its top and room under
 * them, at `top` px from the window's top. */
function screen(top = 60) {
  const area = document.createElement("div");
  area.className = "test-area";
  area.style.cssText = `position: fixed; left: 20px; top: ${top}px; width: 600px; height: 320px; overflow: auto`;
  const row = document.createElement("div");
  row.style.cssText = "display: flex; gap: 12px; align-items: center; padding: 12px";
  const box = document.createElement("button");
  box.className = "btn";
  box.textContent = "Ctrl+Alt+E";
  row.append(box);
  area.append(row);
  const filler = document.createElement("div");
  filler.style.height = "1200px";
  area.append(filler);
  document.body.append(area);
  return { area, row, box };
}

async function settle() {
  flushSync();
  await new Promise((r) => requestAnimationFrame(() => r(null)));
}

test(
  "bubble: an ⓘ bubble closes when its control is scrolled out of view (it went over the top bar); a message " +
    "goes to the window's bottom",
  async () => {
    const { area, row, box } = screen();
    const { getByRole } = render(InfoMark, { target: row, props: { words: "A note for the test.", name: "Test" } });
    const mark = getByRole("button", { name: "About Test" });
    area.scrollTop = area.scrollHeight;
    await settle();
    mark.click();
    await settle();
    const outFirst = bubble("info") === null;
    area.scrollTop = 0;
    await settle();
    mark.click();
    await settle();
    const showing = bubble("info") !== null;
    area.scrollTop = area.scrollHeight;
    await expect.poll(() => bubble("info"), { timeout: timeLimit(2000) }).toBeNull();
    // a message near the control: to the window's bottom
    area.scrollTop = 0;
    await settle();
    say("Saved.", { anchor: box });
    await settle();
    const near = bubble("say")!.getBoundingClientRect().top < box.getBoundingClientRect().bottom + 40;
    area.scrollTop = area.scrollHeight;
    await expect.poll(() => bubble("say")!.getBoundingClientRect().bottom > innerHeight - 40, { timeout: timeLimit(2000) }).toBe(true);
    expect({ outFirst, showing, near, point: bubble("say")!.querySelector(".point") }).toEqual({
      outFirst: true,
      showing: true,
      near: true,
      point: null,
    });
  },
);

test("bubble: words with line breaks show a line for each, whole in the window (what pasted filters can be was one run-on paragraph)", async () => {
  const { box } = screen();
  const height = async (said: string) => {
    tell(box, said);
    await settle();
    const { top, bottom } = bubble("tell")!.getBoundingClientRect();
    expect([top >= 0, bottom <= innerHeight]).toEqual([true, true]);
    return bubble("tell")!.querySelector(".words")!.getBoundingClientRect().height;
  };
  const one = await height("Supported formats:");
  const line = parseFloat(getComputedStyle(bubble("tell")!.querySelector(".words")!).lineHeight);
  expect(await height("Supported formats:\n• Room EQ Wizard filters\n• Peace presets")).toBeCloseTo(one + 2 * line, 0);
});

test("bubble: its control hidden or deleted: a \"do this first\" bubble closes, a message goes to the window's bottom", async () => {
  const { row, box } = screen();
  const other = document.createElement("button");
  other.textContent = "Calculate";
  row.append(other);
  tell(other, "Select a target and a measurement first.");
  say("Saved.", { anchor: box });
  await settle();
  const both = [bubble("tell") !== null, bubble("say")!.querySelector(".point") !== null];
  other.remove();
  box.hidden = true;
  await expect.poll(() => bubble("tell"), { timeout: timeLimit(2000) }).toBeNull();
  await expect.poll(() => bubble("say")?.querySelector(".point") ?? null, { timeout: timeLimit(2000) }).toBeNull();
  expect({ both, bottom: bubble("say")!.getBoundingClientRect().bottom > innerHeight - 40 }).toEqual({ both: [true, true], bottom: true });
});

test(
  "bubble: a rounded card in the menus' colour with a thin line, its 8 px point at its control's middle, under " +
    "the control (over it with no room below), always inside the window; its words wrap at 380 px and it is as " +
    "wide as its words; Undo, then ✕ at its right",
  async () => {
    const top = screen(60);
    tell(top.box, "Do this first.");
    await settle();
    const t = bubble("tell")!;
    const card = t.getBoundingClientRect();
    const point = t.querySelector(".point")!.getBoundingClientRect();
    const anchor = top.box.getBoundingClientRect();
    const win = hexOf(drawn(windowColour()));
    const look = getComputedStyle(t);
    const shape = {
      menu: apart(drawn(look.backgroundColor, win), drawn(computed("var(--menu)"), win)) <= 1,
      line: look.borderTopWidth,
      corners: look.borderTopLeftRadius,
      under: card.top >= anchor.bottom && card.top - anchor.bottom <= ARROW + 4,
      pointAtMiddle: Math.abs(point.left + point.width / 2 - (anchor.left + anchor.width / 2)) <= 1.5,
      pointHeight: Math.round(card.top - point.top),
    };
    closeBubble("tell");
    // (no room under a control at the window's bottom: over it; at its right edge: still inside)
    const low = document.createElement("button");
    low.className = "btn test-area";
    low.textContent = "Save filters";
    low.style.cssText = "position: fixed; right: 0; bottom: 4px";
    document.body.append(low);
    say("Removed “KZ ZS10 Pro” from EQs to compare. " + "It stays in History. ".repeat(12), { anchor: low, undo: () => {} });
    await settle();
    const s = bubble("say")!;
    const sb = s.getBoundingClientRect();
    const words = s.querySelector<HTMLElement>(".words")!.getBoundingClientRect();
    const parts = [s.querySelector(".words")!, s.querySelector(".undo")!, s.querySelector("[aria-label='Close the message']")!].map(
      (el) => el.getBoundingClientRect().left,
    );
    const over = {
      above: sb.bottom <= low.getBoundingClientRect().top,
      inside: sb.left >= 8 && sb.right <= innerWidth - 8 && sb.top >= 4,
      wraps: words.width <= 381 && words.height > 30,
      order: parts[0] < parts[1] && parts[1] < parts[2],
    };
    say("Saved.", { anchor: low });
    await settle();
    const narrow = bubble("say")!.getBoundingClientRect().width < 200;
    expect({ shape, over, narrow }).toEqual({
      shape: { menu: true, line: "1px", corners: "10px", under: true, pointAtMiddle: true, pointHeight: ARROW },
      over: { above: true, inside: true, wraps: true, order: true },
      narrow: true,
    });
  },
);

test("bubble: it follows its control as the part it is in scrolls, while the control stays in view", async () => {
  const { area, box } = screen();
  area.scrollTop = 0;
  tell(box, "Do this first.");
  await settle();
  const before = bubble("tell")!.getBoundingClientRect().top;
  const row = box.getBoundingClientRect().top;
  area.scrollTop = 8;
  const moved = box.getBoundingClientRect().top - row;
  await expect.poll(() => Math.round(bubble("tell")!.getBoundingClientRect().top - before), { timeout: timeLimit(1000) }).toBe(Math.round(moved));
});

test("bubble: an ⓘ is at least 28 × 24 px with a pointing hand, and Enter or Space show its words in a bubble", async () => {
  const { row } = screen();
  const { getByRole } = render(InfoMark, { target: row, props: { words: "Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)", name: "Filters" } });
  const mark = getByRole("button", { name: "About Filters" });
  const r = mark.getBoundingClientRect();
  const seen: string[] = [];
  for (const key of ["{Enter}", " "]) {
    mark.focus();
    await userEvent.keyboard(key);
    await settle();
    seen.push(bubble("info")?.querySelector(".words")?.textContent?.trim() ?? "none");
    closeBubble("info");
    await settle();
  }
  expect({ size: r.width >= 28 && r.height >= 24, hand: getComputedStyle(mark).cursor, seen }).toEqual({
    size: true,
    hand: "pointer",
    seen: [
      "Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)",
      "Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)",
    ],
  });
  vi.useRealTimers();
});

test(
  "message: Ctrl+Z does nothing while a dialog, a menu or a drop-down's list is open over the window (in 1.7.17 " +
    "each is a window of its own, and the shortcut works only while the main window is the active one); it " +
    "undoes again once that closes",
  async () => {
    const { row } = screen();
    const ctrlZ = async () => {
      await userEvent.keyboard("{Control>}z{/Control}");
      await settle();
    };
    /** What Ctrl+Z undid while `open`'s pop-up was open (and where the focus was), and after it closed. */
    async function undoneWith(open: () => Promise<{ unmount: () => void }>) {
      const undone: string[] = [];
      say("Removed “KZ” from EQs to compare", { undo: () => undone.push("undo") });
      const popup = await open();
      await settle();
      const focus = document.activeElement?.getAttribute("role") ?? document.activeElement?.textContent?.trim();
      await ctrlZ();
      const whileOpen = [...undone];
      popup.unmount();
      await settle();
      await ctrlZ();
      return { focus, whileOpen, after: [...undone] };
    }
    const seen = {
      // (a Delete question: its safe default, Cancel, has the focus)
      dialog: await undoneWith(async () =>
        render(Dialog, { target: row, props: { open: true, danger: true, title: "Delete the profile", verb: "Delete", onverb: () => {} } }),
      ),
      menu: await undoneWith(async () => {
        const r = render(Button, { target: row, props: { children: words("Files"), menu: [{ text: "Copy filters", onclick: () => {} }] } });
        await userEvent.click(r.getByRole("button", { name: "Files" }));
        return r;
      }),
      list: await undoneWith(async () => {
        const r = render(Select<string>, { target: row, props: { items: [{ value: "a", text: "Lowest error" }], value: "a", name: "Best result" } });
        await userEvent.click(r.getByRole("combobox", { name: "Best result" }));
        return r;
      }),
    };
    expect(seen).toEqual({
      dialog: { focus: "Cancel", whileOpen: [], after: ["undo"] },
      menu: { focus: "menu", whileOpen: [], after: ["undo"] },
      list: { focus: "listbox", whileOpen: [], after: ["undo"] },
    });
  },
);
