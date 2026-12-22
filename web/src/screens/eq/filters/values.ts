// The filters editor's and the handles' numbers (filter_editor.py, eq_page_handles.py): how they are written, their
// limits, the sliders' scale, the knobs' steps, and where the handles' numbers stand.

import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";

/** The types of a filter, as a handle's menu lists them; the Type list has Peak on top, then A to Z. */
export const KINDS: Readonly<Record<string, string>> = { PK: "Peak", LSQ: "Low shelf", HSQ: "High shelf" };
export const TYPES = ["PK", "HSQ", "LSQ"].map((value) => ({ value, text: KINDS[value] }));
export const typeOf = (f: EqFilter): string => (f.type in KINDS ? f.type : "PK");

export const NEW_FILTER: EqFilter = { enabled: true, type: "PK", freq: 1000, gain: 0, q: 1 };

export type Value = "freq" | "gain" | "q";
export interface Limit {
  min: number;
  max: number;
  unit?: string;
}
// (with no limits given: the app's)
const LIMITS: Record<Value, Limit> = {
  freq: { min: 20, max: 20000, unit: "Hz" },
  gain: { min: -36, max: 35, unit: "dB" },
  q: { min: 0.03, max: 27 },
};
export function limitOf(limits: Readonly<Record<string, unknown>>, value: Value): Limit {
  return (limits[`edit.${value}`] as Limit | undefined) ?? LIMITS[value];
}
export const limitText = ({ min, max, unit }: Limit): string =>
  `${numberText(min)} to ${numberText(max)}${unit ? ` ${unit}` : ""}`;

export const within = (v: number, { min, max }: Limit): number => Math.min(max, Math.max(min, v));
/** (never "-0") */
export const rounded = (v: number, places: number): number => Number(v.toFixed(places)) || 0;

/** A frequency from the graph: whole Hz from 100 Hz, else 0.1 Hz. */
export const freqOf = (hz: number, limit: Limit): number => {
  const v = within(hz, limit);
  return rounded(v, v >= 100 ? 0 : 1);
};
export const gainOf = (db: number, limit: Limit): number => rounded(within(db, limit), 1);
/** Q after some notches of the wheel: 10 % each, up: narrower. */
export const qAfter = (q: number, notches: number, limit: Limit): number => {
  const v = within(q * 1.1 ** notches, limit);
  return rounded(v, v < 1 ? 3 : 2);
};

/** A number as a box shows it: six digits at most, never 5e-05. */
export function numberText(v: number): string {
  if (Number.isInteger(v)) return String(v || 0);
  if (Math.abs(v) < 1e-4) return v.toFixed(10).replace(/\.?0+$/, "");
  return String(Number(v.toPrecision(6)));
}
/** A gain as its box shows it: its sign and at least one decimal ("+2.5", "-3.0"), all the decimals of one typed. */
export function gainText(v: number): string {
  const sign = v >= 0 ? "+" : "";
  return sign + (rounded(v, 1) === (v || 0) ? (v || 0).toFixed(1) : numberText(v));
}
export const textOf = (value: Value, v: number): string => (value === "gain" ? gainText(v) : numberText(v));

/** A handle's tooltip. */
export function handleTip(f: EqFilter, i: number): string {
  const hz = f.freq >= 1000 ? `${(f.freq / 1000).toFixed(2)} kHz` : `${numberText(f.freq)} Hz`;
  const gain = `${rounded(f.gain, 1) >= 0 ? "+" : ""}${rounded(f.gain, 1).toFixed(1)}`;
  return (
    `Filter ${i + 1}: ${KINDS[typeOf(f)]}, ${hz}, ${gain} dB, Q ${numberText(f.q)}${f.enabled ? "" : " (off)"}\n` +
    "Drag: freq & gain · Scroll: Q · Right-click: filter type or remove"
  );
}

/** What two EQs are compared by: the same filters in another order (after Sort) are the same EQ. */
export const filtersKey = (filters: readonly EqFilter[]): string =>
  filters
    .map((f) => [f.enabled, f.type, f.freq, f.gain, f.q].join(" "))
    .sort()
    .join("\n");

// ---------------------------------------------------------------- the sliders' scale

