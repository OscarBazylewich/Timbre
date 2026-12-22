// What Other measurements shows of an answer (compare_window.py): the lines of the text, each card's line, the averages
// offered for each rig, and the chart. Rust ranks the measurements and words their reasons (rust\compare).

import type { CmpAnswer } from "../../lib/api/types/CmpAnswer.gen";
import type { CmpItem } from "../../lib/api/types/CmpItem.gen";
import type { Range } from "../../lib/graph/scales";

const plural = (n: number, word: string): string => `${n} ${word}${n === 1 ? "" : "s"}`;

/** The gray line of an answer: how many, and the target's rig that they are ranked for. */
export function statusOf({ items, query, target_rig, target_rig_name }: CmpAnswer): string {
  const found = items.length ? `${plural(items.length, "measurement")} for “${query}”. ` : "";
  const rig = target_rig ? `Target rig: ${target_rig_name}.` : "Target rig unknown; select it above to compare rigs.";
  return found + rig;
}

export const emptyOf = ({ query, errors }: CmpAnswer): string =>
  errors.length
    ? `Couldn't load measurements for “${query}”. Check “Not loaded” below for details.`
    : `No downloadable results for “${query}”. Try a shorter name (e.g., just the model).`;

/** The lines of "Not loaded": "<name> (<source>): <why>" for each; a cause that all share once, at the end. */
export function notLoaded(errors: readonly string[]): { lines: string[]; cause: string } {
  const parts = errors.map((e) => {
    const at = e.indexOf("): ");
    return at < 0 ? { name: e, cause: "" } : { name: e.slice(0, at + 1), cause: e.slice(at + 3) };
  });
  const { cause } = parts[0] ?? { cause: "" };
  const one = cause !== "" && parts.every((p) => p.cause === cause);
  return one ? { lines: parts.map((p) => p.name), cause } : { lines: [...errors], cause: "" };
}

/** Where a measurement is from and what it has, under its name. */
export function aboutOf(c: CmpItem): string {
  return [
    c.source,
    c.rig ? `${c.rig_name}${c.sure ? "" : " (typical)"}` : "unknown rig",
    plural(c.n_files, "file") + (c.channels ? ` (${[...c.channels].join("+")})` : ""),
    c.variant && `“${c.variant}”`,
    c.also.length ? `also ${c.also.join(", ")}` : "",
  ]
    .filter(Boolean)
    .join(" · ");
}

/** On your target's rig, for the colour of its line. */
export const onTargetRig = (a: CmpAnswer, c: CmpItem): boolean => !!a.target_rig && c.rig === a.target_rig;

/** The score's bar, in %: never so short that it looks like none. */
export const barOf = (score: number): number => Math.min(100, Math.max(3, Math.round(score)));

// ---------------------------------------------------------------- the averages

/** Measurements of one rig, to average into one. */
export interface Average {
  rig: string;
  title: string;
  items: readonly CmpItem[];
  /** ticked as the answer comes, by their hashes: none far from the others (a fit problem?), and no copy */
  ticked: readonly string[];
  /** what to know before averaging, one on each line */
  notes: string[];
}

/** Farther than this from the others on its rig (dB). */
const FAR_DB = 2;
/** Nearer than this to another one, it is the same data published twice (dB RMS). */
const COPY_DB = 0.25;

function apart(a: readonly number[], b: readonly number[]): number {
  let sum = 0;
  for (let i = 0; i < a.length; i++) sum += (a[i] - b[i]) ** 2;
  return Math.sqrt(sum / a.length);
}

/** Each copy's hash, and the measurement ranked higher that it is a copy of. */
function copiesOf(items: readonly CmpItem[]): Map<string, CmpItem> {
  const copies = new Map<string, CmpItem>();
  items.forEach((c, i) => {
    const first = items.slice(0, i).find((p) => !copies.has(p.hash) && apart(c.vals, p.vals) < COPY_DB);
    if (first) copies.set(c.hash, first);
  });
  return copies;
}

const plain = (name: string): string =>
  name
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
const far = (c: CmpItem): boolean => c.dev !== null && c.dev >= FAR_DB;
const via = (c: CmpItem): string => c.source + (c.site.startsWith("AutoEq") ? " through AutoEq" : "");

