// Your result's words (eq_page_result.py, eq_page_history.py, eq_page_parts.py): its title, lines, lists and messages.

import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { LayoutRow } from "../../../lib/api/types/LayoutRow.gen";
import { dayOf } from "../layout/history";
import { stem } from "../layout/files";
import { modeName, type Result, type Run } from "../method/runs.svelte";
import { FORMAT_NAMES, numberText } from "../method/words";

/** A number with so many decimals; one exactly in the middle goes to the even digit, as in 1.7.17's texts and files. */
export function fixed(v: number, places: number): string {
  const halves = Math.abs(v) * 2 ** (places + 1);
  if (Number.isInteger(halves) && halves % 2 === 1) {
    const under = Math.floor(Math.abs(v) * 10 ** places);
    return ((Math.sign(v) * (under + (under % 2))) / 10 ** places).toFixed(places);
  }
  return v.toFixed(places);
}

/** The pre-amp as it is saved: rounded down to 0.1 dB. */
export function preampText(raw: number): string {
  const down = Math.floor(raw * 10 + 1e-9) / 10;
  return (down === 0 ? 0 : down).toFixed(1);
}

const plural = (n: number, word: string): string => `${n} ${word}${n === 1 ? "" : "s"}`;
/** "6 filters"; a graphic EQ's are bands. */
export const countWords = (n: number, engine?: unknown): string => plural(n, engine === "graphic" ? "band" : "filter");

/** Sentences joined with one space: one with no period at its end gets it when another comes after it. */
export function sentences(parts: readonly string[]): string {
  const said = parts.filter(Boolean);
  return said.map((p, i) => (i === said.length - 1 || /[.!?]$/.test(p) ? p : `${p}.`)).join(" ");
}

// ---------------------------------------------------------------- the title and its lines

export interface Look {
  run: Run;
  result: Result;
  edited: boolean;
  layouts: readonly LayoutRow[];
}

/** other: madeForOther's, for a calculated EQ: what it was made for isn't what is in use any more. (That an EQ is the
 * app's pick is in Number of filters below it, not here too.) */
export function titleOf({ run, result, edited }: Look, other = ""): string {
  if (other && run.mode !== "manual") return `Made for another ${other}. Click Calculate.`;
  const tag = run.mode !== "manual" && result.id !== run.pick && result.id === run.best ? "lowest error" : "";
  return [modeName(run.mode), tag, edited ? "edited" : ""].filter(Boolean).join("  ·  ");
}

const num = (v: unknown): number => (typeof v === "number" ? v : 0);
/** (an EQ kept by an older version can lack a number: its line is made all the same) */
const shown = (v: unknown): string => numberText(v) || "?";

/** What a result is, in a line. */
export function runLine(run: Run, r: Result, layouts: readonly LayoutRow[]): string {
  const layout = layouts.find((l) => l.key === r.layout);
  if (run.mode === "manual") return `${run.source || "your filters"} · ${countWords(r.n_filters)}`;
  if (r.engine === "graphic") {
    const range = `${shown(r.gain_min)} to ${shown(r.gain_max)} dB (${shown(r.step)} dB steps)`;
    return `${layout?.name ?? "Graphic EQ"}: ${r.n_filters} bands, ${range}`;
  }
  if (run.mode !== "best_fit") {
    const rows = `${shown(r.rows)} row${r.rows === 1 ? "" : "s"}`;
    const gains = `${shown(r.gain_min)} to ${shown(r.gain_max)} dB`;
    return `${rows} · ${shown(r.freq_low)}–${shown(r.freq_high)} Hz · ${gains} · Q ${shown(r.q_min)}–${shown(r.q_max)}`;
  }
  const parts = [`${countWords(r.n_filters)}, Q ≤ ${shown(r.q_max)}, gain ≤ +${shown(r.gain_max)} dB`];
  if (layout && layout.key !== "any") parts.unshift(layout.name);
  const yours = num(r.yours);
  if (yours) {
    const mine = r.keep ? `your ${yours}` : `your ${yours} (adjusted)`;
    parts.unshift(r.rows ? `${mine} + ${Math.max(0, r.n_filters - yours)} added` : r.keep ? `only your ${yours}` : mine);
  }
  return parts.join(" · ");
}

