// Pictures of Make an EQ in light, dark and a contrast theme, for a look:
//   node tests/eq/pictures.mjs <folder> <part of a picture's name, for those only>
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
const url = `${server.resolvedUrls?.local[0]}tests/eq/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = { width: 1400, height: 900 };
const USUAL = { width: 1200, height: 760 };
const NARROW = { width: 1040, height: 760 };
const SMALLEST = { width: 680, height: 420 };
const LAPTOP_150 = { width: 1200, height: 632 };
const LAPTOP_175 = { width: 1077, height: 529 };
/** The pointer on the graph at a part of its width. */
const pointer = (part) => async (page) => {
  const box = await page.locator("[data-guide='graph'] .plot").boundingBox();
  await page.mouse.move(box.x + box.width * part, box.y + box.height / 2);
};
const click = (guide) => (page) => page.locator(`[data-guide='${guide}']`).click();
const FULL = { eq: true, previews: ["HD 650", "K 702"], pin: true, marker: 1000 };
const SHOTS = [
  ["empty", USUAL, { files: "none" }],
  ["curves", USUAL, {}],
  ["eq", DEMO, { eq: true }],
  ["eq-narrow", NARROW, { eq: true }],
  ["difference", USUAL, { eq: true, views: { view: "rel" } }, pointer(0.6)],
  ["channels", USUAL, { views: { channels: true } }, pointer(0.3)],
  ["channels-menu", USUAL, { views: { channels: true } }, click("graph-files")],
  ["range-30", USUAL, { eq: true, views: { y: "30" } }],
  ["hidden", USUAL, { eq: true, views: { hidden: ["target"] } }],
  ["everything", USUAL, { ...FULL, adjusted: true, eqd: 2, views: { channels: true } }, pointer(0.5)],
  ["converted", USUAL, { converted: true, adjusted: true }],
  ["filters", USUAL, { eq: true }, click("filters-fold")],
  ["add-menu", USUAL, {}, click("target-add")],
  ["target-open", USUAL, {}, click("target-list")],
  ["result", USUAL, { eq: true }, (page) => page.getByRole("tab", { name: "Your result" }).click()],
  ["simple", USUAL, { simple: true }],
  ["smallest", SMALLEST, { eq: true, eqd: 2 }],
  ["smallest-empty", SMALLEST, { files: "none" }],
  ["long", NARROW, { files: "long", previews: ["A preview with a name that is much too long for the line of the names of this graph, 2026"] }],
  ["laptop-150", LAPTOP_150, { eq: true, eqd: 2 }],
  ["laptop-175", LAPTOP_175, { eq: true, eqd: 2 }],
];

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, viewport, state, act] of SHOTS) {
      if (!name.includes(wanted) || (look === "contrast" && !["empty", "everything", "hidden"].includes(name))) continue;
      const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate((s) => window.show(s), state);
      if (act) await act(page);
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      const path = `${out}\\new-${name}-${look}.png`;
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
