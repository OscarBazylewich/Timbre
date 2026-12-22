// The tracer's window as Edge lays it out and draws it (src\screens\tracer): what fits at its usual and at a small
// size, the picture and its lines on the canvas, light and dark, and the real mouse and Tab. Ported from
// tests\tracer\test_trace_window.py, test_trace_look.py, test_trace_tab_keys.py and test_trace_steep_end.py. Renamed
// where demo J's look changed what they check (Remove image is a symbol beside the picture's name):
//   "tracer: Remove image is 12 px more than the row's spacing from Open image…"
//   "tracer: the picture's card is drawn in the theme's card colour and border, dark and light (it follows a change),
//    and no control of the window has a style of its own"
// The window's own size on the screen is Rust's (rust\app\src\rules.rs).

import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { focusRing } from "../../../src/lib/api/focus-ring";
import { standInOff } from "../../../src/lib/api/mock";
import { bubbleWords, closeBubble } from "../../../src/lib/ui/bubbles.svelte";
import { STATES, sent } from "../../tracer/stand";
import { computed, nextFrame } from "../drawn";
import { SMALL, USUAL, open, rect, tenth } from "./open";

afterEach(async () => {
  vi.restoreAllMocks();
  closeBubble("tell");
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await page.viewport(1040, 760);
});

/** What shows of the window that is cut or goes out of it: words wider than their part, a part past the edges. */
function cut(host: HTMLElement): string[] {
  const win = rect(host);
  return [...host.querySelectorAll<HTMLElement>("button, p, span, h1")].flatMap((el) => {
    const r = rect(el);
    if (!r.width || el.classList.contains("head")) return [];
    // (a step that is higher than its part scrolls there)
    const low = r.bottom > win.bottom + 0.5 && !el.closest(".scroll-area");
    const out = r.right > win.right + 0.5 || low || r.left < win.left - 0.5;
    const inside = el.scrollWidth > el.clientWidth + 1 && el.clientWidth > 0;
    return out || inside ? [`${el.textContent?.trim()} ${Math.round(r.left)}-${Math.round(r.right)} of ${el.scrollWidth}`] : [];
  });
}

test("tracer: nothing is cut or goes out of the window, at its usual size and at a small one, with no picture and with one", async () => {
  const seen: Record<string, string[]> = {};
  for (const [name, size] of [["usual", USUAL], ["small", SMALL]] as const) {
    for (const state of ["empty", "traced"] as const) {
      const w = await open(tenth(STATES[state], state === "empty" ? { width: 0, height: 0 } : {}), size);
      seen[`${name} ${state}`] = cut(w.host);
      w.host.remove();
    }
  }
  expect(seen).toEqual({ "usual empty": [], "usual traced": [], "small empty": [], "small traced": [] });
});

test("trace: a long picture name is cut in its middle (…), its whole name in its tooltip and for a screen reader, and it does not make the window wider", async () => {
  const name = `${"Some headphone with a long name ".repeat(9)}LAST.words`;
  const w = await open(tenth(STATES.opened, { name }), SMALL);
  const [head, tail, h1] = [w.q(".name .head"), w.q(".name .tail"), w.q("h1")];
  await userEvent.hover(h1);
  for (let i = 0; i < 90 && !document.querySelector("[data-tooltip]:not([hidden])"); i++) await nextFrame();
  expect({
    cut: head.scrollWidth > head.clientWidth && getComputedStyle(head).textOverflow === "ellipsis",
    end: [tail.textContent, tail.scrollWidth <= tail.clientWidth],
    reader: h1.getAttribute("aria-label") === name,
    tooltip: document.querySelector("[data-tooltip]:not([hidden])")?.textContent === name,
    whole: cut(w.host).filter((t) => !t.startsWith("Some")),
    guide: rect(w.guide("trace-guide")).right <= SMALL[0] - 18 + 0.5,
  }).toEqual({ cut: true, end: ["LAST.words", true], reader: true, tooltip: true, whole: [], guide: true });
});

