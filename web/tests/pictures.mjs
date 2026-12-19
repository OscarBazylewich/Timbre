// Pictures of the gallery of components (src\gallery) in light, dark and a contrast theme, for a look at the theme:
//   npm run pictures -- <folder>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Each picture: as the gallery opens (its bubbles and a menu), then with a long list open and searched.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { createServer } from "vite";
import { chromium } from "playwright";

const out = resolve(process.argv[2] ?? "pictures");
mkdirSync(out, { recursive: true });

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}?window=gallery`;
const browser = await chromium.launch({ channel: "msedge", headless: true });
const shot = async (page, name) => {
  const height = await page.evaluate(() => {
    const parts = [".gallery-page", "[data-bubble]", ".menu", "[data-tooltip]"];
    const bottoms = parts.flatMap((p) => [...document.querySelectorAll(p)].map((el) => el.getBoundingClientRect().bottom));
    return Math.ceil(Math.max(...bottoms)) + 24;
  });
  if (height > page.viewportSize().height) throw new Error(`${name}: the gallery (${height} px) is higher than the page`);
  const path = `${out}\\${name}.png`;
  await page.screenshot({ path, clip: { x: 0, y: 0, width: 1040, height } });
  console.log(path);
};

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    // (as high as the whole gallery: a bubble shows only at a control in view, and a picture holds only what is)
    const page = await browser.newPage({ viewport: { width: 1040, height: 3600 }, colorScheme: scheme, forcedColors: forced });
    await page.goto(url);
    await page.waitForSelector("html[data-ready]");
    await shot(page, `gallery-${look}`);
    if (look !== "contrast") {
      await page.getByRole("combobox", { name: "EQ apps" }).click();
      await page.getByRole("combobox", { name: "Search EQ apps" }).fill("po");
      await page.getByRole("button", { name: "History", exact: true }).hover();
      await page.waitForSelector("[data-tooltip]:not([hidden])");
      await shot(page, `gallery-${look}-list`);
    }
    await page.close();
  }
} finally {
  await browser.close();
  await server.close();
}
