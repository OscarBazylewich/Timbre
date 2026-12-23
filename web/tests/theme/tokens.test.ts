// The theme's colours (src\theme\tokens.css), read as the engine reads them: text keeps 4.5:1 on what it sits on,
// the graph's colours are told apart (the dataviz checks) and are never the accent, Windows' contrast themes take
// Windows' own colours, light and dark follow Windows, and the page carries its font with its licence.
// (tests\layout\theme.test.ts checks that Edge draws these same colours.)
//
// Ported from tests\ui\test_theme.py. One check is renamed because a decision changed what it checks (T12: Lavender
// only, Windows' accent no longer followed):
//   "theme: text keeps 4.5:1 on what it sits on (the window, cards, boxes, menus, chosen rows, the accent, warnings),
//    light and dark, whatever Windows' accent colour (blue, yellow, red, green, purple, grey)"
// is now the first check below.

import { expect, test } from "vitest";
import tokensCss from "../../src/theme/tokens.css?raw";
import baseCss from "../../src/theme/base.css?raw";
import controlsCss from "../../src/theme/controls.css?raw";
import { COLOURS } from "../../src/screens/eq/listen/pins";
import ofl from "../../src/theme/fonts/OFL.txt?raw";
import { checkPalette, contrast, deltaE, hex, looks, over, parse, type Rgba, type Tokens } from "./colour";

const sheet = looks(tokensCss);
const LOOKS = { light: sheet.light, dark: sheet.dark } as const;

/** What words sit on in each look, each laid over what is under it. */
function surfaces(t: Tokens): Record<string, Rgba> {
  const c = (name: string) => parse(`var(--${name})`, t);
  const bg = c("bg");
  const menu = over(c("menu"), bg);
  return {
    "the window": bg,
    "a card": over(c("card"), bg),
    "a box": over(c("field"), bg),
    "a box pointed at": over(c("field-hover"), bg),
    "a quiet fill": over(c("subtle"), bg),
    "a row pointed at": over(c("subtle-hover"), bg),
    "a chosen row": over(c("tint"), bg),
    "a chosen segment": over(c("field-hover"), over(c("subtle"), bg)),
    "a menu": menu,
    "a menu's row pointed at": over(c("subtle-hover"), menu),
    "a box in a menu": over(c("field"), menu),
    "the accent": over(c("accent"), bg),
    "the accent pointed at": over(c("accent-hover"), bg),
    "a warning": over(c("warn-bg"), bg),
    "a pill": over(c("pill"), bg),
  };
}

/** Each kind of words and what they sit on (controls.css: where each colour of words is used). */
const TEXT_ON: [string, string[]][] = [
  [
    "ink",
    [
      "the window",
      "a card",
      "a box",
      "a box pointed at",
      "a quiet fill",
      "a row pointed at",
      "a chosen row",
      "a chosen segment",
      "a menu",
      "a menu's row pointed at",
      "a box in a menu",
      "a warning",
    ],
  ],
  ["ink2", ["the window", "a box", "a box pointed at", "a quiet fill", "a chosen row", "a menu", "a menu's row pointed at", "a box in a menu"]],
  ["muted", ["the window", "a card", "a box", "a quiet fill"]],
  ["on-accent", ["the accent", "the accent pointed at"]],
  ["accent-text", ["the window", "a chosen row", "a menu", "a menu's row pointed at"]],
  ["warn", ["the window", "a warning"]],
  ["err", ["the window"]],
  ["good", ["the window", "a pill"]],
  ["danger", ["the window", "a box", "a box pointed at", "a menu", "a menu's row pointed at"]],
];

test(
    "theme: text keeps 4.5:1 on what it sits on (the window, cards, boxes, menus, chosen rows, the accent, " +
      "warnings), light and dark, with the demos' Lavender accent (Windows' own accent no longer followed: T12)",
    () => {
      const low: string[] = [];
      let pairs = 0;
      for (const [look, t] of Object.entries(LOOKS)) {
        const on = surfaces(t);
        for (const [text, places] of TEXT_ON) {
          for (const place of places) {
            const ratio = contrast(parse(`var(--${text})`, t), on[place]);
            pairs += 1;
            if (ratio < 4.5) low.push(`${look}: ${text} on ${place} ${ratio.toFixed(2)}`);
          }
        }
      }
      expect(low).toEqual([]);
      expect(pairs).toBe(2 * TEXT_ON.reduce((n, [, places]) => n + places.length, 0));
    },
);

test(
    "graph: its colours told apart as the dataviz checks say: measurement, with the EQ and the EQ by any two " +
      "(colour-blind eyes too, and 3:1 on the card), the extra curves next to each other, the first three EQs to " +
      "compare by any two, the dashed target 3:1; light and dark",
    () => {
      const found: Record<string, unknown> = {};
      for (const [look, t] of Object.entries(LOOKS)) {
        const g = (name: string) => hex(parse(`var(--g-${name})`, t));
        const drawn = (colour: string) => hex(parse(colour, t));
        const card = hex(over(parse("var(--card)", t), parse("var(--bg)", t)));
        const [mainOk, main] = checkPalette([g("meas"), g("with"), g("eq")], look as "light" | "dark", card, "all");
        const [extraOk, extra] = checkPalette([g("c3"), g("c5"), g("c4"), g("eq")], look as "light" | "dark", card, "adjacent");
        const [keptOk, kept] = checkPalette(COLOURS.map(drawn), look as "light" | "dark", card, "adjacent");
        const [firstOk, first] = checkPalette(COLOURS.slice(0, 3).map(drawn), look as "light" | "dark", card, "all");
        const target = contrast(parse(g("tgt")), parse(card));
        found[look] = {
          main: mainOk && main.every(([, state]) => state === "PASS"),
          extra: extraOk,
          kept: keptOk && firstOk,
          target: target >= 3,
          report: [...main, ...extra, ...kept, ...first].filter(([, state]) => state !== "PASS"),
        };
      }
      expect(found).toEqual({
        light: { main: true, extra: true, kept: true, target: true, report: [] },
        dark: { main: true, extra: true, kept: true, target: true, report: [] },
      });
    },
);

