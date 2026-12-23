// The filters on Make an EQ's page as Edge lays it out, for the layout tests (tests\layout\eq\filters-*.test.ts).

import { cleanup } from "@testing-library/svelte";
import { commands, page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../src/lib/api/mock";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { nextFrame } from "../layout/drawn";
import { DEVICE_BANNER } from "../main/fixture";
import { openFilters, type Open } from "./fixture";

/** The window's inner sizes: its smallest, a 1920 x 1200 laptop at 175 % and at 150 %, and how it opens. */
export const SIZES = [
  [680, 420],
  [1077, 529],
  [1200, 632],
  [1200, 760],
] as const;

/** The same windows, and all but the smallest (which is higher by the bar then) with the warning bar over the page. */
export const WINDOWS = [
  ...SIZES.map((size) => ({ size, bar: false })),
  ...SIZES.slice(1).map((size) => ({ size, bar: true })),
];

export const rect = (el: Element) => el.getBoundingClientRect();
export const middle = (el: Element) => {
  const r = rect(el);
  return { x: r.left + r.width / 2, y: r.top + r.height / 2 };
};
export const meets = (a: DOMRect, b: DOMRect) =>
  a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
/** What a click at an element's middle goes to. */
export const onTop = (el: Element) => {
  const { x, y } = middle(el);
  return document.elementFromPoint(x, y);
};
/** (what the floating graph and the sizes follow is measured in one frame and drawn in the next) */
export async function drawnAgain(): Promise<void> {
  for (let i = 0; i < 4; i++) await nextFrame();
}

/** `bar`: the warning bar over the page (the device that plays has an EQ on that can't play). */
export async function laidOut(width: number, height: number, { bar = false, ...o }: Open & { bar?: boolean } = {}) {
  await page.viewport(width, height);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openFilters(standIn, { target: host, ...o, app: { ...(bar && { eq_banner: DEVICE_BANNER }), ...o.app } });
  await drawnAgain();
  const stage = w.c.querySelector<HTMLElement>(".stage")!;
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    stage,
    strip: w.c.querySelector<HTMLElement>(".editor .strip"),
    card: () => w.guide("live-graph"),
    async size(width: number, height: number) {
      await page.viewport(width, height);
      await drawnAgain();
    },
    /** The graph column scrolled to a place (px), or so that the filters' top is this far under its own. */
    async scrolled(to: number | { filters: number }) {
      stage.scrollTop =
        typeof to === "number" ? to : stage.scrollTop + rect(w.guide("filters-editor")!).top - rect(stage).top - to.filters;
      await drawnAgain();
    },
  };
}
export type Laid = Awaited<ReturnType<typeof laidOut>>;

/** The pointer pressed on an element, moved by dx, dy (px) and let go, as Edge gives it to the page. `from`: where on
 * the element (px from its left and top), else its middle. */
export async function dragBy(el: Element, dx: number, dy: number, from?: { x: number; y: number }): Promise<void> {
  const r = rect(el);
  const at = from ?? { x: r.width / 2, y: r.height / 2 };
  await userEvent.dragAndDrop(el, document.body, {
    // (Playwright counts from inside the element's border)
    sourcePosition: { x: at.x - el.clientLeft, y: at.y - el.clientTop },
    targetPosition: { x: r.left + at.x + dx, y: r.top + at.y + dy },
    force: true,
    steps: 12,
  } as object);
}

export async function putBack(): Promise<void> {
  closeBubble("say");
  cleanup();
  standInOff();
  delete document.documentElement.dataset.keys;
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
}
