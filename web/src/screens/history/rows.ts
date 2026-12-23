// What History's window says of an entry (history_window.py's _row and keep_to_compare). An entry of an older version
// can lack a part, which Rust gives empty, or as 0 (rust\store\src\history.rs): its row then goes without it.

import type { EqFilter } from "../../lib/api/types/EqFilter.gen";
import { dayOf, type HistoryEntry } from "../eq/layout/history";
import { countWords, heard } from "../eq/listen/pins";
import { modeName } from "../eq/method/runs.svelte";
import { fixed, preampText } from "../eq/result/words";

const text = (v: unknown): string => (typeof v === "string" ? v : "");
const number = (v: unknown): number | null => (typeof v === "number" && Number.isFinite(v) ? v : null);

export const keyOf = (e: HistoryEntry): string => text(e.key);
export const deviceOf = (e: HistoryEntry): string => text(e.device);
export const targetOf = (e: HistoryEntry): string => text(e.target);
export const preampOf = (e: HistoryEntry): number => number(e.preamp) ?? 0;
export const filtersOf = (e: HistoryEntry): EqFilter[] => (Array.isArray(e.filters) ? (e.filters as EqFilter[]) : []);
export const engineOf = (e: HistoryEntry): string | null =>
  text((e.result as Record<string, unknown> | null | undefined)?.engine) || null;

const whenOf = (e: HistoryEntry): number => number(e.when) ?? 0;
export const dayOfEntry = (e: HistoryEntry, now?: Date): string => dayOf(whenOf(e), now);
export const timeOf = (e: HistoryEntry): string =>
  new Date(whenOf(e) * 1000).toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });

/** "IEM → target". */
export const nameOf = (e: HistoryEntry): string => `${deviceOf(e)} → ${targetOf(e)}`;
/** After it: how the entry came in, and whether its filters were changed by hand. */
export const marksOf = (e: HistoryEntry): string[] => [
  ...(e.saved ? ["saved/copied"] : []),
  ...(text(e.label).endsWith("(edited)") ? ["edited"] : []),
];

const count = (e: HistoryEntry): string => countWords(number(e.n_filters) || heard(filtersOf(e)).length, engineOf(e));
const errorOf = (e: HistoryEntry): string | null => {
  const rms = number(e.rms);
  return rms === null ? null : `error ${fixed(rms, 2)} dB`;
};

/** The parts of a row's second line, each kept on one line. */
export const partsOf = (e: HistoryEntry): string[] =>
  [timeOf(e), modeName(text(e.mode)), count(e), errorOf(e) ?? "error –", `pre-amp ${preampText(preampOf(e))} dB`].filter(Boolean);

/** Do all the words typed stand in the entry's IEM, target, method or label? */
export function matches(e: HistoryEntry, typed: string): boolean {
  const whole = [deviceOf(e), targetOf(e), modeName(text(e.mode)), text(e.label)].join(" ").toLowerCase();
  return typed
    .toLowerCase()
    .split(/\s+/)
    .every((word) => whole.includes(word));
}

/** An entry as an EQ to compare on `device`'s list: its name, and the note under it. An EQ of another IEM begins with
 * that IEM, so that a name cut in Listen and on the graph still tells it. */
export const keptName = (e: HistoryEntry, device: string): string => {
  const other = deviceOf(e) === device ? "" : deviceOf(e);
  return `${other || modeName(text(e.mode)) || "EQ"}, ${count(e)} (${dayOfEntry(e)} ${timeOf(e)})`;
};
export const keptNote = (e: HistoryEntry, device: string): string =>
  deviceOf(e) === device ? ["from History", errorOf(e)].filter(Boolean).join(" · ") : `made for ${deviceOf(e)}`;
