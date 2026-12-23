// Pictures of EQ method and of Adjust in light, dark and a contrast theme, for a look:
//   node tests/eq-method/pictures.mjs <part of a picture's name, for those only>
// They go to web\pictures\eq (method-new-*.png) and web\pictures\adjust. Headless Edge (already on the PC: no browser is
// downloaded, no window shows); the page served by Vite on this PC only.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const wanted = process.argv[2] ?? "";
for (const folder of ["eq", "adjust"]) mkdirSync(resolve("pictures", folder), { recursive: true });

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/eq-method/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = { width: 1400, height: 900 };
const OPENS = { width: 1200, height: 760 };
const NARROW = { width: 1040, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };

const at = (page, guide) => page.locator(`[data-guide='${guide}']`);
const settings = async (page) => {
  await at(page, "eq-settings").locator("summary").click();
  await page.evaluate(() => document.querySelector("[data-guide='eq-settings']").scrollIntoView({ block: "start" }));
};
const running = async (page) => {
  await at(page, "calculate").click();
  await at(page, "progress").waitFor();
  await page.evaluate(() => window.studio.progress(14, 36, "14 of 36 EQs", 6));
};
const ended = async (page) => {
  await running(page);
  await page.evaluate(() => window.studio.ends());
  await page.getByRole("tab", { name: "Choose" }).click();
};
const typed = (path, words) => async (page) => {
  await at(page, `box:${path}`).fill(words);
  await page.waitForTimeout(100);
};
const source = (words) => async (page) => {
  await at(page, "hand-source").click();
  await page.getByRole("option", { name: words }).click();
};
const APP = { app: "qudelix_5k" };
const ADJUSTED = { "target_adjust.tilt": -0.5, "target_adjust.bass_gain": 4, "target_adjust.treble_gain": -1.5 };
const SHOTS = [
  ["auto", DEMO, APP],
  ["auto-no-app", NARROW, {}],
  ["auto-narrow", NARROW, APP],
  ["manual", DEMO, { ...APP, hand: true, eq: "manual" }],
  ["manual-narrow", NARROW, { hand: true, eq: "manual" }],
  ["manual-paste", NARROW, { hand: true }, source("Pasted filters")],
  ["manual-file", NARROW, { hand: true }, source("An EQ file")],
  ["manual-sources", NARROW, { hand: true, profiles: true }, (page) => at(page, "hand-source").click()],
  ["manual-settings", NARROW, { hand: true }, settings],
  ["settings", DEMO, APP, settings],
  ["settings-narrow", NARROW, APP, settings],
  ["settings-graphic", DEMO, { app: "other_bands" }, settings],
  ["wrong", NARROW, { ...APP, settings: { "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 } }, async (page) => {
    await settings(page);
    await typed("scoring.band_hz.1", "abc")(page);
  }],
  ["running", DEMO, APP, running],
  ["running-narrow", NARROW, APP, running],
  ["ended", DEMO, APP, ended],
  ["about", NARROW, { app: "fxsound" }, (page) => at(page, "eq-app-about").click()],
  ["apps", NARROW, {}, (page) => at(page, "eq-app").click()],
  ["smallest", SMALLEST, APP],
  ["smallest-settings", SMALLEST, APP, settings],
  ["laptop-150", LAPTOP_150, APP, running],
  ["laptop-175", LAPTOP_175, { hand: true, eq: "manual" }],
  ["adjust", OPENS, { adjust: true }],
  ["adjust-set", OPENS, { adjust: true, settings: ADJUSTED }],
  ["adjust-closed", OPENS, { settings: ADJUSTED }],
  ["adjust-wrong", OPENS, { adjust: true, settings: ADJUSTED }, typed("target_adjust.tilt", "9")],
  ["adjust-cleared", OPENS, { adjust: true, settings: ADJUSTED }, (page) => at(page, "adjust-clear").click()],
  ["adjust-name", OPENS, { adjust: true, settings: ADJUSTED }, (page) => at(page, "adjust-save").click()],
  ["adjust-smallest", SMALLEST, { adjust: true, settings: ADJUSTED }],
  ["adjust-laptop-175", LAPTOP_175, { adjust: true, settings: ADJUSTED }],
];
const IN_CONTRAST = ["settings", "wrong", "running", "manual", "adjust-set", "adjust-wrong"];

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, viewport, state, act] of SHOTS) {
      if (!name.includes(wanted) || (look === "contrast" && !IN_CONTRAST.includes(name))) continue;
      const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate((s) => window.show(s), state);
      if (act) await act(page);
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      const adjust = name.startsWith("adjust");
      const path = resolve("pictures", adjust ? `adjust/new-${name}-${look}.png` : `eq/method-new-${name}-${look}.png`);
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
