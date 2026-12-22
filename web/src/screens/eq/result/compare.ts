// Keep to compare (listen.py's add): the EQ shown into the list of its measurement's EQs to compare.

import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import { usable } from "./entry";

/** The colours of the EQs to compare on the graph, in turn (Listen's list has them). */
const COLOURS = 4;

export const NO_DEVICE = "Select a measurement first. Comparison lists are stored per IEM or headphone.";

export type Kept = Record<string, unknown>;

/** What two EQs are compared by: their switched-on filters, in any order. */
const heard = (filters: readonly EqFilter[]): string =>
  filters
    .filter((f) => f.enabled !== false)
    .map((f) => [f.type, f.freq, f.gain, f.q].join(" "))
    .sort()
    .join("\n");

const first = (text: string, letters: number): string => [...text].slice(0, letters).join("");

/** The list with this EQ in it, or why it can't have it (`there`: it has it already). */
export function added(
  list: readonly Kept[],
  max: number,
  { name, note, filters, engine }: { name: string; note: string; filters: readonly EqFilter[]; engine?: unknown },
): { eqs: Kept[] } | { why: string; there?: true } {
  const on = usable(filters).filter((f) => f.enabled !== false);
  if (!on.length) return { why: "This EQ has no filters to compare" };
  if (list.some((p) => heard(p.filters as EqFilter[]) === heard(on))) return { why: "Already in EQs to compare", there: true };
  if (list.length >= max) return { why: `EQs to compare is full (max ${max}). Remove one first.` };
  const used = new Set(list.map((p, i) => Number(p.color ?? i) % COLOURS));
  const free = [...Array(COLOURS).keys()].find((i) => !used.has(i));
  const eq: Kept = {
    key: crypto.randomUUID().slice(0, 8),
    name: first(name, 80),
    filters: on,
    note,
    shown: true,
    color: free ?? list.length,
  };
  if (engine === "graphic") eq.engine = "graphic";
  return { eqs: [...list, eq] };
}
