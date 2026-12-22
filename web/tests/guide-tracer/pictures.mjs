// Pictures of the tracer's Guide, for a look:
//   node tests/guide-tracer/pictures.mjs <folder> <part of a picture's name, for those only>
// Every step in dark, some in light, in a contrast theme and in the tracer's smallest window. Headless Edge (already on
// the PC: no browser is downloaded, no window shows); the page served by Vite on this PC only.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures/guide/tracer");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";

const USUAL = { width: 1300, height: 820 };
const SMALLEST = { width: 860, height: 520 };
const STEPS = [
  ["01-how-to-trace", { step: 1 }],
  ["02-the-image", { step: 2, line: 2, after: 1100 }],
  ["03-default-values", { step: 3 }],
  ["04-check-the-axes", { step: 4, line: 1, after: 900 }],
  ["05-align-with-grid-lines", { step: 5 }],
  ["06-read-labels", { step: 6 }],
  ["07-trace-automatically", { step: 7, line: 1, after: 900 }],
  ["08-more-than-one-curve", { step: 8, line: 1, after: 900 }],
  ["09-trace-manually", { step: 9, line: 2, after: 700 }],
  ["10-correct-the-curve", { step: 10, line: 1, after: 700 }],
  ["11-line-settings", { step: 11, line: 2, after: 700 }],
  ["12-the-graph-shows", { step: 12, line: 1, after: 1700 }],
  ["13-save", { step: 13, line: 2, after: 700 }],
  ["14-the-end", { step: 14 }],
];
const some = (...numbers) => STEPS.filter(([name]) => numbers.includes(Number(name.slice(0, 2))));
const ALSO = ["12-the-graph-shows-target", { step: 12, line: 1, after: 4200 }];
const SHOTS = [
  ...[...STEPS, ALSO].map((s) => [...s, "dark", USUAL]),
  ...some(1, 4, 7, 11, 12).map((s) => [...s, "light", USUAL]),
  ...some(9, 12).map((s) => [...s, "contrast", USUAL]),
  ...some(4, 13).map((s) => [...s, "smallest", SMALLEST]),
  ["13-save", { step: 13 }, "markers", USUAL],
].filter(([name, , look]) => `${name}-${look}`.includes(wanted));

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false, hmr: false, watch: null },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/guide-tracer/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });
let failed = false;

async function take([name, state, look, viewport]) {
  const page = await browser.newPage({
    viewport,
    colorScheme: look === "light" ? "light" : "dark",
    forcedColors: look === "contrast" ? "active" : "none",
    reducedMotion: look === "markers" ? "reduce" : "no-preference",
  });
  const wrong = [];
  page.on("pageerror", (e) => wrong.push(e));
  await page.goto(url);
  await page.waitForSelector("html[data-ready]");
  const errors = await page.evaluate((s) => window.show(s), look === "markers" ? { ...state, line: 1 } : state);
  if (errors) wrong.push(errors);
  await page.screenshot({ path: `${out}\\${name}-${look}.png` });
  if (wrong.length) failed = true;
  console.log(name, look, ...wrong);
  await page.close();
}

try {
  // (the first alone: it has Vite make the page's code)
  await take(SHOTS.shift());
  await Promise.all([1, 2, 3, 4].map(async () => {
    while (SHOTS.length) await take(SHOTS.shift());
  }));
} finally {
  await browser.close();
  await server.close();
}
if (failed) process.exitCode = 1;
