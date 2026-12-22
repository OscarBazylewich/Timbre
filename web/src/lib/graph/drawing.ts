// What Make an EQ's graph shows (eq_page_graph.py's draw): the curves with their names, colours and line styles, in
// the order they are drawn, the scale, the shaded ends and the values under the pointer. All of it from what Rust
// worked out: nothing here works out a curve but the difference from the target. Graph.svelte draws it; the floating
// copy has its target, measurement and With the EQ.

import { autoRange, EMPTY_DB, fixedRange, HIGH, LOW, middleOf, nearest, type Range, type Values } from "./scales";

export interface Curve {
  /** its own among the graph's curves (two previews can have one name: a model from two databases) */
  id: string;
  /** "target", "meas", "with", "preview:<name>" or "pin:<name>": what "hidden" of settings.json holds. */
  key: string;
  name: string;
  vals: Values;
  /** a colour of the page (a token of theme\tokens.css) */
  colour: string;
  width: number;
  dash?: string;
  /** hidden by a click on its name: its name stays, gray */
  hidden: boolean;
  /** its ✕'s tooltip, for a name with one */
  remove?: string;
}

export interface Reading {
  name: string;
  vals: Values;
}

export interface Drawing {
  f: readonly number[];
  /** Difference from target: each curve minus the target, the axis "Δ dB" */
  rel: boolean;
  curves: readonly Curve[];
  /** each file's curve (L, R, seatings), thin and gray behind the average */
  channels: readonly Values[];
  /** how far off a converted target may be: its lower and upper edge */
  spread: readonly [Values, Values] | null;
  /** the frequencies outside the fit range, "not scored" */
  shades: readonly [number, number][];
  range: Range;
  readings: readonly Reading[];
}

export interface Preview {
  key: string;
  name: string;
  vals: Values;
}

/** An EQ kept to compare. */
export interface Pin {
  name: string;
  /** what its filters do, at the curves' frequencies */
  gain: Values;
  /** a token of theme\tokens.css, as its row in Listen has it */
  colour: string;
  /** its tick "Graph" */
  shown: boolean;
}

export interface Given {
  f: readonly number[];
  target: readonly number[];
  meas: readonly number[];
  channels: readonly (readonly number[])[];
  channelNames: readonly string[];
  /** the target is converted for the measurement's rig: its name says for which, its band how far off it may be */
  convertedFor: string | null;
  uncertainty: readonly number[] | null;
  band: Range;
}

export interface Views {
  view: string;
  y: string;
  channels: boolean;
  hidden: readonly string[];
}

export const PREVIEW = "preview:";
export const PIN = "pin:";
/** The keys that the graph has for every EQ ("mine": read in settings.json, no curve has it today). */
export const FIXED = ["target", "meas", "with", "mine"] as const;
/** The most previews at a time. */
export const PREVIEWS = 4;
/** An EQ with no gain over this anywhere changes nothing: no "With the EQ" curve. */
export const NO_EFFECT_DB = 0.005;

// (the fourth is the EQ's own colour, as in 1.7.17)
export const PREVIEW_COLOURS = ["var(--g-c3)", "var(--g-c5)", "var(--g-c4)", "var(--g-eq)"] as const;

export const changesSomething = (gain: Values): boolean => gain.some((v) => v !== null && Math.abs(v) > NO_EFFECT_DB);

const plus = (a: Values, b: Values, sign = 1): (number | null)[] =>
  a.map((v, i) => {
    const w = b[i];
    return v === null || w === null || w === undefined ? null : v + sign * w;
  });

export interface Parts {
  given: Given;
  views: Views;
  /** the measurement with the EQ shown (null: no EQ, or one that changes nothing) */
  withEq: Values | null;
  previews: readonly Preview[];
  pins: readonly Pin[];
  /** the files that Files took out of Channels */
  filesOff: ReadonlySet<string>;
}

