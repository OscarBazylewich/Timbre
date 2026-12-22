// All results' grid and table (all_results.py): what each cell says, and the order of the rows.

import type { Result, Run } from "../eq/method/runs.svelte";
import { numberText } from "../eq/method/words";
import { fixed, limitOf, preampText } from "../eq/result/words";

/** A result without its filters: the rest of what the calculation said of it is under its own names. */
export interface About extends Pick<Result, "id" | "n_filters" | "rms" | "max_boost"> {
  [more: string]: unknown;
}
/** What the window is given of the run. */
export type Given = Pick<Run, "mode" | "pick" | "ear_db"> & {
  run: number;
  results: readonly About[];
  /** the result on Your result, by its id */
  shown: number;
};

/** The table's rows at most: the lowest errors. */
export const MOST_ROWS = 500;

const number = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : null);
/** Lowest first, and what isn't there last. */
const byNumber = (a: number | null, b: number | null): number =>
  a === b ? 0 : a === null ? 1 : b === null ? -1 : a - b;
const errorOf = (r: About): number => number(r.rms) ?? Infinity;
const plural = (n: number, word: string): string => `${n} ${word}${n === 1 ? "" : "s"}`;

/** Every result a graphic EQ's: one for each band count, each with its own Q (a grid would fill only its diagonal). */
export const isGraphic = (g: Given): boolean => g.results.every((r) => r.engine === "graphic");
const isSite = (g: Given): boolean => g.mode.startsWith("site");

// ---------------------------------------------------------------- the grid

export interface Cell {
  id: number;
  error: string;
  about: string;
  /** it sounds the same as the target */
  same: boolean;
}
export interface Grid {
  title: string;
  columns: string[];
  rows: { words: string; cells: (Cell | null)[] }[];
}

/** How many filters Best fit tried for a result: those it added, the shelves it added with them, and yours (Start from
 * your filters, in an EQ of an older History). */
export function tried(r: About): number {
  const added = number(r.rows) ?? 0;
  return added + (added ? Number(!!r.low_shelf) + Number(!!r.high_shelf) : 0) + (number(r.yours) ?? 0);
}

/** The lowest error of each filter count (the website's: its filter rows) and maximum Q; null: this run has no grid. */
export function gridOf(g: Given): Grid | null {
  if (!["site_sweep", "best_fit"].includes(g.mode) || g.results.length < 2 || isGraphic(g)) return null;
  const site = isSite(g);
  const lowest = new Map<string, About>();
  const at = (row: number | null, q: number | null) => `${row} ${q}`;
  for (const r of g.results) {
    const key = at(number(r.rows), number(r.q_max));
    const now = lowest.get(key);
    if (!now || errorOf(r) < errorOf(now)) lowest.set(key, r);
  }
  const all = (of: "rows" | "q_max") => [...new Set(g.results.map((r) => number(r[of])))].sort(byNumber);
  const qs = all("q_max");
  const limit = limitOf(g as unknown as Run);
  const rows = all("rows").map((row) => {
    const results = qs.map((q) => lowest.get(at(row, q)) ?? null);
    const there = results.filter((r) => r !== null);
    // (never fewer than a result there has: the row's words never contradict Your result)
    const most = Math.max(...there.flatMap((r) => [tried(r), r.n_filters]));
    const every = there.every((r) => r.n_filters === most);
    const cells = results.map((r): Cell | null => {
      if (!r) return null;
      const ear = number(r.ear);
      const own = r.n_filters === most ? "" : ` · ${r.n_filters}f`;
      const about = site
        ? `${fixed((number(r.freq_high) ?? 0) / 1000, 0)}k · ${r.n_filters}f`
        : `maximum +${fixed(r.max_boost, 1)}${own}`;
      return { id: r.id, error: errorWords(r, 2), about, same: ear !== null && ear <= limit };
    });
    const words = site ? plural(row ?? 0, "row") : every ? plural(most, "filter") : `up to ${most} filters`;
    return { words, cells };
  });
  return {
    title: `Error by ${site ? "filter rows" : "filter count"} and maximum Q (#${g.run})`,
    columns: qs.map((q) => `Maximum Q ${numberText(q)}`),
    rows,
  };
}

// ---------------------------------------------------------------- the table

export type ColumnKey = "rms" | "n_filters" | "rows" | "range" | "gain" | "q_max" | "max_boost" | "preamp";
export interface Column {
  key: ColumnKey;
  title: string;
  /** a click on its heading sorts by it */
  sorts: boolean;
  /** at the right, as figures */
  num?: boolean;
}
const COLUMNS: readonly Column[] = [
  { key: "rms", title: "Error (dB)", sorts: true },
  { key: "n_filters", title: "Filters", sorts: true },
  { key: "rows", title: "Rows", sorts: true },
  { key: "range", title: "Range", sorts: false },
  { key: "gain", title: "Gain", sorts: false },
  { key: "q_max", title: "Maximum Q", sorts: true },
  { key: "max_boost", title: "Maximum gain", sorts: true, num: true },
  { key: "preamp", title: "Pre-amp", sorts: true, num: true },
];

/** The table's columns: Rows for the website's ways only, no Range for a graphic EQ, whose bands are fixed. */
export const columnsOf = (g: Given): Column[] =>
  COLUMNS.filter((c) => (c.key !== "rows" || isSite(g)) && (c.key !== "range" || !isGraphic(g)));

export interface Sort {
  key: ColumnKey;
  down: boolean;
}
export const LOWEST_FIRST: Sort = { key: "rms", down: false };

/** A click on a heading: by that column, the lowest first; the same one again turns the order round. */
export const sortedBy = (now: Sort, key: ColumnKey): Sort => ({ key, down: now.key === key && !now.down });

/** The results the table lists, the lowest errors, in the order asked for; one without the number is last. */
export function tableOf(g: Given, { key, down }: Sort): About[] {
  const best = [...g.results].sort((a, b) => byNumber(number(a.rms), number(b.rms))).slice(0, MOST_ROWS);
  if (key === "rms" && !down) return best;
  return best.sort((a, b) => {
    const [x, y] = [number(a[key]), number(b[key])];
    return x === null || y === null || !down ? byNumber(x, y) : y - x;
  });
}

function errorWords(r: About, places: number): string {
  const rms = number(r.rms);
  return rms === null ? "–" : fixed(rms, places);
}
const between = (low: unknown, high: unknown, words: string): string =>
  number(low) === null ? "" : `${numberText(low)}${words}${numberText(high)}`;

export function cellOf(r: About, key: ColumnKey): string {
  switch (key) {
    case "rms":
      return errorWords(r, 3);
    case "range":
      return between(r.freq_low, r.freq_high, "–");
    case "gain":
      return between(r.gain_min, r.gain_max, " to ");
    case "rows":
      return number(r.rows) ? String(r.rows) : "";
    case "max_boost":
      return `+${fixed(r.max_boost, 1)}`;
    case "preamp": {
      const preamp = number(r.preamp);
      return preamp === null ? "" : preampText(preamp);
    }
    default:
      return numberText(r[key]);
  }
}
