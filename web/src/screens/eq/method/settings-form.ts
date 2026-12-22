// Settings' boxes (eq_settings.py): which show for the way and the app in use, which values are custom, and what
// Revert to defaults sets back. Your EQ app sets the layout, and the rows follow it.
//
// The automatic settings fill some boxes for your files ("default"); a value of your own stays through new files
// ("custom ↺") and is in the settings' auto.manual. A "from" box that they don't fill beside a "to" box that they do
// has the same tag, by its default value.

import type { AutoResult } from "../../../lib/api/types/AutoResult.gen";
import type { EqState } from "../../../lib/api/types/EqState.gen";
import { isNote, shows, type BoxSpec, type FieldRow, type Section, type Tag } from "../../../lib/forms";
import { valueAt, type Settings } from "../layout/settings";
import { appOf, fileOf, slidersOf } from "./apps";
import { changesOf, read, same } from "./paths";
import { boxText, fixedNote, numberText } from "./words";

/** All that the form shows is made from. */
export interface FormState {
  meta: Pick<EqState, "defaults" | "limits" | "choices" | "auto_paths" | "layouts" | "eq_apps">;
  settings: Settings;
  auto: AutoResult | null;
  /** Manual: only what an EQ made by hand uses */
  hand: boolean;
}
type Changes = Record<string, unknown>;

const SAVED_FILES: readonly [key: string, words: string][] = [
  ["apo", "Equalizer APO / squig.link filters (.txt)"],
  ["graphic", "GraphicEQ for Wavelet (.txt)"],
  ["poweramp", "Poweramp / Poweramp Equalizer preset (.json)"],
  ["uapp", "USB Audio Player PRO parametric EQ preset (.xml)"],
  ["soundsource", "SoundSource headphone EQ, macOS (.txt)"],
  ["voicemeeter", "Voicemeeter bus EQ, Windows (.xml)"],
  ["rockbox", "Rockbox EQ preset, music devices (.cfg)"],
  ["convolution", "Convolution impulse response (.wav)"],
];

const num = (path: string): BoxSpec => ({ path, kind: "num", steps: true });
const list = (path: string, placeholder?: string): BoxSpec => ({ path, kind: "numlist", placeholder });

export function sectionsOf({ meta, settings, hand }: FormState): Section[] {
  const choice = (path: string): BoxSpec => ({
    path,
    kind: "choice",
    choices: (meta.choices[path] ?? []).map((value) => ({ value, text: numberText(value) })),
  });
  const layout = meta.layouts.find((l) => l.key === valueAt(settings, "best_fit.layout"));
  const best = !hand;
  const fixed = best && !!layout?.fixed;
  const free = best && !layout?.fixed;
  const bands = fixed && layout?.key === "bands";
  const pick: BoxSpec = {
    path: "scoring.pick",
    kind: "choice",
    choices: [
      { value: "audible", text: "Fewest filters for the same sound" },
      { value: "lowest", text: "Lowest error" },
    ],
  };
  const counts: BoxSpec = { path: "best_fit.filter_counts", kind: "intlist", placeholder: "e.g. 1-10" };
  const freqs = list("best_fit.bands.freqs", "e.g. 31, 62, 125, 250…");
  return [
    {
      title: "Fit",
      rows: [
        { label: "Fit range (Hz)", boxes: [num("scoring.band_hz.0"), num("scoring.band_hz.1")] },
        { label: "Best result", boxes: [pick], show: best },
        {
          label: "Same sound below (dB)",
          boxes: [num("scoring.ear_db")],
          show: best && valueAt(settings, "scoring.pick") === "audible",
        },
        { label: "Filter counts to try", boxes: [counts], show: free },
        {
          label: "Shelf",
          boxes: [{ path: "best_fit.low_shelf", kind: "check", text: "Low shelf" }],
          show: free && (layout?.shelves ?? true),
        },
        { note: layout?.fixed ? fixedNote(layout) : "", show: fixed },
      ],
    },
    {
      title: "Limits",
      rows: [
        { label: "Band frequencies (Hz)", boxes: [freqs], show: bands },
        { label: "Q of each band", boxes: [num("best_fit.bands.q")], show: bands },
        {
          label: "Sliders from (dB)",
          boxes: [num("best_fit.bands.gain_min"), num("best_fit.bands.gain_max")],
          show: fixed,
        },
        { label: "Slider step (dB)", boxes: [choice("best_fit.bands.step")], show: fixed },
        { label: "Filters from (Hz)", boxes: [num("best_fit.freq_range.0"), num("best_fit.freq_range.1")], show: free },
        { label: "Gain from (dB)", boxes: [num("best_fit.gain_min"), list("best_fit.gain_max")], show: free },
        { label: "Q from", boxes: [num("best_fit.q_min"), list("best_fit.q_max")], show: free },
      ],
    },
    {
      title: "Saved files",
      rows: SAVED_FILES.map(([key, text], i) => ({
        label: "",
        boxes: [{ path: `export.${key}`, kind: "check", text }],
        endsRow: i === SAVED_FILES.length - 1,
      })),
    },
    {
      title: "Computer",
      rows: [
        { label: "Sample rate", boxes: [choice("site.sample_rate")], show: best },
        { label: "CPU cores (0 = all but 1)", boxes: [num("performance.cores")], show: best },
      ],
    },
  ];
}

