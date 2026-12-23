// Make an EQ's Target and Measurement lists and the lines under them (eq_page_files.py's show_inputs).

import type { InputsRigs } from "../../../lib/api/types/InputsRigs.gen";
import { naturalCompare, type SelectItem } from "../../../lib/ui";

export const NO_FILES: InputsRigs = { rigs: {}, targets: [], active_target: "", measurements: [], device: "" };

/** A name without its extension, as Python's os.path.splitext cuts it. */
export function stem(name: string): string {
  const before = name.slice(0, Math.max(0, name.lastIndexOf(".")));
  return /[^.]/.test(before) ? before : name;
}

// (store::inputs's CHANNEL. Rust and Python also take these control characters for spaces; JavaScript doesn't.)
const SPACE = "\\s\\x1c-\\x1f\\x85";
const CHANNEL = new RegExp(`^(.*?)[${SPACE}_-]+(?:\\(|\\[)?(L|R|Left|Right)(?:\\)|\\])?[${SPACE}_-]*(\\d{0,2})$`, "i");
const EDGES = new RegExp(`^[${SPACE}]+|[${SPACE}]+$`, "g");
const trim = (text: string): string => text.replace(EDGES, "");

/** The device a measurement file is of: its name without its channel, its seating and a download's number
 * (store::inputs::device_name for one name: Rust answers the files one by one, the page shows them by device). */
export function deviceOf(file: string): string {
  const name = stem(file);
  const channel = CHANNEL.exec(trim(name))?.[1];
  return trim((channel && trim(channel)) || name).replace(/(\))\s+\d+$/, "$1");
}

export interface Device {
  name: string;
  files: { name: string; included: boolean }[];
}

/** Your measurement files by device, A to Z with numbers as numbers. */
export function devicesOf(inputs: InputsRigs): Device[] {
  const by = new Map<string, Device>();
  for (const file of [...inputs.measurements].sort((a, b) => naturalCompare(a.name, b.name))) {
    const name = deviceOf(file.name);
    const device = by.get(name) ?? { name, files: [] };
    device.files.push(file);
    by.set(name, device);
  }
  return [...by.values()].sort((a, b) => naturalCompare(a.name, b.name));
}

/** The device in use: the first with a ticked file. */
export const deviceInUse = (devices: readonly Device[]): Device | undefined =>
  devices.find((d) => d.files.some((f) => f.included));

export function targetItems(inputs: InputsRigs): SelectItem[] {
  return inputs.targets
    .map((name) => ({ value: name, text: stem(name) }))
    .sort((a, b) => naturalCompare(a.text, b.text));
}

export const deviceItems = (devices: readonly Device[]): SelectItem[] =>
  devices.map((d) => ({ value: d.name, text: `${d.name}  (${d.files.length} file${d.files.length > 1 ? "s" : ""})` }));

/** Under Measurement: "2 files selected · measured on 5128, 711", or "3 files selected from 2 measurements · …" (files
 * of several names added together are averaged, and the list above names only the first); nothing with none ticked. */
export function measuredWords(inputs: InputsRigs, devices: readonly Device[]): string {
  const inUse = devices.filter((d) => d.files.some((f) => f.included));
  const on = inUse.flatMap((d) => d.files.filter((f) => f.included));
  if (!on.length) return "";
  const from = inUse.length > 1 ? ` from ${inUse.length} measurements` : "";
  const rigs = [...new Set(on.map((f) => inputs.rigs[f.name]).filter(Boolean))].sort();
  const measured = rigs.length ? ` · measured on ${rigs.join(", ")}` : "";
  return `${on.length} file${on.length === 1 ? "" : "s"} selected${from}${measured}`;
}

/** The files out of use when only `device`'s are in it ("files.excluded"). */
export function excludedFor(inputs: InputsRigs, device: string): string[] {
  return inputs.measurements.map((m) => m.name).filter((name) => deviceOf(name) !== device);
}
