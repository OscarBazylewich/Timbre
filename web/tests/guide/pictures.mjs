// Pictures of the Guide in light, dark and a contrast theme, for a look:
//   node tests/guide/pictures.mjs <folder> <part of a picture's name, for those only>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. The demos are stopped at one of their lines.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures/guide");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false, hmr: false, watch: null },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/guide/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const USUAL = { width: 1200, height: 760 };
const NARROW = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };
const TRACER = { width: 1300, height: 820 };
const TRACER_SMALL = { width: 860, height: 520 };
const SHOTS = [
  ["two-lit", USUAL, { step: 1 }],
  ["one-lit", USUAL, { step: 2 }],
  ["stand-in", USUAL, { step: 4 }],
  ["graph-lit", USUAL, { step: 5 }],
  ["last", USUAL, { step: 6 }],
  ["steps", USUAL, { step: 2, list: true }],
  ["steps-narrow", NARROW, { step: 2, list: true }],
  ["demo-at", USUAL, { step: 2, line: 1, after: 900 }],
  ["demo-click", USUAL, { step: 2, line: 2, after: 850 }],
  ["demo-type", USUAL, { step: 2, line: 3, after: 1450 }],
  ["demo-drag", USUAL, { step: 2, line: 4, after: 1250 }],
  ["demo-note", USUAL, { step: 2, line: 5, after: 600 }],
  ["demo-key", USUAL, { step: 2, line: 6, after: 400 }],
  ["demo-list", USUAL, { step: 2, line: 8, after: 900 }],
  ["demo-menu", USUAL, { step: 2, line: 8, after: 3000 }],
  ["demo-window", USUAL, { step: 2, line: 9, after: 2600 }],
  ["demo-window-narrow", NARROW, { step: 2, line: 9, after: 2600 }],
  ["demo-curve", USUAL, { step: 2, line: 10, after: 1000 }],
  ["demo-kept-graph-narrow", NARROW, { step: 2, line: 10, after: 1000 }],
  ["demo-narrow", NARROW, { step: 1, line: 2, after: 900 }],
  ["laptop-150", LAPTOP_150, { step: 1, line: 1, after: 900 }],
  ["laptop-175", LAPTOP_175, { step: 1, line: 1, after: 900 }],
  ["markers", USUAL, { step: 1, line: 1 }, "reduce"],
  ["markers-narrow", NARROW, { step: 1, line: 1 }, "reduce"],
  ["tracer", TRACER, { page: "tracer", step: 2, line: 2, after: 1200 }],
  ["tracer-small", TRACER_SMALL, { page: "tracer", step: 3, line: 2, after: 900 }],
];
const CONTRAST = ["two-lit", "steps", "demo-click", "demo-type", "demo-list", "demo-window", "markers"];

const all = [];
for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
  for (const [name, viewport, state, motion = "no-preference"] of SHOTS) {
    if (!`${name}-${look}`.includes(wanted) || (look === "contrast" && !CONTRAST.includes(name))) continue;
    all.push({ name: `${name}-${look}`, state, o: { viewport, colorScheme: scheme, forcedColors: forced, reducedMotion: motion } });
  }
}

async function take({ name, state, o }) {
  const page = await browser.newPage(o);
  page.on("pageerror", (e) => console.error(name, e));
  await page.goto(url);
  await page.waitForSelector("html[data-ready]");
  const wrong = await page.evaluate((s) => window.show(s), state);
  if (wrong) console.error(name, wrong);
  await page.screenshot({ path: `${out}\\new-${name}.png` });
  console.log(name);
  await page.close();
}

try {
  // (the first alone: it has Vite make the page's code)
  await take(all.shift());
  await Promise.all([1, 2, 3, 4, 5, 6].map(async () => {
    while (all.length) await take(all.shift());
  }));
} finally {
  await browser.close();
  await server.close();
}
