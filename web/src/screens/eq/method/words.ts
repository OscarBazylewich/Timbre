// The words of EQ method: numbers, limits and lists as its boxes show them (rust\eqset\src\forms.rs has the same rules
// for what is typed), and Settings' short lines.

import type { AppRow } from "../../../lib/api/types/AppRow.gen";
import type { LayoutRow } from "../../../lib/api/types/LayoutRow.gen";
import type { Words } from "../../../lib/ui";
import type { BoxKind } from "../../../lib/forms";
import { read } from "./paths";
import type { Settings } from "../layout/settings";

/** A number with at most 6 digits, never with an exponent. */
export function numberText(v: unknown): string {
  if (typeof v !== "number" || !Number.isFinite(v)) return "";
  const n = Number(v.toPrecision(6));
  return Math.abs(n) < 1e-6 ? "0" : n.toLocaleString("en-US", { useGrouping: false, maximumFractionDigits: 10 });
}

/** A list as its box shows it: "4-10" for 3 or more whole numbers in a row, else "4, 6, 8". */
export function listText(list: readonly unknown[], whole: boolean): string {
  const inRow = whole && list.length >= 3 && list.every((v, i) => typeof v === "number" && v === Number(list[0]) + i);
  return inRow ? `${numberText(list[0])}-${numberText(list.at(-1))}` : list.map(numberText).join(", ");
}

export function boxText(kind: BoxKind, value: unknown): string {
  if (kind === "num") return numberText(value);
  return Array.isArray(value) ? listText(value, kind === "intlist") : "";
}

interface Limit {
  min: number;
  max: number;
  unit?: string;
  list?: boolean;
}
const isLimit = (v: unknown): v is Limit => typeof v === "object" && v !== null && "min" in v && "max" in v;

/** A box's limits in its tooltip, "" for a box with none. */
export function allowed(limits: Readonly<Record<string, unknown>>, path: string): string {
  const limit = limits[path];
  if (!isLimit(limit)) return "";
  const each = limit.list ? "each value " : "";
  return `Allowed: ${each}${numberText(limit.min)} to ${numberText(limit.max)}${limit.unit ? ` ${limit.unit}` : ""}`;
}

const hz = (v: unknown): string =>
  typeof v === "number" && v >= 1000 ? `${numberText(v / 1000)} kHz` : `${numberText(v)} Hz`;

/** Settings' line while it is closed. */
export const fitRange = (settings: Settings): string =>
  `Fit range ${hz(read(settings, "scoring.band_hz.0"))}–${hz(read(settings, "scoring.band_hz.1"))}`;

/** Fit's note for a graphic EQ, whose bands stay where they are. */
export const fixedNote = ({ key, name }: LayoutRow): string =>
  `${name}: Best fit adjusts band gains only. Edit ${key === "bands" ? "bands, range and step" : "range and step"} under Limits.`;

export function andList(words: readonly string[]): string {
  if (words.length < 3) return words.join(" and ");
  return `${words.slice(0, -1).join(", ")}, and ${words.at(-1)}`;
}

/** The file types as the message names them that says which of them Your EQ app unticked. */
export const FORMAT_NAMES: Readonly<Record<string, string>> = {
  apo: "Equalizer APO / squig.link (.txt)",
  graphic: "GraphicEQ for Wavelet (.txt)",
  poweramp: "Poweramp (.json)",
  uapp: "USB Audio Player PRO (.xml)",
  soundsource: "SoundSource (.txt)",
  voicemeeter: "Voicemeeter (.xml)",
  rockbox: "Rockbox (.cfg)",
  convolution: "impulse response (.wav)",
};

const APPROX = ". Band shapes for this app aren't published, so the actual EQ may differ slightly from the preview";

/** Behind the ⓘ after Your EQ app: the app's limits in a line, and where they are from. */
export function appNote(app: AppRow | undefined): Words {
  if (!app) return "";
  const words = (app.note || app.summary) + (app.approx ? APPROX : "");
  return app.source ? [`${words} `, { link: app.source, text: "Source" }] : words;
}
