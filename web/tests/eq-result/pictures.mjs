// Pictures of Your result in light, dark and a contrast theme, for a look:
//   node tests/eq-result/pictures.mjs <part of a picture's name, for those only>
// They go to web\pictures\eq (result-new-*.png). Headless Edge (already on the PC: no browser is downloaded, no window
// shows); the page served by Vite on this PC only.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const wanted = process.argv[2] ?? "";
mkdirSync(resolve("pictures", "eq"), { recursive: true });

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/eq-result/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = { width: 1400, height: 900 };
const NARROW = { width: 1040, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };

const click = (guide) => (page) => page.locator(`[data-guide='${guide}']`).click();
const menu = async (page) => {
  await click("use-on-device")(page);
  await page.getByRole("menu").waitFor();
};
const profiles = async (page) => {
  await menu(page);
  await page.getByRole("menuitem", { name: "Update a profile" }).click();
};
const end = (page) => page.locator("[data-guide='use-on-device']").evaluate((el) => el.scrollIntoView({ block: "end" }));

const SHOTS = [
  ["empty", DEMO, {}],
  ["calculated", DEMO, { eqs: ["run"] }],
  ["edited", DEMO, { eqs: ["run"], edited: true }],
  ["running", DEMO, { eqs: ["run"], running: true }],
  ["running-first", SMALLEST, { running: true }],
  ["apo", NARROW, { eqs: ["run"], apo: true }],
  ["manual", DEMO, { eqs: ["manual"] }],
  ["manual-empty", NARROW, { eqs: ["empty"] }],
  ["several", DEMO, { eqs: ["run", "manual", "other", "run"] }],
  ["several-open", NARROW, { eqs: ["run", "manual", "other", "run"] }, click("made-eqs")],
  ["counts-open", NARROW, { eqs: ["run"] }, click("filter-count")],
  ["menu", DEMO, { eqs: ["run"] }, menu],
  ["menu-profiles", DEMO, { eqs: ["run"] }, profiles],
  ["menu-long", NARROW, { eqs: ["run"], long: true }, profiles],
  ["replace", DEMO, { eqs: ["run"], saved: true }, async (page) => {
    await click("save-filters")(page);
    await page.locator("dialog[open]").waitFor();
  }],
  ["history", DEMO, { eqs: ["run"], history: true }],
  ["no-format", NARROW, { eqs: ["run"], noFormat: true }],
  ["no-files", NARROW, { eqs: ["manual"], nothing: true }],
  ["long", NARROW, { eqs: ["run", "run"], long: true }],
  ["smallest", SMALLEST, { eqs: ["run", "manual"] }],
  ["smallest-end", SMALLEST, { eqs: ["run", "manual"] }, end],
  ["smallest-apo", SMALLEST, { eqs: ["run", "run"], apo: true }, end],
  ["smallest-menu", SMALLEST, { eqs: ["run"], long: true }, profiles],
  ["laptop-150", LAPTOP_150, { eqs: ["run", "run"] }],
  ["laptop-175", LAPTOP_175, { eqs: ["run", "run"], long: true }],
];
const IN_CONTRAST = ["empty", "calculated", "edited", "manual", "several", "menu", "menu-profiles", "replace"];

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
      const path = resolve("pictures", `eq/result-new-${name}-${look}.png`);
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
