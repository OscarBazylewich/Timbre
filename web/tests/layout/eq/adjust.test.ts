// Adjust under the Target row, as Edge lays it out in the panel: what fits, its arrows, the real keys. Ported from
// tests\eq_screen\test_adjust.py (names kept).

import { cleanup } from "@testing-library/svelte";
import { afterEach, expect, test, vi } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standInOff } from "../../../src/lib/api/mock";
import { settled } from "../../../src/lib/forms";
import { bubbles, closeBubble } from "../../../src/lib/ui/bubbles.svelte";
import { openMethod } from "../../eq-method/fixture";
import { settle } from "../../eq-method/settle";
import { also } from "../../kit";
import { MethodStudio } from "../../eq-method/studio";
import { nextFrame } from "../drawn";

afterEach(async () => {
  closeBubble("say");
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
});

/** The window's inner sizes: its smallest, a 1920 x 1200 laptop at 175 % and at 150 %, and how it opens. */
const SIZES = [
  [680, 420],
  [1077, 529],
  [1200, 632],
  [1200, 760],
] as const;
/** Each value as long as it gets. */
const LONG = {
  "target_adjust.tilt": -3.65,
  "target_adjust.bass_gain": -19.5,
  "target_adjust.bass_q": 0.707,
  "target_adjust.ear_gain": -19.5,
  "target_adjust.ear_freq": 20000,
  "target_adjust.ear_q": 1.414,
  "target_adjust.air_gain": -19.5,
  "target_adjust.air_freq": 20000,
};
const rect = (el: Element) => el.getBoundingClientRect();

async function open(settings: Record<string, unknown> = {}, [width, height]: readonly [number, number] = [1200, 760]) {
  await page.viewport(width, height);
  const studio = new MethodStudio().with(settings);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openMethod({ studio, target: host });
  await userEvent.click(w.guide("target-adjust")!);
  await settle();
  await nextFrame();
  await nextFrame();
  const rows = w.guide("target-adjustments")!;
  return { ...w, studio, rows, panel: rows.closest<HTMLElement>(".panel")!, box: (key: string) => w.guide<HTMLInputElement>(`box:target_adjust.${key}`)! };
}

test("target: a value's two small arrows are at its box's right, up over down, together as high as the box", async () => {
  const w = await open();
  for (const key of ["tilt", "bass_gain", "air_gain"]) {
    const box = w.box(key).closest(".numberbox")!;
    const [up, down] = [...box.querySelectorAll("button")].map(rect);
    const b = rect(box);
    expect([up.left === down.left, Math.abs(up.bottom - down.top) < 0.6, up.width <= 20]).toEqual([true, true, true]);
    expect([b.right - up.right <= 4, b.right >= up.right, up.top - b.top <= 4, b.bottom - down.bottom <= 4]).toEqual(Array(4).fill(true));
  }
});

test("at each size of the window, the rows are as wide as the Target row, each longest value and name shows whole (a Q of 0.707 was cut to “0.7…”); the two buttons are side by side, and one under the other in the narrower panel of a small window", async () => {
  const faults: string[] = [];
  for (const size of SIZES) {
    const w = await open(LONG, size);
    const row = rect(w.guide("target-list")!.closest(".row")!);
    const at = size.join(" x ");
    for (const el of w.rows.querySelectorAll<HTMLElement>("input, .shown, .name, .unit, .head, button")) {
      const [r, name] = [rect(el), el.dataset.guide ?? (el.ariaLabel || el.textContent)];
      if (r.left < row.left - 0.5 || r.right > row.right + 0.5) faults.push(`${at}, ${name}: beside the row`);
      if (el.scrollWidth > el.clientWidth + 1) faults.push(`${at}, ${name}: ${el.scrollWidth} px in ${el.clientWidth}`);
    }
    for (const name of w.rows.querySelectorAll<HTMLElement>(".name")) {
      if (rect(name).height > 1.9 * parseFloat(getComputedStyle(name).fontSize)) faults.push(`${at}, ${name.textContent}: in two lines`);
    }
    const [clear, save] = ["adjust-clear", "adjust-save"].map((g) => rect(w.guide(g)!));
    if ((clear.top === save.top) !== size[0] >= 1100) faults.push(`${at}: the buttons`);
    if (w.panel.scrollWidth > w.panel.clientWidth) faults.push(`${at}: the panel scrolls sideways`);
    cleanup();
    document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  }
  expect(faults).toEqual([]);
});

