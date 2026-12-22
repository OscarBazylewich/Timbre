// Pictures of Make an EQ's Guide, for a look:
//   node tests/guide-eq/pictures.mjs <folder> <part of a picture's name, for those only>
// Every step in dark, some in light, in a contrast theme and in the smallest window. Headless Edge (already on
// the PC: no browser is downloaded, no window shows); the page served by Vite on this PC only.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures/guide/eq");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";

const USUAL = { width: 1200, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const STEPS = [
  ["01-how-to-make-an-eq", { step: 1, kind: "curves" }],
  ["02-select-a-target", { step: 2, line: 3, after: 1300 }],
  ["03-adjust-the-target", { step: 3, line: 3, after: 1900 }],
  ["04-select-your-iem", { step: 4, line: 3, after: 900 }],
  ["05-many-results", { step: 5, line: 2, after: 1600 }],
  ["06-more-than-one-measurement", { step: 6, line: 3, after: 1000 }],
  ["07-a-different-rig", { step: 7, kind: "changed", line: 2, after: 1700 }],
  ["08-automatic-or-manual", { step: 8, line: 1, after: 1500 }],
  ["09-your-eq-app", { step: 9, line: 4, after: 1000 }],
  ["10-default-values", { step: 10, line: 2, after: 900 }],
  ["11-the-settings-that-the-app-tries", { step: 11, line: 1, after: 900 }],
  ["12-custom-values", { step: 12, line: 1, after: 3300 }],
  ["13-calculate", { step: 13, line: 3, after: 1200 }],
  ["14-or-make-it-manually", { step: 14, line: 6, after: 900 }],
  ["15-check-it-on-the-graph", { step: 15, line: 2, after: 900 }],
  ["16-graph-views", { step: 16, line: 1, after: 2200 }],
  ["17-your-result", { step: 17, kind: "curves" }],
  ["18-edit-the-filters", { step: 18, line: 2, after: 2400 }],
  ["19-edit-on-the-eq-graph", { step: 19, line: 2, after: 1700 }],
  ["20-save-it", { step: 20, line: 5, after: 700 }],
  ["21-listen", { step: 21, line: 4, after: 900 }],
  ["22-your-eqs-to-compare", { step: 22, line: 1, after: 900 }],
  ["23-compare-by-ear", { step: 23, line: 2, after: 2100 }],
  ["24-history", { step: 24, line: 2, after: 1200 }],
  ["25-only-an-image", { step: 25, line: 1, after: 900 }],
  ["26-your-devices", { step: 26, line: 1, after: 900 }],
  ["27-settings", { step: 27, line: 1, after: 900 }],
  ["28-help", { step: 28, line: 1, after: 900 }],
];
const some = (...numbers) => STEPS.filter(([name]) => numbers.includes(Number(name.slice(0, 2))));
const ALSO = [
  ["05-many-results-source", { step: 5, line: 5, after: 1700 }],
  ["09-your-eq-app-list", { step: 9, line: 2, after: 450 }],
  ["13-calculate-graph", { step: 13, line: 4, after: 1900 }],
  ["14-or-make-it-manually-pasted", { step: 14, line: 3, after: 900 }],
  ["17-your-result-yours", { step: 17, line: 4, after: 700 }],
];
const SHOTS = [
  ...[...STEPS, ...ALSO].map((s) => [...s, "dark", USUAL]),
  ...some(1, 2, 5, 12, 15, 17, 19, 20).map((s) => [...s, "light", USUAL]),
  ...some(18, 20).map((s) => [...s, "contrast", USUAL]),
  ...some(4, 14, 19).map((s) => [...s, "smallest", SMALLEST]),
  ["01-how-to-make-an-eq", { step: 1 }, "markers", USUAL],
].filter(([name, , look]) => `${name}-${look}`.includes(wanted));

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false, hmr: false, watch: null },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/guide-eq/pictures.html`;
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
