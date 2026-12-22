// A settings box's path can name one place of a list ("scoring.band_hz.1"), which eq.setting and eq.set don't: read
// and changed here, a list always replaced whole.

import { valueAt, type Settings } from "../layout/settings";

const PLACE = /^(.+)\.(\d+)$/;

export function read(settings: Settings, path: string): unknown {
  const place = PLACE.exec(path);
  if (!place) return valueAt(settings, path);
  const list = valueAt(settings, place[1]);
  return Array.isArray(list) ? list[Number(place[2])] : undefined;
}

/** The changes for eq.set of these values by box: { "scoring.band_hz.1": 8000 } is { "scoring.band_hz": [20, 8000] }. */
export function changesOf(settings: Settings, values: Readonly<Record<string, unknown>>): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const [path, value] of Object.entries(values)) {
    const place = PLACE.exec(path);
    if (!place) {
      out[path] = value;
      continue;
    }
    const was = out[place[1]] ?? valueAt(settings, place[1]);
    const list = Array.isArray(was) ? [...was] : [];
    list[Number(place[2])] = value;
    out[place[1]] = list;
  }
  return out;
}

/** Are two values of a setting the same (a number, a word, a tick, a list of numbers)? */
export function same(a: unknown, b: unknown): boolean {
  if (Array.isArray(a) && Array.isArray(b)) return a.length === b.length && a.every((v, i) => same(v, b[i]));
  return a === b;
}
