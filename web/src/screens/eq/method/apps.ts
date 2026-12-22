// Your EQ app: its list, and what one of them sets (its layout, a graphic EQ's sliders, its file type alone).

import type { AppRow } from "../../../lib/api/types/AppRow.gen";
import type { EqState } from "../../../lib/api/types/EqState.gen";
import { sortItems } from "../../../lib/ui";
import { valueAt, type Settings } from "../layout/settings";
import { andList, FORMAT_NAMES } from "./words";

type Meta = Pick<EqState, "defaults" | "limits" | "eq_apps">;

const FORMATS = Object.keys(FORMAT_NAMES);

/** The apps with their platforms, A to Z, under the entries for one that isn't listed. */
export function appChoices(apps: readonly AppRow[]): { key: string; words: string }[] {
  const generic = apps.filter((a) => a.generic);
  const rows = [...generic, ...apps.filter((a) => !a.generic)].map((a) => ({
    value: a.key,
    text: `${a.name}  ·  ${a.generic ? a.spec : a.platforms.join(", ")}`,
  }));
  return sortItems(rows, generic.length).map(({ value, text }) => ({ key: value, words: text }));
}

export function appOf(meta: Meta, settings: Settings): AppRow | undefined {
  return meta.eq_apps.find((a) => a.key === settings.eq_app);
}

/** An app with no file type of its own takes the plain list of filters. */
export const fileOf = (app: AppRow): string => app.file ?? "apo";

/** A graphic EQ app's sliders, within what the settings allow; what it doesn't state is the default. */
export function slidersOf(meta: Meta, app: AppRow | undefined): Record<string, number> {
  const of = (key: string) => valueAt(meta.defaults, `best_fit.bands.${key}`) as number;
  const own = { gain_min: of("gain_min"), gain_max: of("gain_max"), step: of("step") };
  if (app?.kind !== "graphic") return own;
  const limit = (key: string) => meta.limits[`best_fit.bands.${key}`] as { min: number; max: number } | undefined;
  const [low, high] = app.bands_gain ?? [own.gain_min, own.gain_max];
  return {
    gain_min: Math.max(low, limit("gain_min")?.min ?? low),
    gain_max: Math.min(high, limit("gain_max")?.max ?? high),
    step: app.bands_step ?? own.step,
  };
}

/** What choosing `app` changes in the settings, and words for the file types it unticks that you had ticked yourself
 * (not the one of the app before, nor one that is on at the start). */
export function chosen(meta: Meta, settings: Settings, app: AppRow): { changes: Record<string, unknown>; said: string } {
  const before = appOf(meta, settings);
  const changes: Record<string, unknown> = { eq_app: app.key, "best_fit.layout": app.layout };
  if (app.kind === "graphic") {
    for (const [key, value] of Object.entries(slidersOf(meta, app))) changes[`best_fit.bands.${key}`] = value;
  }
  const file = fileOf(app);
  const own = before ? [fileOf(before)] : FORMATS.filter((f) => valueAt(meta.defaults, `export.${f}`) === true);
  const off = FORMATS.filter((f) => valueAt(settings, `export.${f}`) && f !== file && !own.includes(f));
  for (const f of FORMATS) changes[`export.${f}`] = f === file;
  return {
    changes,
    said: off.length ? `Unticked ${andList(off.map((f) => FORMAT_NAMES[f]))} in Settings › Saved files` : "",
  };
}
