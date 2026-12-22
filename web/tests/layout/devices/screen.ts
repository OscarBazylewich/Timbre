// Devices or Profiles in the main window as Edge lays it out, at an inner size.

import { page } from "vitest/browser";
import { standIn } from "../../../src/lib/api/mock";
import type { Screen } from "../../../src/lib/api/types/Screen.gen";
import { openScreen } from "../../devices/open";
import type { Stand } from "../../devices/stand";
import { RUST } from "../../main/fixture";
import { nextFrame } from "../drawn";

export const LONG = "A very long name of a profile for a headphone, its target and the date it was made (2026-12-21)";
/** The window's inner sizes: its smallest, and what a 1920×1080 laptop's screen leaves it at 175 % and at 150 %. */
export const SIZES: [number, number][] = [[680, 420], [1077, 549], [1240, 640]];

export const rect = (el: Element) => el.getBoundingClientRect();

export async function at(screen: Screen, stand: Stand, [width, height]: [number, number]) {
  await page.viewport(width, height);
  standIn({ ...RUST, help_hover: null });
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openScreen(screen, stand, { target: host });
  await document.fonts.ready;
  await nextFrame();
  await nextFrame();
  return w;
}

/** What needs a sideways scroll, is cut without "…", or is past its panel's right side. */
export function problems(root: HTMLElement): string[] {
  const out: string[] = [];
  const name = (el: Element) => (el as HTMLElement).dataset.guide || el.className || el.tagName;
  for (const el of root.querySelectorAll<HTMLElement>("*")) {
    const s = getComputedStyle(el);
    if (!rect(el).width || el.closest("svg")) continue;
    const scrolls = s.overflowX !== "visible";
    if (el.scrollWidth > el.clientWidth + 1 && el.clientWidth && s.textOverflow !== "ellipsis" && (scrolls || el.matches("button, p, h2, h3, td, th"))) {
      out.push(`${name(el)}: wider than its room (${el.scrollWidth} in ${el.clientWidth})`);
    }
    if (rect(el).right > rect(root).right + 0.5) out.push(`${name(el)}: out at the right`);
  }
  // (no control over another)
  const controls = [...root.querySelectorAll("button, input")].map((el) => [el, rect(el)] as const).filter(([, r]) => r.width);
  for (const [i, [a, r]] of controls.entries()) {
    for (const [b, q] of controls.slice(i + 1)) {
      if (r.left < q.right - 0.5 && q.left < r.right - 0.5 && r.top < q.bottom - 0.5 && q.top < r.bottom - 0.5) out.push(`${name(a)} over ${name(b)}`);
    }
  }
  return out;
}
