// The checker of a Guide's steps, for the tests (GH-X05, tour.py's problems): what a step or its demo points at that
// isn't there, can't be seen or is outside the window, and a step with no words. Each step's `before` runs and is put
// back, as in the Guide, and the page settles before anything is measured.

import { tick } from "svelte";
import { controlOf, said } from "./demo";
import type { Found, Step } from "./index";
import { boxOf, laidOut, scrollIntoSight, shownOf, windowSize } from "./measure";
import { box, cut, height, round, width } from "./place";
import { Stage } from "./staging";

export interface Problem {
  /** the step's number, from 1 */
  n: number;
  title: string;
  why: string;
}

async function where(found: Found | readonly Found[]): Promise<string | null> {
  if (!found || (Array.isArray(found) && !found.length)) return "no control";
  const els = shownOf(found);
  if (!els.length) return "not shown";
  scrollIntoSight(els[0]);
  await laidOut();
  const win = windowSize();
  const all = els.map(boxOf).filter((b) => width(b) > 0 && height(b) > 0);
  const b = all.length ? all.reduce(round) : boxOf(els[0]);
  const seen = cut(b, box(0, 0, win.width, win.height));
  if (width(seen) >= 4 && height(seen) >= 4) return null;
  return `outside the window (${[b.left, b.top, width(b), height(b)].map(Math.round).join(", ")})`;
}

export async function problems(steps: readonly Step[]): Promise<Problem[]> {
  const out: Problem[] = [];
  for (const [k, s] of steps.entries()) {
    const tell = (why: string) => out.push({ n: k + 1, title: s.title, why });
    const stage = new Stage();
    try {
      if (s.after) stage.undo(s.after);
      await s.before?.(stage);
      await tick();
      await laidOut();
      let alt = false;
      const why = await where(s.target());
      if (why && s.alt) {
        const other = await where(s.alt());
        alt = !other;
        if (other) tell(`${why} (and its stand-in: ${other})`);
      } else if (why) tell(why);
      const demo = alt ? s.altDemo : s.demo;
      for (const [n, a] of ((typeof demo === "function" ? demo() : demo) ?? []).entries()) {
        const target = controlOf(a);
        const missing = target && (await where(target()));
        if (missing) tell(`demo action ${n + 1}: ${missing}`);
      }
      if (!said(alt && s.altText !== undefined ? s.altText : s.text).trim()) tell("no words");
    } catch (e) {
      tell(`${e instanceof Error ? e.message : String(e)}`);
    } finally {
      await stage.putBack();
      await tick();
    }
  }
  return out;
}
