// Colour maths for the theme's tests: the token sheet read as the engine reads it (hex, rgb() with its alpha,
// transparent, color-mix() in OKLab, var()), colours laid over what is under them, WCAG's contrast, and the
// dataviz skill's palette checks (tests\helpers\palette.py, ported line for line).

export interface Rgba {
  r: number;
  g: number;
  b: number;
  a: number;
}

export type Tokens = Record<string, string>;

// ---------------------------------------------------------------- the token sheet

function declarations(block: string): Tokens {
  const out: Tokens = {};
  for (const m of block.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)) out[m[1]] = m[2].trim();
  return out;
}

/** The `:root { … }` block that follows `after` in the sheet (the first one with after = ""). */
function rootBlock(css: string, after: string): Tokens {
  const from = after ? css.indexOf(after) : 0;
  if (from < 0) throw new Error(`no block after ${after}`);
  const start = css.indexOf(":root", from);
  const open = css.indexOf("{", start);
  const close = css.indexOf("}", open);
  return declarations(css.slice(open + 1, close));
}

/** The tokens of each look: light, dark (light's with dark's over them; darkOwn: the dark block alone) and Windows'
 * contrast themes. */
export function looks(sheet: string): { light: Tokens; dark: Tokens; darkOwn: Tokens; forced: Tokens } {
  const css = sheet.replace(/\/\*[\s\S]*?\*\//g, "");
  const light = rootBlock(css, "");
  const darkOwn = rootBlock(css, "@media (prefers-color-scheme: dark)");
  const forced = rootBlock(css, "@media (forced-colors: active)");
  return { light, dark: { ...light, ...darkOwn }, darkOwn, forced };
}

// ---------------------------------------------------------------- colours

const lin = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const unlin = (c: number) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);
const clamp = (x: number) => Math.min(1, Math.max(0, x));

function oklabLin(r: number, g: number, b: number): [number, number, number] {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function fromOklab(L: number, A: number, B: number): [number, number, number] {
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ];
}

export function oklab(c: Rgba): [number, number, number] {
  return oklabLin(lin(c.r), lin(c.g), lin(c.b));
}

/** The arguments of a function's call at the start of `s` ("color-mix(a, b)" → ["a", "b"]), split at top-level
 * commas. */
function args(s: string): string[] {
  const open = s.indexOf("(");
  const out: string[] = [];
  let depth = 0;
  let from = open + 1;
  for (let i = open + 1; i < s.length; i++) {
    if (s[i] === "(") depth++;
    else if (s[i] === ")") {
      if (depth === 0) {
        out.push(s.slice(from, i).trim());
        return out;
      }
      depth--;
    } else if (s[i] === "," && depth === 0) {
      out.push(s.slice(from, i).trim());
      from = i + 1;
    }
  }
  throw new Error(`unclosed ${s}`);
}

/** A CSS colour of the token sheet as the engine reads it; var() looked up in `tokens`. */
export function parse(value: string, tokens: Tokens = {}, depth = 0): Rgba {
  const v = value.trim();
  if (depth > 20) throw new Error(`var() loop at ${v}`);
  if (v === "transparent") return { r: 0, g: 0, b: 0, a: 0 };
  const ref = /^var\((--[\w-]+)\)$/.exec(v);
  if (ref) {
    if (!(ref[1] in tokens)) throw new Error(`no token ${ref[1]}`);
    return parse(tokens[ref[1]], tokens, depth + 1);
  }
  const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(v);
  if (hex) {
    const h = hex[1].length === 3 ? [...hex[1]].map((c) => c + c).join("") : hex[1];
    return { r: parseInt(h.slice(0, 2), 16) / 255, g: parseInt(h.slice(2, 4), 16) / 255, b: parseInt(h.slice(4, 6), 16) / 255, a: 1 };
  }
  if (/^rgba?\(/.test(v)) {
    const inner = v.slice(v.indexOf("(") + 1, v.lastIndexOf(")"));
    const [rgb, alpha] = inner.includes("/") ? inner.split("/") : [inner, undefined];
    const parts = rgb.split(/[\s,]+/).filter(Boolean).map(Number);
    const more = inner.includes("/") ? undefined : parts[3];
    const a = alpha !== undefined ? Number(alpha.trim()) : more !== undefined ? more : 1;
    return { r: parts[0] / 255, g: parts[1] / 255, b: parts[2] / 255, a };
  }
  if (v.startsWith("color-mix(")) {
    const [space, first, second] = args(v);
    if (space !== "in oklab") throw new Error(`a mix in ${space}`);
    const split = (s: string): [string, number | null] => {
      const m = /^(.*?)\s+([\d.]+)%$/.exec(s);
      return m ? [m[1], Number(m[2]) / 100] : [s, null];
    };
    const [ca, pa] = split(first);
    const [cb, pb] = split(second);
    const p = pa ?? (pb !== null ? 1 - pb : 0.5);
    return mix(parse(ca, tokens, depth + 1), parse(cb, tokens, depth + 1), p);
  }
  throw new Error(`a colour this maths doesn't read: ${v}`);
}

/** color-mix(in oklab, a p, b 1-p): mixed in OKLab with premultiplied alpha, as CSS Color 5 says. */
export function mix(a: Rgba, b: Rgba, p: number): Rgba {
  const alpha = a.a * p + b.a * (1 - p);
  if (alpha === 0) return { r: 0, g: 0, b: 0, a: 0 };
  const la = oklab(a);
  const lb = oklab(b);
  const m = [0, 1, 2].map((i) => (la[i] * a.a * p + lb[i] * b.a * (1 - p)) / alpha) as [number, number, number];
  const [r, g, bl] = fromOklab(...m);
  return { r: clamp(unlin(r)), g: clamp(unlin(g)), b: clamp(unlin(bl)), a: alpha };
}

/** `fg` laid over `bg` (opaque), as it is drawn. */
export function over(fg: Rgba, bg: Rgba): Rgba {
  return { r: fg.r * fg.a + bg.r * (1 - fg.a), g: fg.g * fg.a + bg.g * (1 - fg.a), b: fg.b * fg.a + bg.b * (1 - fg.a), a: 1 };
}

export function hex(c: Rgba): string {
  return `#${[c.r, c.g, c.b].map((x) => Math.round(clamp(x) * 255).toString(16).padStart(2, "0")).join("")}`;
}

export function luminance(c: Rgba): number {
  return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b);
}

