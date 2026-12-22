// EQ method in Make an EQ, over the stand-in for Rust in studio.ts.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { onTestFinished, vi } from "vitest";
import { standIn, type Handlers } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { settled } from "../../src/lib/forms";
import { AGAIN_MS } from "../../src/screens/eq/method/auto.svelte";
import Method from "../../src/screens/eq/method/Method.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { openEq, type FEATURES } from "../eq/fixture";
import { giveParts } from "../eq/parts";
import { also } from "../kit";
import { settle } from "./settle";
import { MethodStudio } from "./studio";

export * from "./settle";
export * from "./studio";

const wait = globalThis.setTimeout;
/** No wait after a change of the settings before the automatic values are worked out again. */
export function noWait(): void {
  const now = (fn: () => void, ms?: number, ...more: never[]) => wait(fn, ms === AGAIN_MS ? 0 : ms, ...more);
  const spy = vi.spyOn(globalThis, "setTimeout").mockImplementation(now as unknown as typeof setTimeout);
  onTestFinished(() => spy.mockRestore());
}

/** After a change of the settings: the automatic values worked out again. */
export async function again(): Promise<void> {
  await settled();
  await settle();
  await settle();
}

export interface Opened {
  studio?: MethodStudio;
  app?: Partial<AppState>;
  shown?: (typeof FEATURES)[number][];
  target?: HTMLElement;
  /** more of Rust's answers, from the page's first call on */
  rust?: Handlers;
  /** more of the page's parts than EQ method */
  parts?: Parameters<typeof giveParts>[0];
}

/** Make an EQ open, with EQ method in it. */
export async function openMethod({ studio = new MethodStudio(), app = {}, shown, target, rust = {}, parts }: Opened = {}) {
  giveParts({ method: async () => ({ default: Method as never }), ...parts });
  boxes.clear();
  for (const kind of ["say", "tell", "info"] as const) closeBubble(kind);
  const features = shown && { features: { mode: "custom" as const, on: [...shown], defaults: true, shown: [...shown] } };
  const handlers = { ...studio.handlersNow({ ...features, ...app } as Partial<AppState>), ...rust };
  // (a layout test has no kit: each of its files stands in for Rust itself)
  if (target) standIn(handlers);
  else also(handlers);
  const w = await openEq({ target });
  await waitFor(() => {
    if (!w.words("settings-to-try") && !w.guide("hand-source")) throw new Error("no EQ method yet");
  });
  await settle();
  const list = (guide: string) => w.guide(guide)!;
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    studio,
    root: w.c.querySelector<HTMLElement>(".eq-method")!,
    way: (name: "Automatic" | "Manual") => w.tab(name).click(),
    wayNow: () => w.guide("make-way")?.querySelector("[aria-selected='true']")?.textContent?.trim(),
    input: (path: string) => w.guide<HTMLInputElement>(`box:${path}`)!,
    tag: (path: string) => w.words(`box-tag:${path}`),
    /** A choice made in a drop-down of the page, by its words. */
    choose: async (guide: string, words: string) => {
      await fireEvent.click(list(guide));
      await tick();
      const row = [...document.querySelectorAll<HTMLElement>("[role='option']")].find((r) => r.textContent?.trim() === words);
      if (!row) throw new Error(`${guide} has no “${words}”`);
      await fireEvent.click(row);
      await settle();
    },
    rows: async (guide: string) => {
      await fireEvent.click(list(guide));
      await tick();
      const rows = [...document.querySelectorAll<HTMLElement>("[role='option']")].map((r) => r.textContent!.trim());
      await fireEvent.click(list(guide));
      return rows;
    },
    /** Settings open. */
    settings: async () => {
      w.guide("eq-settings")!.querySelector("summary")!.click();
      await settle();
    },
    /** Text typed into a box of Settings. */
    type: async (el: HTMLInputElement, words: string) => {
      el.focus();
      await fireEvent.input(el, { target: { value: words } });
      await again();
    },
    click: async (guide: string) => {
      const el = w.guide(guide);
      if (!el) throw new Error(`no ${guide}`);
      el.focus();
      el.click();
      await settle();
    },
  };
}
export type Page = Awaited<ReturnType<typeof openMethod>>;

export const line = () => bubbleWords("say");
export const told = () => bubbleWords("tell");
export const undo = async () => {
  const buttons = [...document.querySelectorAll<HTMLElement>("[data-layer] button")];
  buttons.find((b) => b.textContent?.trim() === "Undo")!.click();
  await again();
};