test("graph: the first three EQs to compare told apart from the measurement and from “With the EQ” in dark, for colour-blind eyes too but for the green one beside the measurement; no pair nearer than listed here", () => {
    // (the limits of the dataviz checks above. No order of the graph's colours passes them all: each green is near the
    // measurement for colour-blind eyes. In dark the second EQ to compare was 4.5 from “With the EQ”)
    const [NORMAL, COLOUR_BLIND] = [15, 8];
    const near = (look: "light" | "dark") => {
      const c = (value: string) => parse(value, LOOKS[look]);
      return COLOURS.slice(0, 3).flatMap((colour, i) =>
        ["meas", "with"].flatMap((name) => {
          const [a, b] = [c(colour), c(`var(--g-${name})`)];
          const [normal, blind] = [deltaE(a, b), Math.min(deltaE(a, b, "protan"), deltaE(a, b, "deutan"))];
          const pair = `${i + 1} and ${name}`;
          return [
            ...(normal < NORMAL ? [`${pair}: ${normal.toFixed(1)}`] : []),
            ...(blind < COLOUR_BLIND ? [`${pair}, colour-blind: ${blind.toFixed(1)}`] : []),
          ];
        }),
      );
    };
    expect({ light: near("light"), dark: near("dark") }).toEqual({
      light: ["1 and meas: 15.0", "1 and meas, colour-blind: 1.8", "2 and with: 13.0", "3 and with: 13.1"],
      dark: ["1 and meas, colour-blind: 3.1"],
    });
});

test("graph: its colours are its own (Lavender's graph set and the app's extra curves), never the accent's; light and dark", () => {
    for (const t of Object.values(LOOKS)) {
      const graph = Object.keys(t).filter((k) => k.startsWith("--g-"));
      expect(graph).toEqual(expect.arrayContaining(["--g-meas", "--g-tgt", "--g-with", "--g-eq", "--g-c3", "--g-c5", "--g-c4", "--g-c6", "--g-pin1", "--g-pin4"]));
      const accent = hex(parse("var(--accent)", t));
      for (const k of graph) {
        expect(t[k]).not.toMatch(/--accent|--tint/);
        expect(hex(parse(t[k], t))).not.toBe(accent);
      }
    }
});

const SYSTEM = new Set([
    "Canvas",
    "CanvasText",
    "Highlight",
    "HighlightText",
    "LinkText",
    "GrayText",
    "Field",
    "FieldText",
    "ButtonFace",
    "ButtonText",
    "none",
]);

test("theme: in Windows' contrast themes every colour of the page is Windows' own (window, text, highlight, link, gray text, a box), none of the look's", () => {
    const light = sheet.light;
    const colours = Object.keys(light).filter((k) => !k.startsWith("--g-") && /^(#|rgb|color-mix|transparent)/.test(light[k]));
    const missing = colours.filter((k) => !(k in sheet.forced) && !/^var\(/.test(light[k]));
    const own = Object.entries(sheet.forced).filter(([, v]) => !SYSTEM.has(v));
    expect({ missing, own }).toEqual({ missing: [], own: [] });
    expect(colours.length).toBeGreaterThan(30);
});

test("theme: light and dark follow Windows' app mode (the engine's prefers-color-scheme), with no switch of the page's own", () => {
    const css = [tokensCss, baseCss, controlsCss].join("\n").replace(/\/\*[\s\S]*?\*\//g, "");
    expect(css).toContain("@media (prefers-color-scheme: dark)");
    expect(css).not.toMatch(/html\.dark|\.dark\s*\{|\[data-theme|\[data-palette/);
    // (the dark look sets its own window, words, menus, accent and graph colours; it names no colour light lacks)
    const own = Object.keys(sheet.darkOwn);
    for (const name of ["--bg", "--menu", "--ink", "--ink2", "--muted", "--accent", "--on-accent", "--accent-text", "--g-meas", "--g-with", "--g-eq"]) {
      expect(own).toContain(name);
    }
    expect(own.filter((k) => !(k in sheet.light))).toEqual([]);
});

test("theme: the page carries its font, Poppins (regular, medium, semibold), with its licence, the SIL Open Font License", () => {
    const fonts = Object.keys(import.meta.glob("../../src/theme/fonts/*.woff2"));
    const faces = [...baseCss.matchAll(/font-family: Poppins; font-weight: (\d+);[^}]*url\("\.\/fonts\/([\w-]+\.woff2)"\)/g)];
    expect(faces.map((m) => [m[1], m[2]])).toEqual([
      ["400", "Poppins-Regular.woff2"],
      ["500", "Poppins-Medium.woff2"],
      ["600", "Poppins-SemiBold.woff2"],
    ]);
    expect(fonts.map((f) => f.split("/").pop()).sort()).toEqual(["Poppins-Medium.woff2", "Poppins-Regular.woff2", "Poppins-SemiBold.woff2"]);
    expect(ofl).toContain("Copyright 2020 The Poppins Project Authors (https://github.com/itfoundry/Poppins)");
    expect(ofl).toContain("SIL OPEN FONT LICENSE Version 1.1");
    expect(tokensCss).toMatch(/--font: Poppins, "Segoe UI", sans-serif;/);
});