/** The gray line: where the EQ is from, what it is, and what it was made for. */
export function lineOf(run: Run, r: Result, layouts: readonly LayoutRow[]): string {
  const manual = run.mode === "manual";
  const from = run.history ? `History (${run.when})` : manual ? "" : `#${run.n}`;
  const both = run.device && run.target_name;
  const forWhat = !manual || both ? `${run.device} → ${run.target_name}` : "";
  return [from, runLine(run, r, layouts), forWhat].filter(Boolean).join(" · ");
}

const hz = (v: unknown): string => (num(v) >= 1000 ? `${fixed(num(v) / 1000, 1)} kHz` : num(v) ? `${fixed(num(v), 0)} Hz` : "");
export const limitOf = (run: Run): number => run.ear_db || 0.25;
const isNumber = (v: unknown): v is number => typeof v === "number";

/** How a result sounds next to the target. `asked`: it is as asked for, so it goes without saying (the title's
 * tooltip has it). */
export function pickNote(run: Run, r: Result): { words: string; asked: boolean } {
  const ear = r.ear;
  const say = (words: string, asked = false) => ({ words, asked });
  if (!isNumber(ear) || !run.pick_case) return say("");
  const things = r.engine === "graphic" ? "bands" : "filters";
  const limit = limitOf(run);
  if (r.id !== run.pick) {
    const where = r.ear_at && ear > limit ? ` · Peak deviation near ${hz(r.ear_at)}` : "";
    return say(`Within ${fixed(ear, 2)} dB of target${where}`);
  }
  if (run.pick_case === "target") {
    const within = `within ${fixed(ear, 2)} dB (limit: ${numberText(limit)} dB)`;
    return say(`Audibly matches target: ${within}, using the fewest ${things} needed`, true);
  }
  const best = run.results.filter((x) => isNumber(x.ear)).reduce((a, b) => (num(b.ear) < num(a.ear) ? b : a), r);
  const where = hz(best.ear_at);
  const fewer = best.id === r.id ? "" : ` (fewer ${things})`;
  return say(`Couldn't match target: closest is ${fixed(num(best.ear), 2)} dB off${where && ` near ${where}`}${fewer}`);
}

export const NO_FILTERS = "No filters yet. Double-click the EQ graph or click Add filter.";

/** The line under the title: how the EQ sounds with its filters as they are now. ear: how far from the target they
 * are now (null: no curves). */
export function noteOf(
  { run, result, edited }: Look,
  filters: readonly EqFilter[],
  ear: number | null,
  other = "",
): { words: string; asked: boolean } {
  if (run.mode === "manual") {
    const near = ear === null ? "" : `Within ${fixed(ear, 2)} dB of target`;
    return { words: [filters.length ? "" : NO_FILTERS, near].filter(Boolean).join(" "), asked: false };
  }
  // (how near it was is about the target that it was made for)
  if (!edited) return other ? { words: "", asked: false } : pickNote(run, result);
  if (!run.pick_case || ear === null) return { words: "", asked: false };
  return { words: `Edited: within ${fixed(ear, 2)} dB of target (limit: ${numberText(limitOf(run))} dB)`, asked: false };
}

// ---------------------------------------------------------------- the lists

/** "#3", or "From History (Monday 14:05)", and its way, "edited", error, measurement and target. The error is of the
 * result that the run shows (the lowest of its results is of an EQ that you don't have), and it is left out when it is
 * `old`: of the EQ before its edits, or on another target. */
export function runRow(run: Run, edited = false, old = edited): string {
  const its = run.results.find((r) => r.id === (run.selected ?? run.pick));
  const errors = old ? [] : (its ? [its] : run.results).map((r) => r.rms).filter(isNumber);
  const parts = [run.history ? `From History (${run.when})` : `#${run.n}`, modeName(run.mode)];
  if (edited) parts.push("edited");
  if (errors.length) parts.push(`${fixed(Math.min(...errors), 2)} dB`);
  if (run.device && run.target_name) parts.push(`${run.device} → ${run.target_name}`);
  return parts.join("  ·  ");
}

export const runName = (run: Run): string => `${run.history ? "From History" : `#${run.n}`} · ${modeName(run.mode)}`;