test("a message, with Undo too, moves nothing in the panel, and a value of 0 grays its Hz and Q in their place", async () => {
  const w = await open(LONG);
  const places = () => [...w.panel.querySelectorAll("input, [role='combobox'], .btn")].map((e) => JSON.stringify(rect(e)));
  const before = places();
  await userEvent.click(w.guide("adjust-clear")!);
  await settle();
  expect([bubbles.say.words, bubbles.say.undo !== null, w.box("bass_freq").disabled]).toEqual(["Target adjustments reset to 0.", true, true]);
  expect(places()).toEqual(before);
});

test("Tab goes from Adjust along each row to the two buttons, then on to Measurement, each in sight above Calculate in the smallest window; ↑ in a value steps it", async () => {
  const w = await open({ "target_adjust.bass_gain": 3 }, SIZES[0]);
  w.guide("target-adjust")!.focus();
  const order: (string | undefined)[] = [];
  const hidden: (string | undefined)[] = [];
  for (let i = 0; i < 12; i++) {
    await userEvent.keyboard("{Tab}");
    const el = document.activeElement as HTMLElement;
    const name = el.dataset.guide?.replace("box:target_adjust.", "");
    order.push(name);
    const [r, foot] = [rect(el), rect(w.panel.querySelector(".foot")!)];
    if (r.top < rect(w.panel).top || r.bottom > foot.top) hidden.push(name);
  }
  expect(order).toEqual(["adjust-about", "tilt", "bass_gain", "bass_freq", "bass_q", "halftilt_gain", "ear_gain", "treble_gain", "air_gain", "adjust-clear", "adjust-save", "measurement-list"]);
  expect(hidden).toEqual([]);
  w.box("tilt").focus();
  await userEvent.keyboard("{ArrowUp}");
  await settled();
  await settle();
  expect([w.studio.setting("target_adjust.tilt"), w.studio.setting("target_adjust.bass_gain")]).toEqual([0.1, 3]);
});

test("Clear adjustments and Save as a target turn off as they are used: the focus goes on to Measurement, and the panel scrolls only as far as it needs to show it", async () => {
  for (const size of [SIZES[0], SIZES[3]]) {
    for (const name of ["adjust-clear", "adjust-save"]) {
      const w = await open({ "target_adjust.bass_gain": 3 }, size);
      also({
        target_save: (a) => {
          const settings = { ...a.settings!, target_adjust: w.studio.state().defaults.target_adjust };
          return { name: "Mine.csv", before: a.settings!, settings, inputs: w.studio.inputs() } as never;
        },
      });
      w.guide(name)!.focus();
      const before = w.panel.scrollTop;
      await userEvent.keyboard("{Enter}");
      if (name === "adjust-save") {
        await vi.waitFor(() => expect(document.activeElement?.matches("dialog input")).toBe(true));
        await userEvent.keyboard("Mine{Enter}");
      }
      await vi.waitFor(() => expect(w.guide<HTMLButtonElement>(name)!.disabled).toBe(true));
      await settle();
      const at = document.activeElement as HTMLElement;
      const foot = rect(w.panel.querySelector(".foot")!);
      expect(Math.abs(w.panel.scrollTop - before), "scrolled less than a row").toBeLessThan(38);
      expect([size, name, at.dataset.guide, rect(at).bottom <= foot.top]).toEqual([size, name, "measurement-list", true]);
      closeBubble("say");
      cleanup();
      document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
    }
  }
});

test("in a contrast theme the button of an open Adjust is drawn whole in the theme's highlight, its symbol too", async () => {
  await commands.forcedColors(true);
  try {
    const w = await open();
    const probe = document.createElement("div");
    probe.style.cssText = "forced-color-adjust: none; color: HighlightText; background: Highlight";
    w.panel.append(probe);
    const colours = (el: Element) => [getComputedStyle(el).color, getComputedStyle(el).backgroundColor];
    // (the pointer off the button)
    await userEvent.hover(w.guide("graph")!);
    await nextFrame();
    expect(colours(w.guide("target-adjust")!)).toEqual(colours(probe));
  } finally {
    await commands.forcedColors(false);
  }
});
