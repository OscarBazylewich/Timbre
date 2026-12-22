// The words of a step from help-data.json: plain, or made of parts that the page fills in (a value by its name in the
// data, a number written as Python wrote it, a choice).

import type { GuidePiece, GuideWords } from "../help/data";

/** A number as Python's format writes it: "g", ".2f", "+.1f", ",". */
function written(v: unknown, format: string | undefined): string {
  if (typeof v !== "number" || !format) return String(v);
  const m = /^([+]?)(,?)(?:\.(\d+))?([fg]?)$/.exec(format);
  if (!m) throw new Error(`The Guide's words have a number format it doesn't know: ${format}`);
  const [, sign, comma, digits, kind] = m;
  let text: string;
  if (kind === "f") text = v.toFixed(Number(digits ?? 6));
  else if (kind === "g") text = String(Number(v.toPrecision(Number(digits ?? 6))));
  else text = String(v);
  if (comma) text = text.replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return sign && v >= 0 ? `+${text}` : text;
}

/** The words whole. `values`: by the code that names each part or choice in the data (a missing one is an error, so
 * that a test finds it); for one of a loop's words, its number. */
export function fill(words: GuideWords, values: Record<string, unknown> = {}): string {
  const value = (code: string): unknown => {
    if (!(code in values)) throw new Error(`The Guide's words need a value for: ${code}`);
    return values[code];
  };
  const one = (p: GuidePiece): string => {
    if (typeof p === "string") return p;
    if ("if" in p) return (value(p.if) ? p.then : p.else).map(one).join("");
    if (p.is && !(p.code in values)) return p.is.map(one).join("");
    const which = value(p.code);
    if (p.each && typeof which === "number") return fill(p.each[which], values);
    return written(which, p.format);
  };
  return typeof words === "string" ? words : words.pieces.map(one).join("");
}