export function drawingOf({ given, views, withEq, previews, pins, filesOff }: Parts): Drawing {
  const { f, target, meas } = given;
  const rel = views.view === "rel";
  const seen = (vals: Values): Values => (rel ? plus(vals, target, -1) : vals);
  const hidden = new Set(views.hidden);
  const curves: Curve[] = [];
  const readings: Reading[] = [];
  const add = (c: Omit<Curve, "id" | "vals" | "hidden"> & { id?: string }, vals: Values, read?: string) => {
    const curve = { id: c.key, ...c, vals: seen(vals), hidden: hidden.has(c.key) };
    curves.push(curve);
    if (read && !curve.hidden) readings.push({ name: read, vals: curve.vals });
  };
  const targetName = given.convertedFor === null ? "Target" : `Target (for ${given.convertedFor})`;
  add({ key: "target", name: targetName, colour: "var(--g-tgt)", width: 1.3, dash: "5 3" }, target, "Target");
  add({ key: "meas", name: "Measurement", colour: "var(--g-meas)", width: 1.6 }, meas, "Measurement");
  previews.forEach((p, i) => {
    if (p.vals.length !== f.length) return;
    const colour = PREVIEW_COLOURS[i % PREVIEW_COLOURS.length];
    const [id, key] = [PREVIEW + p.key, PREVIEW + p.name];
    add({ id, key, name: `${p.name} (preview)`, colour, width: 1.6, dash: "1.6 3.2", remove: "Remove preview" }, p.vals);
  });
  pins.forEach((p, i) => {
    if (!p.shown || p.gain.length !== f.length) return;
    const [id, key] = [`${PIN}${i}:${p.name}`, PIN + p.name];
    const remove = "Remove from EQs to compare";
    add({ id, key, name: p.name, colour: p.colour, width: 1.6, dash: "6 4", remove }, plus(meas, p.gain));
  });
  if (withEq) add({ key: "with", name: "With the EQ", colour: "var(--g-with)", width: 2.6 }, withEq, "With the EQ");

  const named = given.channelNames.length === given.channels.length;
  const channels =
    views.channels && given.channels.length > 1
      ? given.channels.filter((_, i) => !(named && filesOff.has(given.channelNames[i]))).map(seen)
      : [];
  const u = given.uncertainty;
  const spread: [Values, Values] | null =
    given.convertedFor !== null && u && u.length === f.length && !hidden.has("target")
      ? [seen(plus(target, u, -1)), seen(plus(target, u))]
      : null;
  const [from, to] = given.band;
  const shades = ([[LOW, from], [to, HIGH]] as [number, number][]).filter(([a, b]) => b > a);

  const span = Number(views.y);
  const range = Number.isFinite(span) && span > 0
    ? fixedRange(span, rel ? 0 : middleOf(f, target))
    : autoRange(readings.length ? readings.map((r) => r.vals) : [seen(target), seen(meas)]);
  return { f, rel, curves, channels, spread, shades, range, readings };
}

/** The graph with nothing to draw: the usual axes. */
export const NOTHING: Drawing = {
  f: [],
  rel: false,
  curves: [],
  channels: [],
  spread: null,
  shades: [],
  range: EMPTY_DB,
  readings: [],
};

const signed = (v: number): string => (v < 0 ? "" : "+") + v.toFixed(1);

/** The values under the pointer: "1.25 kHz  ·  Target 61.2 dB  ·  Measurement 59.8 dB", with signs in Difference. */
export function readout(d: Drawing, hz: number): string {
  if (!d.f.length) return "";
  const i = nearest(d.f, hz);
  const at = d.f[i];
  const parts = [at >= 1000 ? `${(at / 1000).toFixed(2)} kHz` : `${at.toFixed(0)} Hz`];
  for (const { name, vals } of d.readings) {
    const v = vals[i];
    if (v !== null && v !== undefined) parts.push(`${name} ${d.rel ? signed(v) : v.toFixed(1)} dB`);
  }
  return parts.join("  ·  ");
}
