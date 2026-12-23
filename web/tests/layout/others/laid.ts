// Other measurements, All results and History as Edge lays them out: opening one, its sizes, and what doesn't fit.

import { cleanup, render, waitFor } from "@testing-library/svelte";
import type { Component } from "svelte";
import { commands, page } from "vitest/browser";
import { standIn, standInOff, type Handlers } from "../../../src/lib/api/mock";
import { settled } from "../../find/stand";
import { nextFrame } from "../drawn";

export const all = <T extends Element = HTMLElement>(s: string, of: ParentNode = document) => [...of.querySelectorAll<T>(s)];
export const q = <T extends Element = HTMLElement>(s: string, of: ParentNode = document) => of.querySelector<T>(s) as T;
export const guide = <T extends HTMLElement = HTMLElement>(name: string) => q<T>(`[data-guide^="${name}"]`);
export const rect = (el: Element) => el.getBoundingClientRect();
export const seen = (el: Element) => el.checkVisibility({ visibilityProperty: true }) && rect(el).width > 0;

export async function still(): Promise<void> {
  await settled();
  await nextFrame();
  await nextFrame();
}
export async function size(width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  await still();
}

export async function openWindow(window: Component, handlers: Handlers, width: number, height: number): Promise<void> {
  await page.viewport(width, height);
  standIn(handlers);
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  render(window, { target: host });
  // (All results draws nothing until its font is read from its file, which takes longer on a busy PC)
  await waitFor(() => {
    if (!host.querySelector("main")) throw new Error("the window has drawn nothing yet");
  });
  await still();
}

/** For afterEach: the window gone, and Edge as it was. */
export async function closed(): Promise<void> {
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.forcedColors(false);
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
}

const named = (el: Element) => (el as HTMLElement).dataset.guide ?? `${el.tagName.toLowerCase()}.${el.className}`;

/** The part of `el` in sight: less what the boxes that scroll around it cut away. */
function inSight(el: Element) {
  const own = rect(el);
  const r = { left: own.left, right: own.right, top: own.top, bottom: own.bottom };
  for (let up = el.parentElement; up; up = up.parentElement) {
    if (getComputedStyle(up).overflowY === "visible") continue;
    const cut = rect(up);
    r.left = Math.max(r.left, cut.left);
    r.right = Math.min(r.right, cut.right);
    r.top = Math.max(r.top, cut.top);
    r.bottom = Math.min(r.bottom, cut.bottom);
  }
  return r;
}

/** What is out of the window or cut, and the controls and words that lie over each other. `sideways`: the boxes that
 * may scroll sideways. */
export function problems(sideways = "none"): string[] {
  const out: string[] = [];
  const every = all("main *").filter((el) => !el.closest("svg") && seen(el));
  for (const el of every) {
    const r = rect(el);
    if (!el.closest(sideways) && (r.left < -0.5 || r.right > innerWidth + 0.5)) out.push(`${named(el)}: out of the window`);
    const cuts = getComputedStyle(el);
    // (a box's gray words are cut in it, as Windows' are)
    if (el.matches(`input, ${sideways}`) || cuts.overflowX === "visible" || cuts.textOverflow === "ellipsis") continue;
    if (el.clientWidth && el.scrollWidth > el.clientWidth + 1) out.push(`${named(el)}: ${el.scrollWidth} px in ${el.clientWidth}`);
  }
  const parts = every.filter((el) => el.matches("button, label, summary, input, p, h2, .combo, .one, .chart, .side") && !el.parentElement?.closest("button, label, .combo, summary, .side"));
  parts.forEach((a, i) => {
    for (const b of parts.slice(i + 1)) {
      if (a.contains(b) || b.contains(a)) continue;
      const [m, n] = [inSight(a), inSight(b)];
      if (Math.min(m.right, n.right) - Math.max(m.left, n.left) > 1 && Math.min(m.bottom, n.bottom) - Math.max(m.top, n.top) > 1) {
        out.push(`${named(a)} over ${named(b)}`);
      }
    }
  });
  const main = q("main");
  if (main.scrollHeight > main.clientHeight + 1 || rect(main).bottom > innerHeight + 0.5) out.push("the window's end is out of sight");
  const foot = q(".win-foot");
  if (foot && rect(foot).bottom > innerHeight + 0.5) out.push("the last row is out of sight");
  return out;
}
