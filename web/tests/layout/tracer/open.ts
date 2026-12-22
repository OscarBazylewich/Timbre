// The tracer's window opened in Edge over the stand-in, for the layout tests.

import { render } from "@testing-library/svelte";
import { page } from "vitest/browser";
import type { TraceState } from "../../../src/lib/api/types/TraceState.gen";
import { standIn } from "../../../src/lib/api/mock";
import Window from "../../../src/screens/tracer/Window.svelte";
import { Stand } from "../../tracer/stand";
import { nextFrame } from "../drawn";

export const USUAL = [1300, 820];
/** (the smallest that the window is made for: 1.7.17's was 1,040 px wide with its wider side) */
export const SMALL = [860, 520];

export async function open(state: TraceState, [width, height] = USUAL, pixels?: number[]) {
  standIn({});
  const stand = new Stand(state);
  if (pixels) stand.pixels = () => pixels;
  else stand.pixels = () => Array(state.width * state.height * 4).fill(255);
  stand.install();
  await page.viewport(width, height);
  const host = document.createElement("div");
  host.style.cssText = `width: ${width}px; height: ${height}px; position: fixed; left: 0; top: 0; overflow: hidden`;
  document.body.append(host);
  render(Window, { target: host });
  const part = state.picture ? ".stage" : ".drop";
  for (let i = 0; i < 100 && !host.querySelector(part); i++) await nextFrame();
  await nextFrame();
  await nextFrame();
  const q = <T extends Element = HTMLElement>(s: string) => host.querySelector<T>(s) as T;
  const guide = (name: string) => q(`[data-guide='${name}']`);
  return { stand, host, q, guide };
}

/** A state of the sample graph as a picture a tenth as large (a test's pixels go through JSON). */
export function tenth(state: TraceState, change: Partial<TraceState> = {}): TraceState {
  const { y1, y2, x1, x2 } = state.lines;
  const line = (l: typeof y1) => ({ ...l, at: l.at / 10 });
  const small = (a: [number, number][]): [number, number][] => a.map(([p, v]) => [p / 10, v]);
  return {
    ...state,
    width: 120,
    height: 72,
    lines: { y1: line(y1), y2: line(y2), x1: line(x1), x2: line(x2) },
    axes: state.axes && { ...state.axes, x: small(state.axes.x), y: small(state.axes.y), top: 7.7, left: 9.7 },
    traces: state.traces && state.traces.map((ys) => ys.filter((_, i) => i % 10 === 0).map((y) => y && y / 10)),
    ...change,
  };
}

export const rect = (el: Element) => el.getBoundingClientRect();
