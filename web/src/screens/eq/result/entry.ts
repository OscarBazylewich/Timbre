// The EQ shown as History keeps it (eq_page_history.py's entry_now): its key says its run and its filters, so the same
// EQ saved again is the same entry.

import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { Numbers } from "../../../lib/api/types/Numbers.gen";
import type { MakeEq } from "../layout/eq.svelte";
import { runLine, type Look } from "./words";

/** A number as 1.7.17 wrote it in the text that the key is made of: "90.0", "1e-05". */
function pythonFloat(v: number): string {
  const size = Math.abs(v);
  if (size >= 1e-4 && size < 1e16) return Number.isInteger(v) ? `${v}.0` : String(v);
  if (!v) return "0.0";
  const [digits, power] = v.toExponential().split("e");
  return `${digits}e${power[0]}${power.slice(1).padStart(2, "0")}`;
}

/** A short fingerprint of filters: the same in any order. */
export async function fingerprint(filters: readonly EqFilter[]): Promise<string> {
  const rows = filters.map((f) => {
    const numbers = [f.freq, f.gain, f.q].map(pythonFloat).join(", ");
    return `["${f.type}", ${numbers}, ${f.enabled !== false}]`;
  });
  const text = `[${rows
    .sort()
    .map((row) => JSON.stringify(row))
    .join(", ")}]`;
  const hash = new Uint8Array(await crypto.subtle.digest("SHA-1", new TextEncoder().encode(text)));
  return [...hash.slice(0, 4)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** The filters that a file and History take: each has a frequency and a Q. */
export const usable = (filters: readonly EqFilter[]): EqFilter[] => filters.filter((f) => f.freq && f.q);

/** The entry of an EQ on the page, as the page is at the call: its numbers may come later. session: this session's
 * name, in the key of an EQ made in it. */
export async function entryOf(
  eq: Pick<MakeEq, "curves" | "inputs" | "settings" | "setting">,
  look: Look,
  filters: readonly EqFilter[],
  answer: Numbers | Promise<Numbers>,
  { session, saved }: { session: string; saved: boolean },
): Promise<Record<string, unknown>> {
  const { curves, inputs, settings } = eq;
  const [rigConvert, band] = [eq.setting("rig_convert.enabled"), eq.setting("scoring.band_hz")];
  const { run, result, edited, layouts } = look;
  const kept = usable(filters);
  const base = run.history || `${session}-${run.n}-${result.id}`;
  const { filters: _filters, start: _start, ...about } = result;
  const numbers = await answer;
  return {
    key: `${base}-${await fingerprint(kept)}`,
    base,
    saved,
    device: run.device || curves?.name,
    target: run.target_name || curves?.target_name,
    target_file: run.target_file || inputs.active_target,
    meas_files: run.meas_files ?? inputs.measurements.filter((m) => m.included).map((m) => m.name),
    adjust: settings.target_adjust,
    mode: run.mode,
    label: runLine(run, result, layouts) + (edited ? " (edited)" : ""),
    result: about,
    filters: kept,
    rms: numbers.rms,
    preamp: numbers.preamp_raw,
    n_filters: numbers.n,
    rig_convert: rigConvert,
    band,
  };
}
