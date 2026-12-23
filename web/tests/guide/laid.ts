// The Guide over Make an EQ's page and the tracer's window as Edge lays them out, for the layout tests
// (tests\layout\guide\guide-*.test.ts), and what the page is made of, to compare it before and after a Guide.

import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { commands, page } from "vitest/browser";
import { called, standIn, standInOff } from "../../src/lib/api/mock";
import { eqGraph, openGuide, type Guide, type GuideOptions, type Step } from "../../src/lib/guide";
import { SPEEDS } from "../../src/lib/guide/guide.svelte";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { FILTERS, openEq, Studio } from "../eq/fixture";
import { giveParts } from "../eq/parts";
import { timeLimit } from "../kit/time";
import { nextFrame } from "../layout/drawn";
import { open as openTracer } from "../layout/tracer/open";
import { STATES } from "../tracer/stand";
import { eqSteps, traceSteps } from "./steps";

/** The window's inner sizes: its smallest, a 1920 x 1200 laptop at 175 % and at 150 %, and how it opens. */
export const SIZES = [
  [680, 420],
  [1077, 529],
  [1200, 632],
  [1200, 760],
] as const;

export const rect = (el: Element) => el.getBoundingClientRect();
type Side = Pick<DOMRect, "left" | "top" | "right" | "bottom">;
/** px² that two parts share */
export const shared = (a: Side, b: Side) =>
  Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) *
  Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
export const inside = (a: Side, room = 0) =>
  a.left >= room && a.top >= room && a.right <= innerWidth - room && a.bottom <= innerHeight - room;

export async function drawnAgain(frames = 3): Promise<void> {
  await tick();
  for (let i = 0; i < frames; i++) await nextFrame();
}

/** The demos as fast as the page draws: each move is one frame. (The speed 4× of the step list is this until the test
 * ends.) */
export function atOnce(guide: Guide): void {
  (SPEEDS as unknown as number[])[4] = 500;
  guide.setSpeed(4);
}

const guides: Guide[] = [];

export type Options = Partial<GuideOptions> & {
  /** the step it starts at, from 0 */
  at?: number;
  /** its demo doesn't start */
  still?: boolean;
};

const parts = (guide: Guide) => {
  const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(`.guide ${s}`);
  return {
    guide,
    q,
    all: (s: string) => [...document.querySelectorAll<HTMLElement>(`.guide ${s}`)],
    /** a control of the Guide's own */
    own: (name: string) => q<HTMLButtonElement>(`[data-guide='guide-${name}']`)!,
    card: () => q(".guide-card")!,
    title: () => q("h3")?.textContent,
    /** what a demo shows of a kind */
    shown: (kind: string) => q(`[data-shown='${kind}']`),
    marks: () => [...document.querySelectorAll<HTMLElement>("[data-marker]")].map((m) => Number(m.dataset.marker)),
    key: (key: string, more: KeyboardEventInit = {}) =>
      void fireEvent.keyDown(document.activeElement ?? document.body, { key, ...more }),
  };
};

/** What `ready` waits for, looked at each frame, at most 8 s times the time factor. */
export async function until(ready: () => unknown, what = String(ready)): Promise<void> {
  const [from, limit] = [performance.now(), timeLimit(8_000)];
  while (!ready()) {
    if (performance.now() - from > limit) throw new Error(`Not within ${limit / 1000} s: ${what}`);
    await nextFrame();
  }
}

async function begin(steps: Step[], host: string, { at = 0, still, ...options }: Options) {
  const guide = openGuide(steps, { host, ...options });
  guides.push(guide);
  await guide.settled;
  if (at) await guide.go(at);
  if (still) {
    // (before its own start: Stop demo ends the wait for that too)
    guide.stopDemo();
    await drawnAgain(1);
  }
  return guide;
}

export async function eqPage(width = 1200, height = 760, features?: string[]) {
  giveParts();
  await commands.reducedMotion(false);
  await page.viewport(width, height);
  const studio = new Studio();
  standIn(studio.handlers(features && { features: { mode: "custom", on: features, defaults: true, shown: features } }));
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openEq({ target: host });
  w.eq.showEq({ id: "1#1", filters: FILTERS });
  await waitFor(() => {
    if (!w.eq.numbers) throw new Error("No numbers yet");
  });
  await drawnAgain();
  /** All that the page is: its parts, the values in its boxes, its state, the settings, what Rust was asked. */
  const now = () => ({
    page: host.innerHTML,
    boxes: [...host.querySelectorAll<HTMLInputElement>("input, textarea")].map((b) => `${b.value} ${b.checked}`),
    html: { ...document.documentElement.dataset },
    body: [...document.body.children].map((c) => c.className),
    pane: w.eq.pane,
    staged: w.eq.staged,
    marker: w.eq.marker,
    view: w.eq.view,
    settings: JSON.stringify([studio.settings, w.eq.settings]),
    // (the main window itself asks these two as it hides and as it shows again)
    asked: called()
      .map((c) => c.name)
      .filter((name) => name !== "session_save" && name !== "app_state"),
    // (what the page keeps as its window hides: nothing that a demo showed)
    kept: [...new Set([JSON.stringify(kept), ...saved()])],
  });
  const saved = () => called().filter((c) => c.name === "session_save").map((c) => JSON.stringify(c.args));
  await emit("window-hiding", null);
  const kept = called().findLast((c) => c.name === "session_save")!.args;
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    host,
    studio,
    now,
    graph: () => eqGraph(w.eq),
    async start(o: Options = {}, steps = eqSteps(w.eq)) {
      return parts(await begin(steps, ".make-eq", o));
    },
  };
}
export type EqPage = Awaited<ReturnType<typeof eqPage>>;

export async function tracerPage(size?: number[]) {
  await commands.reducedMotion(false);
  const w = await openTracer(STATES.traced, size);
  await drawnAgain();
  const now = () => ({
    page: w.host.innerHTML,
    boxes: [...w.host.querySelectorAll<HTMLInputElement>("input")].map((b) => `${b.value} ${b.checked}`),
    asked: called().map((c) => c.name),
  });
  return { ...w, now, start: async (o: Options = {}, steps = traceSteps()) => parts(await begin(steps, ".tracer", o)) };
}

export async function putBack(): Promise<void> {
  for (const g of guides.splice(0)) {
    g.setAll(false);
    g.setSpeed(2);
    await g.end();
  }
  (SPEEDS as unknown as number[])[4] = 4;
  closeBubble("say");
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
}