/** Number of filters: each count's best result (the app's pick for its own count, the one shown for its own). For an EQ
 * made for something else (`other`) only the counts: the errors and the pick are about what it was made for. */
export function counts(run: Run, selected: number, other = ""): { key: string; words: string }[] {
  const by = new Map<number, Result>();
  for (const r of run.mode === "manual" ? [] : run.results) {
    const had = by.get(r.n_filters);
    const better = had && had.id !== run.pick && (r.rms ?? Infinity) < (had.rms ?? Infinity);
    if (!had || r.id === run.pick || better) by.set(r.n_filters, r);
  }
  const now = run.results.find((r) => r.id === selected);
  if (now && by.size) by.set(now.n_filters, now);
  return [...by.values()]
    .sort((a, b) => a.n_filters - b.n_filters)
    .map((r) => {
      const how = `  ·  ${isNumber(r.rms) ? fixed(r.rms, 2) : "–"} dB${r.id === run.pick ? "  ✓ recommended" : ""}`;
      return { key: String(r.id), words: countWords(r.n_filters, r.engine) + (other ? "" : how) };
    });
}

// ---------------------------------------------------------------- saving

/** The file name that the app gives an EQ. n: its switched-on filters. */
export function autoName({ run, result, edited }: Look, n: number): string {
  if (run.mode === "manual") {
    const what = run.device && run.target_name ? `${run.device} to ${run.target_name}` : run.source_name || "New EQ";
    return `${what} - manual, ${countWords(n)}`;
  }
  const name = `${run.device || "EQ"} to ${run.target_name || "target"} - ${countWords(n, result.engine)}`;
  return edited ? `${name}, edited` : name;
}

export const NO_FORMAT = "No output format selected. Choose your EQ app, or enable a format in Settings › Saved files.";

/** What Save filters writes: the ticked formats' names. */
export function willSave(formats: Readonly<Record<string, unknown>>): string {
  const on = Object.keys(FORMAT_NAMES).filter((f) => formats[f]);
  return on.length ? `Will save: ${on.map((f) => FORMAT_NAMES[f]).join(", ")}` : NO_FORMAT;
}

/** (short, so that it soon leaves Use on device, which it covers: the name is in File name above) */
export const savedLine = (notes: readonly string[]): string => sentences(["Saved to Saved EQs", ...notes]);

/** A name as a profile's, which has 80 letters at most. A longer one is cut before its last " - ": the end
 * ("- 14 filters, edited") tells automatic names apart. */
export function profileName(name: string): string {
  const [letters, at] = [[...name], name.lastIndexOf(" - ")];
  if (letters.length <= 80) return name;
  const end = at < 0 ? [] : [...name.slice(at)];
  if (!end.length || end.length > 40) return letters.slice(0, 80).join("");
  return `${letters.slice(0, 79 - end.length).join("").trimEnd()}…${end.join("")}`;
}

// ---------------------------------------------------------------- History

/** A time of History: "Monday 14:05", "3 December 2025 09:30". */
export function whenOf(when: number, now?: Date): string {
  const time = new Date(when * 1000);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${dayOf(when, now)} ${two(time.getHours())}:${two(time.getMinutes())}`;
}

/** What an entry was made with that isn't in the app any more. */
export function missing(files: boolean, target: boolean): string {
  if (files) return "Original target";
  return target ? "Original measurement files" : "Original measurement files and target";
}

export const fitRangeChanged = (then: readonly number[], now: readonly number[]): string =>
  `Fit range changed from ${then.map(numberText).join("–")} Hz to ${now.map(numberText).join("–")} Hz, so the displayed error differs from History`;

export const FROM_HISTORY = "Loaded from History";

/** Is the EQ shown for another "measurement" or "target" than the ones in use? ("": no. Its line then shows under the
 * title. Nor with nothing in use.) */
export function madeForOther(run: Run, device: string | undefined, target: string): "measurement" | "target" | "" {
  if (!run.device || !run.target_name || device === undefined) return "";
  if (run.device !== device) return "measurement";
  return (run.target_file ? run.target_file !== target : run.target_name !== stem(target)) ? "target" : "";
}