test("trace: the tracer's messages show on every tab (1 Axes, 2 Trace, 3 Save), inside the window", async () => {
  const words = "Can't read the axis labels on this image.\nType the values of the 2 red lines (dB) and the 2 blue lines (Hz), then click Trace automatically.";
  const seen = [];
  for (const size of [USUAL, SMALL]) {
    for (const tab of [0, 1, 2] as const) {
      const w = await open(tenth(STATES.opened, { tab, status: words }), size);
      const [line, side] = [w.q(".side > .status"), rect(w.q(".side"))];
      const r = rect(line);
      seen.push(line.innerText === words && r.top > rect(w.q(".tabs")).bottom && r.bottom <= side.bottom + 0.5 && r.right <= side.right + 0.5 && line.scrollHeight <= line.clientHeight + 1);
      w.host.remove();
    }
  }
  expect(seen).toEqual(Array(6).fill(true));
});

test("tracer: the status line shows all of its words at the usual and the smallest size of the window (its height is the height that its words need)", async () => {
  const words =
    "Couldn't auto-trace this image. Curve covers only 85% of the grid width. From 20 Hz to 41 Hz, a channel curve is below the grid. At 14.2 kHz, a channel curve goes below the grid. Traced to 13.9 kHz.\nFix this step, then go to 3\u00a0Save.";
  const seen = [];
  for (const size of [USUAL, SMALL]) {
    const w = await open(tenth(STATES.opened, { tab: 1, status: words }), size);
    const line = w.q(".side > .status");
    seen.push([line.innerText === words, line.scrollHeight <= line.clientHeight + 1, rect(line).bottom <= size[1]]);
    w.host.remove();
  }
  expect(seen).toEqual(Array(2).fill([true, true, true]));
});

test("tracer: Remove image is at least 12 px more than the row's spacing from Open image…", async () => {
  const w = await open(tenth(STATES.opened, { name: "x".repeat(300) }), SMALL);
  expect(rect(w.guide("trace-open")).left - rect(w.guide("trace-remove")).right).toBeGreaterThanOrEqual(22);
});

/** The canvas's colour at a point of the stage, as [red, green, blue, alpha]. */
function drawn(w: Awaited<ReturnType<typeof open>>, x: number, y: number): number[] {
  const canvas = w.q<HTMLCanvasElement>("canvas");
  const k = canvas.width / canvas.clientWidth;
  return [...(canvas.getContext("2d") as CanvasRenderingContext2D).getImageData(Math.floor(x * k), Math.floor(y * k), 1, 1).data];
}

test("tracer: the picture is drawn fitted and the right way round, its red and blue lines, a curve and Erase's box over it", async () => {
  // (the picture's quarters: red, green over blue, white)
  const quarter = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255]];
  const pixels = Array.from({ length: 120 * 72 }, (_, i) => [...quarter[(i % 120 < 60 ? 0 : 1) + (i < 120 * 36 ? 0 : 2)], 255]).flat();
  const state = tenth(STATES.opened, { traces: [Array(120).fill(50)], tool: "erase", axes: null });
  const w = await open(state, USUAL, pixels);
  const box = rect(w.q(".stage"));
  const s = Math.min((box.width - 20) / 120, (box.height - 20) / 72);
  const at = (x: number, y: number): [number, number] => [x * s + (box.width - 120 * s) / 2, y * s + (box.height - 72 * s) / 2];
  const quarters = [drawn(w, ...at(30, 20)), drawn(w, ...at(90, 20)), drawn(w, ...at(30, 45)), drawn(w, ...at(90, 45))];
  const outside = drawn(w, 3, 3);
  // (a line under the pointer is drawn whole: no gap between dashes at the point read)
  const near = ([x, y]: [number, number]) => userEvent.hover(w.q(".stage"), { position: { x, y } });
  await near(at(60, state.lines.y1.at));
  await nextFrame();
  const red = drawn(w, ...at(75, state.lines.y1.at));
  await near(at(state.lines.x1.at, 30));
  await nextFrame();
  const blue = drawn(w, ...at(state.lines.x1.at, 20));
  const curve = drawn(w, ...at(75.3, 50.5));
  // (a pointer of events alone: there is none to keep)
  vi.spyOn(Element.prototype, "setPointerCapture").mockReturnValue();
  const fire = (type: string, [x, y]: [number, number]) =>
    w.q(".stage").dispatchEvent(new PointerEvent(type, { bubbles: true, clientX: box.left + x, clientY: box.top + y }));
  fire("pointerdown", at(70, 40));
  fire("pointermove", at(100, 48));
  await nextFrame();
  const erase = drawn(w, ...at(85, 44));
  const about = (a: number[], b: number[]) => a.every((v, i) => Math.abs(v - b[i]) <= 3);
  expect({
    quarters,
    outside,
    red: about(red, [217, 48, 37, 255]),
    blue: about(blue, [26, 115, 232, 255]),
    curve: about(curve, [255, 0, 212, 255]),
    erase: about(erase, [249, 224, 222, 255]),
  }).toEqual({ quarters: quarter.map((c) => [...c, 255]), outside: [0, 0, 0, 0], red: true, blue: true, curve: true, erase: true });
});

