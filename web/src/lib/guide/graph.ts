// The graph under a demo: curves of the demo's own over the page's, with their names, and a live picture of it. They
// are drawn on the page's graph itself: the page's state, its curves and its scale don't know of them.

import { line, type Range, type Values } from "../graph/scales";
import type { MakeEq } from "../../screens/eq/layout/eq.svelte";
import type { DemoCurve } from "./index";
import { named } from "./measure";

export interface GraphPlace {
  /** the graph with its axes */
  el: () => HTMLElement | null;
  /** the line of its curves' names */
  names: () => HTMLElement | null;
  f: () => readonly number[];
  range: () => Range;
  /** the target, while the graph shows the difference from it: a curve is given in dB, and drawn less it */
  less: () => Values | null;
}

/** Make an EQ's graph. */
export const eqGraph = (eq: MakeEq): GraphPlace => ({
  el: () => named("graph"),
  names: () => named("curve-names"),
  f: () => eq.drawing.f,
  range: () => eq.drawing.range,
  less: () => (eq.drawing.rel ? (eq.curves?.target ?? null) : null),
});

const SVG = "http://www.w3.org/2000/svg";

export class Curve implements DemoCurve {
  #graph: GraphPlace;
  #path = document.createElementNS(SVG, "path");
  #name: HTMLElement | null = null;
  #vals: Values;
  #drawn = "";

  constructor(
    graph: GraphPlace,
    o: { vals: Values; name?: string; colour: string; width?: number; dash?: string },
  ) {
    const { colour, width = 2.2, dash } = o;
    this.#graph = graph;
    this.#vals = o.vals;
    this.#path.style.cssText = "fill: none; stroke-linejoin: round; vector-effect: non-scaling-stroke";
    this.#path.style.stroke = colour;
    this.#path.setAttribute("stroke-width", String(width));
    if (dash) this.#path.setAttribute("stroke-dasharray", dash);
    this.#path.dataset.demoCurve = o.name ?? "";
    if (o.name) {
      // (as CurveNames draws a name, without its eye: there is nothing to click)
      const name = document.createElement("span");
      name.dataset.demoCurve = o.name;
      name.style.cssText = "display: inline-flex; align-items: center; gap: 6px; height: 24px; color: var(--ink2)";
      const key = document.createElementNS(SVG, "svg");
      key.setAttribute("width", "20");
      key.setAttribute("height", "4");
      const stroke = document.createElementNS(SVG, "line");
      for (const [k, v] of Object.entries({ x1: 0, x2: 20, y1: 2, y2: 2, "stroke-width": width })) {
        stroke.setAttribute(k, String(v));
      }
      if (dash) stroke.setAttribute("stroke-dasharray", dash);
      stroke.style.stroke = colour;
      key.append(stroke);
      name.append(key, o.name);
      this.#name = name;
    }
    this.draw();
  }

  set(vals: Values): void {
    this.#vals = vals;
    this.draw();
  }

  /** On the graph as it is now: its scale, or its view, may have changed; the page may have drawn it anew. */
  draw(): void {
    const plot = this.#graph.el()?.querySelector(".plot > svg");
    if (!plot) return;
    if (this.#path.parentNode !== plot) plot.append(this.#path);
    const names = this.#name && this.#graph.names();
    if (names && this.#name!.parentNode !== names) names.append(this.#name!);
    const less = this.#graph.less();
    const vals = less ? this.#vals.map((v, i) => (v === null || less[i] === null ? null : v - (less[i] ?? 0))) : this.#vals;
    const d = line(this.#graph.f(), vals, this.#graph.range());
    if (d !== this.#drawn) this.#path.setAttribute("d", (this.#drawn = d));
  }

  remove(): void {
    this.#path.remove();
    this.#name?.remove();
  }
}

/** How often a kept graph is drawn again (ms), when it changed. */
const REFRESH_MS = 120;

/** A live picture of `source` in `frame`: a copy, stretched to it, drawn again as the source changes. Returns what
 * ends it, and what fits it to a new size. */
export function picture(source: HTMLElement, frame: HTMLElement): { fit: () => void; end: () => void } {
  let drawn = 0;
  const fit = () => {
    const copy = frame.firstElementChild as HTMLElement | null;
    if (!copy) return;
    const { offsetWidth: w, offsetHeight: h } = source;
    const k = Math.min(frame.clientWidth / Math.max(1, w), frame.clientHeight / Math.max(1, h));
    copy.style.cssText = `position: absolute; width: ${w}px; height: ${h}px; left: ${(frame.clientWidth - w * k) / 2}px; top: ${
      (frame.clientHeight - h * k) / 2
    }px; transform-origin: 0 0; transform: scale(${k})`;
  };
  const draw = () => {
    drawn = performance.now();
    const copy = source.cloneNode(true) as HTMLElement;
    // (the Guide finds the page's own controls by these names)
    for (const el of [copy, ...copy.querySelectorAll("[data-guide], [id]")]) {
      el.removeAttribute("data-guide");
      el.removeAttribute("id");
    }
    frame.replaceChildren(copy);
    fit();
  };
  let late: ReturnType<typeof setTimeout> | undefined;
  const watch = new MutationObserver(() => {
    late ??= setTimeout(
      () => {
        late = undefined;
        draw();
      },
      Math.max(0, drawn + REFRESH_MS - performance.now()),
    );
  });
  draw();
  watch.observe(source, { subtree: true, childList: true, attributes: true, characterData: true });
  return {
    fit,
    end: () => {
      watch.disconnect();
      clearTimeout(late);
    },
  };
}
