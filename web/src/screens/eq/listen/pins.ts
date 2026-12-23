// The words and rules of Your EQs to compare (EW-L24 to L35) that need no page: names, counts, colours, twins.

import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";

/** An EQ to compare as Rust keeps it. */
export interface Kept {
  key: string;
  name: string;
  note: string;
  filters: readonly EqFilter[];
  /** its tick "Graph" */
  shown: boolean;
  /** its colour's place in COLOURS */
  color: number;
  /** "graphic": its filters are the bands of a graphic EQ */
  engine?: string;
}

/** Their colours on the graph and beside their names, in turn. (the previews' c4 is a second green: the third EQ has a
 * colour of its own) */
export const COLOURS = ["var(--g-c3)", "var(--g-c5)", "var(--g-c6)", "var(--g-eq)"] as const;
export const colourOf = ({ color }: Kept): string => COLOURS[color % COLOURS.length];

export const PASTE_HINT = "Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)";

export const skipped = (name: string, left: readonly string[]): string =>
  `Skipped unsupported items in “${name}” (only peaking and shelf filters are supported): ${left.join(" · ")}`;

/** "1 filter", "6 filters"; of a graphic EQ "1 band", "10 bands". */
export function countWords(n: number, engine?: string | null): string {
  return `${n} ${engine === "graphic" ? "band" : "filter"}${n === 1 ? "" : "s"}`;
}

export const NAME_MOST = 80;
/** A name as Rust records it: one space for each group, none at its ends, 80 characters at most (a symbol of two
 * code units is one). */
export const recorded = (text: string): string =>
  [...text.trim().replace(/\s+/g, " ")].slice(0, NAME_MOST).join("").trimEnd();

/** The filters an EQ to compare is heard with: switched on, with a frequency and a Q. */
export const heard = (filters: readonly Partial<EqFilter>[]): EqFilter[] =>
  filters
    .filter((f) => f.enabled !== false && f.freq && f.q)
    .map((f) => ({ type: f.type || "PK", freq: f.freq!, gain: f.gain ?? 0, q: f.q!, enabled: true }));

/** One text for the same filters, in any order. */
export const signature = (filters: readonly EqFilter[]): string =>
  filters
    .filter((f) => f.enabled !== false)
    .map((f) => [f.type, f.freq, f.gain, f.q].join(" "))
    .sort()
    .join("\n");
/** The same filters, in any order. */
export const twin = (list: readonly Kept[], filters: readonly EqFilter[]): boolean =>
  list.some((p) => signature(p.filters) === signature(filters));

/** The first colour that none of the list has. */
export function newColour(list: readonly Kept[]): number {
  const used = new Set(list.map((p) => p.color % COLOURS.length));
  const free = COLOURS.findIndex((_, i) => !used.has(i));
  return free < 0 ? list.length : free;
}

export const newKey = (): string => crypto.randomUUID().slice(0, 8);

/** Each EQ's name over the graph, where a ✕ tells only the name: the second of two with one name is "Mine (2)". */
export function graphNames(list: readonly Kept[]): string[] {
  const used = new Set<string>();
  const own = new Set(list.map((p) => p.name));
  return list.map(({ name }) => {
    let mine = name;
    for (let n = 2; used.has(mine) || (n > 2 && own.has(mine)); n++) mine = `${name} (${n})`;
    used.add(mine);
    return mine;
  });
}

/** A path's file name, and it without its ending. */
export const fileName = (path: string): string => path.split(/[\\/]/).at(-1) ?? path;
export const baseName = (name: string): string => name.replace(/(?<=[^.])\.[^.]*$/, "");
