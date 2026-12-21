// The Hz and dB at a point of the picture, from the axes Rust gives (columns and rows with their values).

import type { TraceAxes } from "../../lib/api/types/TraceAxes.gen";

/** The value at `p`: straight between the two points round it, and on past the ends as the end parts go. */
function between(points: readonly [number, number][], p: number): number {
  let i = 1;
  while (i < points.length - 1 && p > points[i][0]) i++;
  const [p0, v0] = points[i - 1];
  const [p1, v1] = points[i];
  return v0 + ((v1 - v0) * (p - p0)) / (p1 - p0);
}

export function hzAt(axes: TraceAxes, x: number): number {
  return Math.exp(between(axes.x.map(([p, hz]) => [p, Math.log(hz)]), x));
}

export function dbAt(axes: TraceAxes, y: number): number {
  return between(axes.y, y);
}

/** The words beside the pointer: "1.25 kHz · +3.4 dB". */
export function readout(axes: TraceAxes, x: number, y: number): string {
  const f = hzAt(axes, x);
  const v = dbAt(axes, y);
  const hz = f >= 1000 ? `${(f / 1000).toFixed(f >= 10000 ? 1 : 2)} kHz` : `${f.toFixed(f < 100 ? 1 : 0)} Hz`;
  return `${hz} · ${v >= 0 ? "+" : ""}${v.toFixed(1)} dB`;
}
