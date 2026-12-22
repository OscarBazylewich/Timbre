// The scales of Make an EQ's two graphs (eq_page_graph.py's draw): 20 Hz to 20 kHz on a log scale, dB up. A place is
// a part of the plot, 0 to 1, from its left or its top.

export const LOW = 20;
export const HIGH = 20000;
const DECADES = Math.log(HIGH / LOW);

export const across = (hz: number): number => Math.log(hz / LOW) / DECADES;
export const hzAt = (part: number): number => LOW * Math.exp(part * DECADES);

export const HZ_MARKS: readonly [number, string][] = [
  [20, "20"],
  [50, "50"],
  [100, "100"],
  [200, "200"],
  [500, "500"],
  [1000, "1k"],
  [2000, "2k"],
  [5000, "5k"],
  [10000, "10k"],
  [20000, "20k"],
];

export type Values = readonly (number | null)[];
/** The lowest and the highest dB of a plot. */
export type Range = readonly [number, number];

/** The dB scale of the empty graph: as a levelled IEM's curves span it. */
export const EMPTY_DB: Range = [-15, 15];
/** The EQ graph's with no EQ. */
export const EMPTY_EQ = 12;
/** The most that Automatic shows (dB). */
export const MOST_DB = 60;

/** Automatic: the lowest and highest of `curves`, 2 dB more on each side, rounded out to 5 dB, 60 dB at most. */
export function autoRange(curves: readonly Values[]): Range {
  let [least, most] = [Infinity, -Infinity];
  for (const curve of curves) {
    for (const v of curve) {
      if (v === null || !Number.isFinite(v)) continue;
      if (v < least) least = v;
      if (v > most) most = v;
    }
  }
  if (least > most) return EMPTY_DB;
  const high = Math.ceil((most + 2) / 5) * 5;
  return [Math.max(Math.floor((least - 2) / 5) * 5, high - MOST_DB), high];
}

/** Python's round: a half goes to the even number. */
function round(v: number): number {
  const down = Math.floor(v);
  const part = v - down;
  if (part !== 0.5) return part < 0.5 ? down : down + 1;
  return down % 2 === 0 ? down : down + 1;
}

/** `span` dB round `centre`, its ends on 5 dB. */
export function fixedRange(span: number, centre: number): Range {
  const low = round((centre - span / 2) / 5) * 5;
  return [low, low + span];
}

/** The target's average over 100 Hz to 10 kHz: the centre of a fixed Y range. */
export function middleOf(f: readonly number[], vals: Values): number {
  let [sum, n] = [0, 0];
  for (let i = 0; i < f.length; i++) {
    const v = vals[i];
    if (f[i] < 100 || f[i] > 10000 || v === null || v === undefined) continue;
    sum += v;
    n++;
  }
  return n ? sum / n : 0;
}

/** Half the EQ graph's scale (dB, both ways from 0): 6 dB at least, room over the curve and over the handles, which
 * stand at `handles` dB. */
export function eqTop(gain: Values, handles: readonly number[] = []): number {
  let most = 0;
  for (const v of gain) if (v !== null) most = Math.max(most, Math.abs(v));
  let highest = 0;
  for (const v of handles) highest = Math.max(highest, Math.abs(v));
  return Math.max(6, most * 1.15, highest * 1.25);
}

/** The dB marks inside a range, each `step`, its ends left out (their words would stick out of the plot). */
export function marks([low, high]: Range, step: number): number[] {
  const out: number[] = [];
  for (let k = Math.floor(low / step) + 1; k * step < high - 1e-9; k++) out.push(k * step);
  return out;
}

/** The step of the EQ graph's marks: its few pixels hold about five. */
export function eqStep(top: number): number {
  return top <= 12.5 ? 5 : top <= 25 ? 10 : 20;
}

/** The plots are drawn in a box of this many units each way, stretched to the plot's size. */
export const UNITS = 1000;

const places = new WeakMap<readonly number[], string[]>();

/** Each frequency's place across, as a path has it (kept: a held handle draws the same frequencies again and again). */
function placesOf(f: readonly number[]): string[] {
  let known = places.get(f);
  if (!known) {
    known = f.map((hz) => (Math.round(across(hz) * UNITS * 10) / 10).toString());
    places.set(f, known);
  }
  return known;
}

/** A curve's line as an SVG path; a value that isn't there breaks it. */
export function line(f: readonly number[], vals: Values, [low, high]: Range): string {
  const x = placesOf(f);
  const k = (UNITS * 10) / (high - low);
  let d = "";
  let pen = "M";
  for (let i = 0; i < x.length; i++) {
    const v = vals[i];
    if (v === null || v === undefined || !Number.isFinite(v)) {
      pen = "M";
      continue;
    }
    d += pen + x[i] + " " + Math.round((high - v) * k) / 10;
    pen = "L";
  }
  return d;
}

/** The area between two curves, or from a curve to 0 dB (`other` null). */
export function area(f: readonly number[], vals: Values, other: Values | null, range: Range): string {
  const top = line(f, vals, range);
  if (!top) return "";
  if (other) {
    const x = placesOf(f);
    const k = (UNITS * 10) / (range[1] - range[0]);
    let back = "";
    for (let i = x.length - 1; i >= 0; i--) back += "L" + x[i] + " " + Math.round((range[1] - (other[i] ?? 0)) * k) / 10;
    return `${top}${back}Z`;
  }
  const x = placesOf(f);
  const zero = Math.round((range[1] / (range[1] - range[0])) * UNITS * 10) / 10;
  return `${top}L${x[x.length - 1]} ${zero}L${x[0]} ${zero}Z`;
}

/** The point of `f` nearest to a frequency (the readout shows values that are there, none in between). */
export function nearest(f: readonly number[], hz: number): number {
  let [low, high] = [0, f.length - 1];
  while (high - low > 1) {
    const mid = (low + high) >> 1;
    if (f[mid] <= hz) low = mid;
    else high = mid;
  }
  return hz - f[low] <= f[high] - hz ? low : high;
}