test("tracer: the picture's part is drawn in the theme's fill and the line round the picture in the theme's, dark and light (they follow a change)", async () => {
  const w = await open(tenth(STATES.opened));
  const box = rect(w.q(".stage"));
  const s = Math.min((box.width - 20) / 120, (box.height - 20) / 72);
  const edge = (box.height - 72 * s) / 2 - 0.5;
  const seen = [];
  for (const look of ["dark", "light"] as const) {
    await commands.colorScheme(look);
    await nextFrame();
    await nextFrame();
    seen.push([getComputedStyle(w.q(".stage")).backgroundColor === computed("var(--field-disabled)"), drawn(w, box.width / 2, edge)[0] > 128]);
  }
  // (see-through white on dark, see-through black on light)
  expect(seen).toEqual([[true, true], [true, false]]);
});

test("tracer: real Tab keys go to no button, tab or tick box of the side, and to no zoom button on the picture", async () => {
  const w = await open(tenth(STATES.opened));
  const seen: (string | null | undefined)[] = [];
  for (let i = 0; i < 9; i++) {
    await userEvent.tab();
    seen.push(document.activeElement?.getAttribute("data-guide"));
  }
  // (the picture had the focus: from it Tab goes on to what follows, then round the window)
  const order = ["trace-d1", "trace-d2", "trace-f1", "trace-f2", "trace-remove", "trace-open", "trace-guide"];
  expect([...new Set(seen.filter((n) => n))].sort()).toEqual([...order].sort());
  expect(w.host.querySelectorAll(".side button:not([tabindex='-1']), .zoom button:not([tabindex='-1'])").length).toBe(0);
});

test("tracer: a click on a zoom button or a tab leaves the focus on the picture; a click on the picture gives it back", async () => {
  const w = await open(tenth(STATES.opened));
  const stage = w.q(".stage");
  const seen = [document.activeElement === stage];
  for (const name of ["trace-zoom-in", "trace-show-all", "trace-tab-save"]) {
    await userEvent.click(w.guide(name));
    seen.push(document.activeElement === stage);
  }
  w.guide("trace-guide").focus();
  await userEvent.click(stage, { position: { x: 300, y: 300 } });
  seen.push(document.activeElement === stage);
  expect([seen, sent().map((s) => s[0])]).toEqual([Array(5).fill(true), ["trace_set", "trace_tool"]]);
});