/** The dB at the sliders' top: 12, or room over the largest gain, in whole steps of 6 and no more than can be set. */
export function scaleTop(filters: readonly EqFilter[], limit: Limit): number {
  const most = Math.max(12, ...filters.map((f) => Math.abs(f.gain) * 1.2));
  const top = Math.min(most, Math.max(Math.abs(limit.min), limit.max));
  return Math.max(6, Math.floor((top + 5.999) / 6) * 6);
}
/** The dB marked beside the sliders, the highest first: every 6, every 12 past 24. */
export function marksOf(top: number): number[] {
  const step = top <= 24 ? 6 : 12;
  const n = Math.floor(top / step);
  return Array.from({ length: 2 * n + 1 }, (_, i) => (n - i) * step);
}
export const markText = (db: number): string => (db > 0 ? `+${db}` : db < 0 ? `−${-db}` : "0");
/** The part of a slider's track above a gain (0 at its top, 1 at its bottom). */
export const down = (db: number, top: number): number => (top - Math.min(top, Math.max(-top, db))) / (2 * top);

// ---------------------------------------------------------------- the knobs

/** A knob's whole turn; each step is the same per cent (1.2 % of a frequency). */
export const KNOB_STEPS = 600;

/** What a knob shows at a step: three digits. */
export function knobNumber(step: number, limit: Limit): number {
  const v = limit.min * (limit.max / limit.min) ** (step / KNOB_STEPS);
  return within(Number(v.toPrecision(3)), limit);
}
export function knobStep(v: number, limit: Limit): number {
  return Math.round((Math.log(within(v, limit) / limit.min) / Math.log(limit.max / limit.min)) * KNOB_STEPS);
}

/** The notches the mouse wheel turned (up: more). */
export function notches(e: WheelEvent): number {
  const ticks = (e as WheelEvent & { wheelDeltaY?: number }).wheelDeltaY;
  return ticks !== undefined ? ticks / 120 : -e.deltaY / (e.deltaMode === 1 ? 3 : 100);
}
/** Qt turns a slider and a knob this many steps a notch. */
export const WHEEL_STEPS = 3;

// ---------------------------------------------------------------- the handles' numbers

export interface Point {
  x: number;
  y: number;
}
const DOT = 5.5;
const HIGH = 12;
export const numberWidth = (i: number): number => String(i + 1).length * 7 + 2;

/** Where each handle's number has its middle, from its handle's: over it, or under it where the plot's top would cut
 * it off, or beside it or further out where it would cover another number or a handle. */
export function placeNumbers(handles: readonly Point[], width: number, height: number): Point[] {
  type Rect = readonly [left: number, top: number, right: number, bottom: number];
  const dots = handles.map(({ x, y }): Rect => [x - DOT, y - DOT, x + DOT, y + DOT]);
  const taken: Rect[] = [];
  const common = (a: Rect, b: Rect) =>
    Math.max(0, Math.min(a[2], b[2]) - Math.max(a[0], b[0])) * Math.max(0, Math.min(a[3], b[3]) - Math.max(a[1], b[1]));
  return handles.map(({ x, y }, i) => {
    const half = numberWidth(i) / 2;
    const [side, near] = [DOT + 1.5 + half, DOT + 1 + HIGH / 2];
    let best: Point = { x: 0, y: -near };
    let least = Infinity;
    for (let out = 1; out <= 4 && least > 0; out++) {
      const [far, wide] = [near + (out - 1) * HIGH, side + (out - 1) * 2 * half];
      const tries = [
        [0, -far],
        [0, far],
        [wide, 0],
        [-wide, 0],
        [wide, -far],
        [-wide, -far],
        [wide, far],
        [-wide, far],
      ];
      for (const [dx, dy] of tries) {
        const [left, top] = [x + dx - half, y + dy - HIGH / 2];
        const rect: Rect = [left, top, left + 2 * half, top + HIGH];
        if (top < 0 || rect[3] > height || left < -4 || rect[2] > width + 4) continue;
        let covers = 0;
        for (const other of taken) covers += 10 * common(rect, other);
        for (const dot of dots) covers += common(rect, dot);
        if (covers >= least) continue;
        [least, best] = [covers, { x: dx, y: dy }];
        if (!covers) break;
      }
    }
    const [left, top] = [x + best.x - half, y + best.y - HIGH / 2];
    taken.push([left, top, left + 2 * half, top + HIGH]);
    return best;
  });
}
