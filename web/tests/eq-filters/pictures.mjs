// Pictures of the filters editor, the handles and "The graph while you edit" in light, dark and a contrast theme:
//   node tests/eq-filters/pictures.mjs <folder> <part of a picture's name, for those only>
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
const url = `${server.resolvedUrls?.local[0]}tests/eq-filters/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = { width: 1400, height: 900 };
const USUAL = { width: 1200, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };
const middle = async (page, selector) => {
  const box = await page.locator(selector).boundingBox();
  return [box.x + box.width / 2, box.y + box.height / 2];
};
const held = (n) => async (page) => {
  const [x, y] = await middle(page, `[data-handle='${n}']`);
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + 30, y - 14, { steps: 4 });
  await page.waitForTimeout(120);
};
const over = (selector) => async (page) => page.mouse.move(...(await middle(page, selector)));
const menu = (n) => async (page) => page.mouse.click(...(await middle(page, `[data-handle='${n}']`)), { button: "right" });
const keyed = async (page) => {
  await page.locator("[data-guide='filter-gain:2']").focus();
  await page.keyboard.press("Tab");
  await page.evaluate(() => (document.documentElement.dataset.keys = ""));
};
const bad = async (page) => {
  await page.locator("[data-guide='filter-gain:3']").fill("-40");
  await page.mouse.move(...(await middle(page, "[data-guide='filter-gain:3']")));
  await page.waitForTimeout(700);
};
const opened = async (page) => {
  await page.locator("[data-guide='filters-fold'] summary").click();
  await page.waitForTimeout(120);
};
const used = (part) => async (page) => {
  await opened(page);
  await page.locator(`[data-guide='filter-${part}']`).focus();
};
const ten = { filters: 10, open: true };
const SHOTS = [
  ["10", DEMO, ten],
  ["1", USUAL, { filters: 1, open: true }],
  ["0", USUAL, { filters: 0, open: true }],
  ["20", USUAL, { filters: 20, open: true, undo: true }],
  ["20-end", USUAL, { filters: 20, open: true, scrolled: true }, over("[data-guide='filter-slider:3']")],
  ["10-smallest", SMALLEST, ten, over("[data-handle='3']")],
  ["10-smallest-end", SMALLEST, { ...ten, scrolled: true, undo: true }],
  ["10-laptop-150", LAPTOP_150, { ...ten, scrolled: true }],
  ["10-laptop-175", LAPTOP_175, { ...ten, scrolled: true }],
  ["off", USUAL, { ...ten, off: 2 }, over("[data-guide='filter-remove:2']")],
  ["keys", USUAL, { ...ten, scrolled: true }, keyed],
  ["bad", USUAL, { ...ten }, bad],
  ["handles", USUAL, { filters: 20 }],
  ["held", USUAL, { filters: 10 }, held(6)],
  ["menu", USUAL, { filters: 10 }, menu(3)],
  ["bar-closed", USUAL, { filters: 10, bar: true }],
  ["bar-closed-long", USUAL, { filters: 10, bar: true, long: true }],
  ["bar-open", USUAL, { filters: 10, bar: true, undo: true }, opened],
  ["bar-open-long", USUAL, { filters: 10, bar: true, long: true, undo: true }, opened],
  ["bar-closed-150", LAPTOP_150, { filters: 10, bar: true }],
  ["bar-open-150", LAPTOP_150, { filters: 10, bar: true, undo: true }, opened],
  ["bar-used-175", LAPTOP_175, { filters: 10, bar: true, undo: true }, used("gain:2")],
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
      const path = `${out}\\filters-${name}-${look}.png`;
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
