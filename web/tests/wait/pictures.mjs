// Pictures of the wait window "Image from the website" in light and dark, for a look:
//   node tests/wait/pictures.mjs <folder>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Each at the height that its page asks for, as the app gives it: as it opens, after Paste the image with
// nothing on the clipboard, with long names, with no Downloads folder, and on a screen with too little room.

import { mkdirSync } from "node:fs";
import { resolve } from "node:path";
import { createServer } from "vite";
import { chromium } from "playwright";

const out = resolve(process.argv[2] ?? "pictures/tracer");
mkdirSync(out, { recursive: true });
const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/wait/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });
const paste = (page) => page.getByRole("button", { name: "Paste the image" }).click();
const SHOTS = [
  ["wait", "usual"],
  ["wait-note", "usual", paste],
  ["wait-long", "long", paste],
  ["wait-no-folder", "no folder"],
  ["wait-low-screen", "usual", null, 240],
];

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, which, act, most = 2000] of SHOTS) {
      if (look === "contrast" && name !== "wait-note") continue;
      const page = await browser.newPage({ viewport: { width: 568, height: 360 }, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate((w) => window.show(w), which);
      await page.waitForSelector("h1");
      if (act) {
        await act(page);
        await page.waitForSelector(".note");
      }
      // (the font comes after the words, and can give them more lines: the page asks again)
      await page.waitForFunction(() => window.height === document.querySelector(".words").offsetHeight + document.querySelector("footer").offsetHeight && document.fonts.status === "loaded");
      const height = await page.evaluate(() => window.height);
      await page.setViewportSize({ width: 568, height: Math.min(height, most) });
      const path = `${out}\\new-${name}-${look}.png`;
      await page.screenshot({ path, animations: "disabled" });
      console.log(path, height);
      await page.close();
    }
  }
} finally {
  await browser.close();
  await server.close();
}
