// Pictures of Listen's bar and Your EQs to compare in light, dark and a contrast theme:
//   node tests/eq-listen/pictures.mjs <folder> <part of a picture's name, for those only>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures/eq");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/eq-listen/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = { width: 1400, height: 900 };
const USUAL = { width: 1200, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };
const click = (guide) => (page) => page.locator(`[data-guide='${guide}']`).click();
const over = (guide) => async (page) => {
  await page.locator(`[data-guide='${guide}']`).hover();
  await page.waitForTimeout(700);
};
const paste = async (page) => {
  await click("compare-add-paste")(page);
  await page.locator("[data-guide='listen-paste-name']").fill("Crinacle's EQ");
  await page
    .locator("[data-guide='listen-paste-filters']")
    .fill("Preamp: -5.3 dB\nFilter 1: ON LSC Fc 105 Hz Gain 5.5 dB Q 0.70\nFilter 2: ON PK Fc 3150 Hz Gain -2.4 dB Q 1.41");
};
const badTone = async (page) => {
  await page.locator("[data-guide='listen-tone-from']").fill("abc");
  await over("listen-tone-from")(page);
};
const rows = (pins) => ({ pins, result: true });
const SHOTS = [
  ["bar", DEMO, {}],
  ["bar-usual", USUAL, {}, over("listen-version:sel")],
  ["bar-alone", USUAL, { eq: false }],
  ["bar-playing", USUAL, { playing: true, pins: 2, source: "pink" }],
  ["bar-sounds", USUAL, {}, click("listen-sound")],
  ["bar-device-eq", USUAL, { device: true }],
  ["tone", USUAL, { source: "tone", playing: true }],
  ["tone-wrong", USUAL, { source: "tone" }, badTone],
  ["sweep", USUAL, { source: "sweep", playing: true }],
  ["file", USUAL, { source: "file" }],
  ["file-read", USUAL, { source: "file", file: "My favourite song.flac (214 s, loops)", playing: true }],
  ["blind", USUAL, { blind: 0, pins: 2 }],
  ["blind-picked", USUAL, { blind: 1, pins: 2 }],
  ["blind-rounds", USUAL, { blind: 3, pins: 2 }],
  ["compare-0", USUAL, rows(0)],
  ["compare-1", DEMO, rows(1)],
  ["compare-9", DEMO, { ...rows(9), chosen: "b" }],
  ["compare-9-usual", USUAL, rows(9)],
  ["paste", USUAL, rows(1), paste],
  ["smallest", SMALLEST, { pins: 1 }],
  ["smallest-tone", SMALLEST, { pins: 2, source: "tone", device: true }],
  ["smallest-blind", SMALLEST, { pins: 9, blind: 1 }],
  ["smallest-compare", SMALLEST, rows(2)],
  ["smallest-paste", SMALLEST, rows(1), paste],
  ["laptop-150", LAPTOP_150, { pins: 2, result: true }],
  ["laptop-175", LAPTOP_175, { pins: 2, source: "tone", result: true }],
];

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, viewport, state, act] of SHOTS) {
      if (!name.includes(wanted)) continue;
      const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      page.on("console", (m) => m.type() === "error" && console.error(name, m.text()));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate((s) => window.show(s), state);
      if (act) await act(page);
      await page.waitForTimeout(250);
      const path = `${out}\\listen-${name}-${look}.png`;
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