/** WCAG's contrast ratio of two opaque colours (1 to 21). */
export function contrast(a: Rgba, b: Rgba): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

// ---------------------------------------------------------------- the dataviz checks (tests\helpers\palette.py)

const BAND = { light: [0.43, 0.77], dark: [0.48, 0.67] } as const;
const CHROMA_FLOOR = 0.1;
const CVD_TARGET = 8;
const CVD_FLOOR = 6;
const NORMAL_FLOOR = 15;
const CONTRAST_MIN = 3;
const MACHADO = {
  protan: [
    [0.152286, 1.052583, -0.204868],
    [0.114503, 0.786281, 0.099216],
    [-0.003882, -0.048116, 1.051998],
  ],
  deutan: [
    [0.367322, 0.860646, -0.227968],
    [0.280085, 0.672501, 0.047413],
    [-0.01182, 0.04294, 0.968881],
  ],
} as const;

export function oklch(c: Rgba): [number, number] {
  const [L, a, b] = oklab(c);
  return [L, Math.hypot(a, b)];
}

function simulate(c: Rgba, kind: keyof typeof MACHADO): [number, number, number] {
  const rgb = [lin(c.r), lin(c.g), lin(c.b)];
  return MACHADO[kind].map((m) => clamp(m[0] * rgb[0] + m[1] * rgb[1] + m[2] * rgb[2])) as [number, number, number];
}

/** OKLab distance × 100, under a simulated colour-blindness (kind) or normal sight. */
export function deltaE(a: Rgba, b: Rgba, kind?: keyof typeof MACHADO): number {
  const pa = kind ? oklabLin(...simulate(a, kind)) : oklab(a);
  const pb = kind ? oklabLin(...simulate(b, kind)) : oklab(b);
  return 100 * Math.hypot(pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]);
}

export type Report = [check: string, state: "PASS" | "WARN" | "FAIL", detail: string][];

/** [ok, report] as the skill's validator says: lightness band, chroma floor, colour-blind and normal-sight
 * separation of the pairs (next to each other, or all), contrast with the background (3:1, else a WARN). */
export function checkPalette(colours: string[], mode: "light" | "dark", surface: string, pairs: "adjacent" | "all"): [boolean, Report] {
  const cs = colours.map((c) => parse(c));
  const bg = parse(surface);
  const [lo, hi] = BAND[mode];
  const report: Report = [];
  let ok = true;
  const off = colours.filter((_, i) => oklch(cs[i])[0] < lo || oklch(cs[i])[0] > hi);
  ok &&= !off.length;
  report.push(["lightness band", off.length ? "FAIL" : "PASS", off.join(" ")]);
  const grey = colours.filter((_, i) => oklch(cs[i])[1] < CHROMA_FLOOR);
  ok &&= !grey.length;
  report.push(["chroma floor", grey.length ? "FAIL" : "PASS", grey.join(" ")]);
  const n = cs.length;
  const list: [number, number][] = [];
  for (let i = 0; i < n; i++) for (let j = i + 1; j < n; j++) if (pairs === "all" || j === i + 1) list.push([i, j]);
  let worst = 99;
  for (const kind of ["protan", "deutan"] as const) for (const [i, j] of list) worst = Math.min(worst, deltaE(cs[i], cs[j], kind));
  const cvd = worst >= CVD_TARGET ? "PASS" : worst >= CVD_FLOOR ? "WARN" : "FAIL";
  ok &&= cvd !== "FAIL";
  report.push(["colour-blind separation", cvd, worst.toFixed(1)]);
  let normal = 99;
  for (const [i, j] of list) normal = Math.min(normal, deltaE(cs[i], cs[j]));
  ok &&= normal >= NORMAL_FLOOR;
  report.push(["normal-sight separation", normal >= NORMAL_FLOOR ? "PASS" : "FAIL", normal.toFixed(1)]);
  const low = colours.filter((_, i) => contrast(cs[i], bg) < CONTRAST_MIN);
  report.push(["contrast with the background", low.length ? "WARN" : "PASS", low.join(" ")]);
  return [ok, report];
}