/** One for each known rig with 2 or more measurements that aren't copies: the target's first, then the most. */
export function averagesOf(a: CmpAnswer): Average[] {
  const byRig = new Map<string, CmpItem[]>();
  for (const c of a.items) if (c.rig) byRig.set(c.rig, [...(byRig.get(c.rig) ?? []), c]);
  return [...byRig]
    .sort(([r, x], [s, y]) => Number(s === a.target_rig) - Number(r === a.target_rig) || y.length - x.length)
    .flatMap(([rig, items]) => {
      const copies = copiesOf(items);
      if (items.length - copies.size < 2) return [];
      const doubled = items.flatMap((c) => {
        const first = copies.get(c.hash);
        return first ? [`${via(c)} (same as ${via(first)})`] : [];
      });
      const away = items.filter(far).map((c) => c.source);
      const notes = [
        new Set(items.map((c) => plain(c.name))).size > 1 &&
          "Measurement names differ: verify they're the same model before averaging",
        doubled.length > 0 && `Unchecked by default (duplicate data): ${doubled.join(", ")}`,
        away.length > 0 && `Unchecked by default: ${away.join(", ")} (>2 dB from others on this rig)`,
      ].filter((n) => typeof n === "string");
      const ticked = items.filter((c) => !far(c) && !copies.has(c.hash)).map((c) => c.hash);
      return [{ rig, title: `Average (${items.length} available on ${items[0].rig_name})`, items, ticked, notes }];
    });
}

export const tickWords = (c: CmpItem): string =>
  [c.name, c.source, c.n_files > 1 ? `${c.n_files} files` : ""].filter(Boolean).join(" · ");

// ---------------------------------------------------------------- the chart

export type Line = "top" | "same" | "other" | "average";
export const LINES: Readonly<Record<Line, { colour: string; width: number; dash?: string }>> = {
  top: { colour: "var(--g-with)", width: 2.5 },
  same: { colour: "color-mix(in srgb, var(--g-tgt) 55%, transparent)", width: 1.2 },
  other: { colour: "color-mix(in srgb, var(--g-tgt) 60%, transparent)", width: 1.4, dash: "1.5 3" },
  average: { colour: "var(--g-c4)", width: 3, dash: "8 5" },
};

/** Drawn as on your target's rig: on it, or any while that rig isn't known (nothing to compare with). */
export const lineOf = (a: CmpAnswer, c: CmpItem): Line => (!a.target_rig || c.rig === a.target_rig ? "same" : "other");

/** The names of the lines that these measurements give: those that the pointer can show too. */
export function namesOf(a: CmpAnswer, averages: readonly Average[]): { name: string; line: Line }[] {
  if (!a.items.length) return [];
  const more = a.items.length > 1;
  const has = (line: Line) => more && a.items.some((c) => lineOf(a, c) === line);
  const names: { name: string; line: Line; on: boolean }[] = [
    { name: "Best for your target, or the row at the pointer", line: "top", on: true },
    { name: a.target_rig ? "The rig of your target" : "The other measurements", line: "same", on: has("same") },
    { name: "Other rigs", line: "other", on: has("other") },
    { name: "An average (the pointer on its box)", line: "average", on: averages.length > 0 },
  ];
  return names.filter((n) => n.on).map(({ name, line }) => ({ name, line }));
}

/** The lowest and highest dB: nearly all of what the measurements have from 30 Hz to 12 kHz, 3 dB more on each side,
 * rounded out to 5 dB. */
export function rangeOf({ f, items }: CmpAnswer): Range {
  const inside = f.flatMap((hz, i) => (hz >= 30 && hz <= 12000 ? [i] : []));
  const vals = items.flatMap((c) => inside.map((i) => c.vals[i])).sort((a, b) => a - b);
  if (!vals.length) return [-15, 15];
  const at = (part: number) => vals[Math.floor(vals.length * part)];
  return [Math.floor((at(0.01) - 3) / 5) * 5, Math.ceil((at(0.99) + 3) / 5) * 5];
}

export function meanOf(items: readonly CmpItem[]): number[] {
  return items[0].vals.map((_, i) => items.reduce((sum, c) => sum + c.vals[i], 0) / items.length);
}

/** The step of the dB marks at a plot's height: their numbers never touch. */
export function stepFor([low, high]: Range, height: number): number {
  return [5, 10, 20, 40].find((step) => (step / (high - low)) * height >= 18) ?? 80;
}