test("tracer: with the keys in use, no focus ring shows on the picture, after a click on a tab or a zoom button, or on a drop-down's open list; Open image and the closed drop-down have one", async () => {
  onTestFinished(focusRing());
  const w = await open(tenth(STATES.opened));
  const [stage, image] = [w.q(".stage"), w.guide("trace-open")];
  const ringed = () => [...document.querySelectorAll<HTMLElement>("*")].filter((el) => getComputedStyle(el).outlineWidth === "2px" && getComputedStyle(el).outlineStyle !== "none").map((el) => el.dataset.guide ?? el.className);
  /** The window's picture with the focus on `el`: with the mouse in use, then with the keys. */
  const pictures = async (el: HTMLElement) => {
    const out: string[] = [];
    for (const keys of [false, true]) {
      if (keys) document.documentElement.dataset.keys = "";
      else delete document.documentElement.dataset.keys;
      el.focus();
      await nextFrame();
      await nextFrame();
      out.push(await commands.picture("body"));
    }
    return out;
  };
  const [mouse, keys] = await pictures(stage);
  expect([document.activeElement === stage, mouse === keys, ringed()]).toEqual([true, true, []]);
  const [plain, framed] = await pictures(image);
  expect([plain === framed, ringed()]).toEqual([false, ["trace-open"]]);
  await userEvent.click(stage, { position: { x: 300, y: 300 } });
  const seen: unknown[] = [];
  for (const name of ["trace-zoom-in", "trace-show-all", "trace-tab-trace", "trace-tab-save"]) {
    await userEvent.click(w.guide(name));
    await userEvent.keyboard("q");
    seen.push(["keys" in document.documentElement.dataset, ringed()]);
  }
  expect(seen).toEqual(Array(4).fill([true, []]));
  // (3 Save has the drop-downs)
  w.host.remove();
  const save = await open(tenth(STATES.opened, { tab: 2 }));
  save.guide("trace-shows").focus();
  await nextFrame();
  const closed = ringed();
  await userEvent.keyboard("{Alt>}{ArrowDown}{/Alt}{ArrowDown}");
  await expect.poll(() => document.querySelector("[role='listbox']")).not.toBeNull();
  expect([closed, ringed()]).toEqual([["trace-shows"], []]);
});

test("tracer: a press of the real mouse on Remove image while a picture loads is your choice: it keeps the focus after the load", async () => {
  const w = await open(tenth(STATES.traced));
  w.stand.on("trace_remove_image", () => ({}));
  w.stand.change({ busy: "load", status: "Opening image…" });
  window.dispatchEvent(new Event("focus"));
  for (let i = 0; i < 50 && !w.q<HTMLButtonElement>("[data-guide='trace-guide']").disabled; i++) await nextFrame();
  await userEvent.click(w.guide("trace-remove"));
  w.stand.change({ busy: "", status: "", picture: 2, name: "Second" });
  for (let i = 0; i < 50 && w.q("h1").getAttribute("aria-label") !== "Second"; i++) await nextFrame();
  await nextFrame();
  expect(document.activeElement).toBe(w.guide("trace-remove"));
});

test("tracer: Remove image asks first: No is the safe default, its focus goes back to Remove image; Yes, and Open image… has it", async () => {
  const w = await open(tenth(STATES.traced));
  const ask = { title: "Remove image", words: "Remove this image and its traced curves?" };
  w.stand.on("trace_remove_image", ({ yes }) => (yes ? { ...STATES.empty } : yes === false ? {} : { says: { ask } }));
  const asked = async () => {
    await userEvent.click(w.guide("trace-remove"));
    for (let i = 0; i < 50 && !w.q("dialog[open]"); i++) await nextFrame();
    return document.activeElement?.textContent;
  };
  const first = await asked();
  await userEvent.keyboard("{Escape}");
  for (let i = 0; i < 50 && w.q("dialog[open]"); i++) await nextFrame();
  await nextFrame();
  const no = document.activeElement === w.guide("trace-remove");
  await asked();
  await userEvent.click([...w.host.querySelectorAll("dialog button")].find((b) => b.textContent === "Yes") as Element);
  for (let i = 0; i < 50 && !w.q(".drop"); i++) await nextFrame();
  await nextFrame();
  expect([first, no, document.activeElement === w.guide("trace-open")]).toEqual(["No", true, true]);
});

test("tracer: a “do this first” shows at the button that was clicked", async () => {
  const w = await open(tenth(STATES.opened));
  w.stand.on("trace_remove_image", () => ({ says: { bubble: "Trace a curve first." } }));
  await userEvent.click(w.guide("trace-remove"));
  for (let i = 0; i < 50 && !bubbleWords("tell"); i++) await nextFrame();
  const bubble = document.querySelector("[data-bubble]") as Element;
  await nextFrame();
  expect([bubbleWords("tell"), Math.abs(rect(bubble).top - rect(w.guide("trace-remove")).bottom) < 30]).toEqual(["Trace a curve first.", true]);
});
