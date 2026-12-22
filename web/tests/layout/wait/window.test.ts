// The wait window "Image from the website" as Edge lays it out at its 568 px: as high as its words need, no word cut,
// light and dark, the real Tab and Enter. Ported from tests\eq_screen\test_picture_wait.py. The window's own size and
// place on the screen are Rust's (rust\app\src\commands\wait.rs).

import { listen } from "@tauri-apps/api/event";
import { render } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { cdp, commands, page, userEvent } from "vitest/browser";
import type { WaitWindow } from "../../../src/lib/api/types/WaitWindow.gen";
import { called, cmdError, standIn, standInOff } from "../../../src/lib/api/mock";
import { shownTip } from "../../../src/lib/ui/tooltip";
import Window from "../../../src/screens/wait/Window.svelte";
import { LONG, NO_IMAGE, WORDS } from "../../wait/words";
import { nextFrame, pixelsOf } from "../drawn";

const WIDTH = 568;
const stops: (() => void)[] = [];

afterEach(async () => {
  stops.splice(0).forEach((stop) => stop());
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

/** The page as its window opens, then as high as it asks for (`most`: the room of the screen). */
async function open(words: WaitWindow, { note = false, most = 2000 } = {}) {
  standIn({
    win_args: words as never,
    win_close: null,
    wait_cancel: null,
    wait_paste: () => {
      throw cmdError("words", NO_IMAGE);
    },
  });
  await page.viewport(WIDTH, 360);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const asked: number[] = [];
  const stop = await listen<number>("wait-height", (e) => void asked.push(e.payload));
  stops.push(stop);
  render(Window, { target: host });
  const until = async (is: () => unknown) => {
    for (let i = 0; i < 100 && !is(); i++) await nextFrame();
    await nextFrame();
    await nextFrame();
  };
  await until(() => host.querySelector("h1") && asked.length);
  if (note) {
    const before = asked.length;
    await userEvent.click([...host.querySelectorAll("button")][0]);
    await until(() => host.querySelector(".note") && asked.length > before);
  }
  // (the font comes after the words, and can give them more lines: the page asks again)
  const [text, foot] = [host.querySelector(".words") as HTMLElement, host.querySelector("footer") as HTMLElement];
  await until(() => document.fonts.status === "loaded" && asked.at(-1) === text.offsetHeight + foot.offsetHeight);
  const height = Math.min(asked.at(-1) ?? 0, most);
  await page.viewport(WIDTH, height);
  await nextFrame();
  return { host, height, main: host.querySelector("main") as HTMLElement };
}

const rect = (el: Element) => el.getBoundingClientRect();

/** Lines and words of the window that are cut or go past its edges. */
function wrong(host: HTMLElement): string[] {
  return [...host.querySelectorAll<HTMLElement>("h1, p, li, button")].flatMap((el) => {
    const r = rect(el);
    const out = r.right > WIDTH - 17 || r.left < 0 || r.bottom > innerHeight;
    return out || (el.scrollWidth > el.clientWidth + 1 && el.clientWidth) ? [el.textContent ?? ""] : [];
  });
}

test("website flow: the wait window is as high as its words need at its width when it opens and after the note (M2), and no line is cut", async () => {
  const seen = [];
  for (const words of [WORDS, LONG, { ...WORDS, folder: null }]) {
    for (const note of [false, true]) {
      const w = await open(words, { note });
      seen.push([w.main.scrollHeight <= w.main.clientHeight, w.main.clientHeight - w.main.scrollHeight < 2, rect(w.host.querySelector("footer") as Element).bottom <= w.height, wrong(w.host)]);
      w.host.remove();
    }
  }
  expect(seen).toEqual(Array(6).fill([true, true, true, []]));
});

// (a 1920 x 1080 laptop's room above the taskbar at each of Windows' scales, less the title bar's 32 px)
const ROOMS = { "100 %": [1, 1032], "125 %": [1.25, 825], "150 %": [1.5, 672], "175 %": [1.75, 569] } as const;

/** The page drawn with this many of the screen's pixels to one of its own, as at Windows' scales. */
async function drawnAt(ratio: number) {
  // (cleared first: page.viewport takes it back to 1, and the same one sent again would do nothing)
  await cdp().send("Emulation.clearDeviceMetricsOverride");
  await cdp().send("Emulation.setDeviceMetricsOverride", { width: 0, height: 0, deviceScaleFactor: ratio, mobile: false });
  for (let i = 0; i < 100 && devicePixelRatio !== ratio; i++) await nextFrame();
  await nextFrame();
}

test("website flow: the wait window is not wider with that sentence, no word is cut and it is in the room of its screen at 100 %, 125 %, 150 % and 175 %", async () => {
  const seen = [];
  const plain = { ...WORDS, steps: [WORDS.steps[0].slice(WORDS.steps[0].indexOf("If this entry")), WORDS.steps[1]] };
  for (const [scale, [ratio, room]] of Object.entries(ROOMS)) {
    for (const words of [plain, WORDS]) {
      // (with its note: the highest form of the window)
      const w = await open(words, { note: true });
      await drawnAt(ratio);
      seen.push([scale, devicePixelRatio, w.main.clientWidth, w.main.scrollHeight <= w.main.clientHeight, w.height + 32 <= room, wrong(w.host)]);
      w.host.remove();
    }
  }
  await drawnAt(1);
  expect(seen).toEqual(Object.entries(ROOMS).flatMap(([scale, [ratio]]) => Array(2).fill([scale, ratio, WIDTH, true, true, []])));
});

test("website flow: on a screen with too little room, the words scroll and the two buttons stay in sight", async () => {
  const w = await open(WORDS, { note: true, most: 240 });
  const note = w.host.querySelector(".note") as HTMLElement;
  note.scrollIntoView({ block: "nearest" });
  await nextFrame();
  const buttons = [...w.host.querySelectorAll("button")].every((b) => rect(b).bottom <= 240);
  expect([w.main.scrollHeight > w.main.clientHeight, buttons, rect(note).bottom <= rect(w.main).bottom + 1]).toEqual([true, true, true]);
});

test("website flow: a long Downloads path with no space (91 and 115 characters): no word of the window is cut, nothing goes past its right edge, and the path is cut in its middle with “…” (its tooltip whole)", async () => {
  const seen = [];
  for (const length of [91, 115]) {
    const end = "\\OneDrive\\Downloads";
    const folder = `C:\\Users\\${"x".repeat(length - 9 - end.length)}${end}`;
    const w = await open({ ...WORDS, folder });
    const [head, tail] = [...w.host.querySelectorAll<HTMLElement>(".path span")];
    await userEvent.hover(head);
    for (let i = 0; i < 90 && !shownTip(); i++) await nextFrame();
    seen.push([folder.length, head.scrollWidth > head.clientWidth, getComputedStyle(head).textOverflow, tail.textContent, tail.scrollWidth <= tail.clientWidth, shownTip() === folder, wrong(w.host)]);
    await commands.pointerAway();
    for (let i = 0; i < 90 && shownTip(); i++) await nextFrame();
    w.host.remove();
  }
  expect(seen).toEqual([91, 115].map((n) => [n, true, "ellipsis", "OneDrive\\Downloads", true, true, []]));
});

test("website flow: a short Downloads path shows whole", async () => {
  const w = await open(WORDS);
  const [head] = [...w.host.querySelectorAll<HTMLElement>(".path span")];
  expect([head.scrollWidth <= head.clientWidth, (w.host.querySelector(".path") as HTMLElement).textContent?.trim()]).toEqual([true, WORDS.folder]);
});

test("website flow: the wait window in light and dark (its picture read back: light behind the words in light, dark in dark, every line whole)", async () => {
  const w = await open(WORDS);
  const seen = [];
  for (const look of ["light", "dark"] as const) {
    await commands.colorScheme(look);
    await nextFrame();
    const at = await pixelsOf(await commands.picture(".wait"));
    const { r, g, b } = at(8, 8);
    seen.push([Math.min(r, g, b) > 0.9, Math.max(r, g, b) < 0.15, wrong(w.host)]);
  }
  expect(seen).toEqual([[true, false, []], [false, true, []]]);
});

test("website flow: Paste the image has the focus as the window opens; Enter presses it, Tab goes to Cancel", async () => {
  await open(WORDS);
  const at = () => document.activeElement?.textContent?.trim();
  const first = at();
  await userEvent.keyboard("{Enter}");
  await nextFrame();
  const steps = () => called().map((c) => c.name).filter((n) => n.startsWith("wait_"));
  const pasted = steps();
  await userEvent.tab();
  const second = at();
  await userEvent.keyboard("{Enter}");
  await nextFrame();
  expect([first, pasted, second, steps()]).toEqual(["Paste the image", ["wait_paste"], "Cancel", ["wait_paste", "wait_cancel"]]);
});
