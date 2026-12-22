// Manual's Start from: an EQ's sources, then each device's profile, and the words about each.

import type { ProfileRow } from "../../../lib/api/types/ProfileRow.gen";
import type { EqText } from "../../../lib/api/types/EqText.gen";
import { sortItems } from "../../../lib/ui";

const SOURCES: readonly [key: string, words: string, note: string][] = [
  ["empty", "An empty EQ", "Double-click the graph or click Add filter to add bands"],
  ["copy", "A copy of the selected EQ", "Edits a copy of the current result; the original stays unchanged"],
  ["file", "An EQ file", "Click Import an EQ file for an Equalizer APO, AutoEq, REW, or Peace file"],
  ["paste", "Pasted filters", "Paste Equalizer APO, REW, or line-by-line filters in the Filters box and click Start"],
];
const PROFILE = "profile:";
/** The one row in the profiles' place while there is none. */
export const NO_PROFILE = PROFILE;

export const NO_PROFILES = "No device profiles yet. Add one in Devices first, then select it here.";
export const NO_EQ = "No EQ in results yet. Calculate one first or start from a different item.";
export const PASTE_FIRST = "Paste filters in the Filters box first";
export const PASTE_HINT = "Paste Equalizer APO lines, REW filters, or “frequency gain Q” (one per line)";
export const EDITS_SHOWN =
  "Can't start an empty EQ: the EQ shown has edits. Use Add filter in Your result, or Undo all first.";
export const EDITS_FIRST = "The EQ shown has edits. Click Start to replace it.";

/** The profile a source is, or null. */
export const profileOf = (source: string): string | null =>
  source.startsWith(PROFILE) && source !== NO_PROFILE ? source.slice(PROFILE.length) : null;

export function sourceChoices(profiles: readonly ProfileRow[]): { key: string; words: string }[] {
  const own = SOURCES.map(([value, text]) => ({ value, text }));
  // (Rust's "–": no device has it)
  const rows = profiles.map(({ id, name, used_by }) => ({
    value: PROFILE + id,
    text: `Profile: ${name}${used_by && used_by !== "–" ? `  ·  ${used_by}` : ""}`,
  }));
  if (!rows.length) rows.push({ value: NO_PROFILE, text: "A device's profile (none)" });
  return sortItems([...own, ...rows], own.length).map(({ value, text }) => ({ key: value, words: text }));
}

export function sourceNote(source: string): string {
  if (source === NO_PROFILE) return NO_PROFILES;
  if (profileOf(source)) return "Edit a device profile's filters, then click Use on device › Update to save back to it";
  return SOURCES.find(([key]) => key === source)?.[2] ?? "";
}

/** Why a file, a text or a profile gives no EQ here. */
export function noFilters({ left_out }: EqText): string {
  const why = left_out.length
    ? `No editable filters found (${left_out.join(" · ")}).`
    : [
        "No filters found. Supported formats:",
        "• Equalizer APO lines (Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1)",
        "• Room EQ Wizard filters",
        "• Peace presets",
        "• One filter per line: frequency, gain, Q",
      ].join("\n");
  return `${why}\n\nOnly peaking and shelf filters are supported here.`;
}

export const skipped = (name: string, left: readonly string[]): string =>
  `Skipped unsupported items in “${name}” (only peaking and shelf filters are supported): ${left.join(" · ")}`;

export const loaded = (name: string, n: number): string =>
  n === 1
    ? `Loaded “${name}” (1 filter) and calculated pre-amp for it`
    : `Loaded “${name}” (${n} filters) and calculated pre-amp for them`;

/** A path's file name, and it without its ending. */
export const fileName = (path: string): string => path.split(/[\\/]/).at(-1) ?? path;
export const baseName = (name: string): string => name.replace(/(?<=[^.])\.[^.]*$/, "");
