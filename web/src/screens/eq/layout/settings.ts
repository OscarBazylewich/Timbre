// Make an EQ's settings (settings.json's nested object, as Rust gives it) by their dotted paths: "scoring.band_hz".
// Never changed in place: what was sent to Rust or kept for Undo stays as it was.

export type Settings = Readonly<Record<string, unknown>>;

const isObject = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v);

export function valueAt(settings: Settings, path: string): unknown {
  let at: unknown = settings;
  for (const key of path.split(".")) at = isObject(at) ? at[key] : undefined;
  return at;
}

export function withValue(settings: Settings, path: string, value: unknown): Settings {
  const [key, ...rest] = path.split(".");
  if (!rest.length) return { ...settings, [key]: value };
  const inner = settings[key];
  return { ...settings, [key]: withValue(isObject(inner) ? inner : {}, rest.join("."), value) };
}

/** The settings whose change needs the curves worked out again (eq_settings.py). */
const CURVES = ["target_adjust.", "site.", "scoring.band_hz", "files.", "rig_convert."];
export const needsCurves = (path: string): boolean => CURVES.some((start) => `${path}.`.startsWith(start));

/** The files in use: "files" of the settings. */
export interface FileChoice {
  active_target?: string;
  excluded?: readonly string[];
}
export const filesOf = (settings: Settings): FileChoice => (isObject(settings.files) ? settings.files : {});

/** Python's f"{v:+g}" for the few decimals an adjustment has, with a real minus sign. */
const signed = (v: number): string => (v < 0 ? "−" : "+") + Math.abs(Number(v.toPrecision(6)));

const ADJUSTMENTS: readonly [key: string, words: string][] = [
  ["bass_gain", "bass"],
  ["halftilt_gain", "half-tilt"],
  ["ear_gain", "ear gain"],
  ["treble_gain", "treble"],
  ["air_gain", "air"],
];

/** Under the Target row, what Adjust changed: "Adjusted: tilt −1 dB/oct, bass +4 dB"; nothing when it changed
 * nothing. */
export function adjustedWords(settings: Settings): string {
  const a = isObject(settings.target_adjust) ? settings.target_adjust : {};
  const at = (key: string) => (typeof a[key] === "number" ? a[key] : 0);
  const parts = at("tilt") ? [`tilt ${signed(at("tilt"))} dB/oct`] : [];
  for (const [key, words] of ADJUSTMENTS) if (at(key)) parts.push(`${words} ${signed(at(key))} dB`);
  return parts.length ? `Adjusted: ${parts.join(", ")}` : "";
}