const rowsOf = (sections: readonly Section[]): FieldRow[] =>
  sections.flatMap((s) => s.rows).filter((r): r is FieldRow => !isNote(r));

/** What each box shows: the text of one that is typed in, the value of a tick box or a drop-down. */
export function shownIn(sections: readonly Section[], settings: Settings) {
  const texts: Record<string, string> = {};
  const values: Changes = {};
  for (const { path, kind } of rowsOf(sections).flatMap((r) => r.boxes)) {
    const value = read(settings, path);
    if (kind === "check" || kind === "choice") values[path] = value;
    else texts[path] = boxText(kind, value);
  }
  return { texts, values };
}

const autoPaths = ({ meta }: FormState): string[] => [...new Set(Object.values(meta.auto_paths).flat())];
const isOn = ({ settings }: FormState) => valueAt(settings, "auto.enabled") === true;
const manualOf = ({ settings }: FormState) => (valueAt(settings, "auto.manual") as string[] | undefined) ?? [];
const isDefault = ({ settings, meta }: FormState, path: string) =>
  same(read(settings, path), read(meta.defaults, path));
const defaults = ({ meta }: FormState, paths: readonly string[]): Changes =>
  Object.fromEntries(paths.map((p) => [p, read(meta.defaults, p)]));

/** The "from" boxes that the automatic settings don't fill, of a range whose "to" they do. */
function plainFroms(form: FormState): string[] {
  const auto = autoPaths(form);
  return rowsOf(sectionsOf(form)).flatMap(({ boxes: [from, to] }) =>
    to && !auto.includes(from.path) && auto.includes(to.path) ? [from.path] : [],
  );
}
const changedFroms = (form: FormState) => plainFroms(form).filter((p) => !isDefault(form, p));

export function tagsOf(form: FormState): Record<string, Tag> {
  if (!isOn(form)) return {};
  const mine = [...manualOf(form), ...changedFroms(form)];
  return Object.fromEntries(
    [...autoPaths(form), ...plainFroms(form)].map((p) => [p, mine.includes(p) ? "yours" : "auto"]),
  );
}

/** The boxes that show, and those of every row. */
function boxesOf(form: FormState): { shown: Set<string>; all: Set<string> } {
  const rows = rowsOf(sectionsOf(form));
  const paths = (some: FieldRow[]) => new Set(some.flatMap((r) => r.boxes.map((b) => b.path)));
  return { shown: paths(rows.filter((r) => shows(r))), all: paths(rows) };
}

/** The changed settings of the boxes that show and never have a tag, each with its default: Your EQ app's where it
 * gives one. */
function changedPlain(form: FormState): Changes {
  const { meta, settings } = form;
  const app = appOf(meta, settings);
  const plain = defaults(form, ["best_fit.bands.freqs", "best_fit.bands.q", "site.sample_rate", "performance.cores"]);
  for (const [key, value] of Object.entries(slidersOf(meta, app))) plain[`best_fit.bands.${key}`] = value;
  for (const [key] of SAVED_FILES) {
    plain[`export.${key}`] = app ? key === fileOf(app) : valueAt(meta.defaults, `export.${key}`) === true;
  }
  const { shown } = boxesOf(form);
  return Object.fromEntries(Object.entries(plain).filter(([p, v]) => shown.has(p) && !same(read(settings, p), v)));
}

/** Is there something for Revert to defaults to set back? A custom value whose box is hidden isn't counted, but on
 * Automatic one that has no box at all is: nothing else could set it back. */
export function canRevert(form: FormState): boolean {
  const { shown, all } = boxesOf(form);
  const auto = autoPaths(form);
  const custom = isOn(form)
    ? manualOf(form).some((p) => auto.includes(p) && (shown.has(p) || (!form.hand && !all.has(p))))
    : auto.some((p) => shown.has(p) && !isDefault(form, p));
  return custom || Object.keys(changedPlain(form)).length > 0 || changedFroms(form).some((p) => shown.has(p));
}

/** What a value set in a box changes; null when it is the one there. */
export function setBox(form: FormState, path: string, value: unknown): Changes | null {
  const { meta, settings, auto } = form;
  if (same(read(settings, path), value)) return null;
  const changes = changesOf(settings, { [path]: value });
  if (autoPaths(form).includes(path)) {
    const others = manualOf(form).filter((p) => p !== path);
    const given = auto && path in auto.values ? auto.values[path] : read(meta.defaults, path);
    changes["auto.manual"] = same(value, given) ? others : [...others, path];
  }
  return changes;
}

/** What "custom ↺" of a box changes; the automatic settings fill it after that. */
export function makeAuto(form: FormState, path: string): Changes {
  const back = changedFroms(form).filter((p) => p === path);
  return {
    ...changesOf(form.settings, defaults(form, back)),
    "auto.manual": manualOf(form).filter((p) => p !== path),
  };
}

/** What Revert to defaults changes; the automatic settings fill theirs after that. */
export function revertAll(form: FormState): Changes {
  const given = isOn(form) && form.auto ? form.auto.values : {};
  const back = [...autoPaths(form).filter((p) => !(p in given)), ...changedFroms(form)];
  return {
    ...changesOf(form.settings, { ...changedPlain(form), ...defaults(form, back) }),
    "auto.manual": [],
  };
}
