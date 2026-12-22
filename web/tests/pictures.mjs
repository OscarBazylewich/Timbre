// Pictures of the gallery of components (src\gallery) in light, dark and a contrast theme, for a look at the theme:
//   npm run pictures -- <folder>
// and, with "main", of the main window with its screens stood in for (tests\main\pictures.ts), wide and narrow, light
// and dark, with its bars, a message and Make an EQ opening; beside today's app and demo I where <today> and <demos>
// hold their pictures:
//   npm run pictures -- <folder> main [<today> <demos>]
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Each picture: as the gallery opens (its bubbles and a menu), then with a long list open and searched.

import { mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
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
const site = server.resolvedUrls?.local[0];
const url = `${site}?window=gallery`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const LOOKS = ["light", "dark"];
/** The main window's pictures: its name, its size, what tests\main\pictures.ts is asked for. */
const MAIN = [
  ["eq", 1040, 760, "page=eq"],
  ["eq-narrow", 700, 520, "page=eq"],
  ["eq-smallest", 680, 420, "page=eq&bar=compare"],
  ["eq-opening", 1040, 760, "page=eq&eq=opening"],
  ["eq-failed", 1040, 760, "page=eq&eq=failed"],
  ["start-failed", 1040, 760, "start=failed"],
  ["devices", 1400, 900, "page=devices"],
  ["devices-banner", 1040, 760, "page=devices&bar=setup"],
  ["devices-banner-narrow", 680, 420, "page=devices&bar=download"],
  ["devices-both", 1040, 760, "page=devices&bar=both"],
  ["devices-message", 1040, 760, "page=devices"],
  ["profiles", 1040, 760, "page=profiles"],
  ["profiles-compare", 1040, 760, "page=profiles&bar=compare"],
  ["settings", 1040, 760, "page=settings"],
  ["settings-folder", 1040, 760, "page=settings&bar=folder"],
];

async function mainWindow() {
  for (const look of LOOKS) {
    for (const [name, width, height, asked] of MAIN) {
      const page = await browser.newPage({ viewport: { width, height }, colorScheme: look });
      await page.goto(`${site}tests/main/pictures.html?${asked}`);
      await page.waitForSelector("html[data-ready]", { state: "attached" });
      await page.evaluate(() => document.fonts.ready);
      if (name === "devices-message") {
        await page.locator(".slot:not([hidden]) .btn").click();
        await page.waitForSelector(".bubble");
        await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
      }
      const path = join(out, `${name}-${look}.png`);
      await page.screenshot({ path });
      console.log(path);
      await page.close();
    }
  }
  const [today, demos] = [process.argv[4], process.argv[5]];
  if (!today || !demos) return;
  const img = (path) => `data:image/png;base64,${readFileSync(path).toString("base64")}`;
  const beside = [
    ["devices-light", [["today", join(today, "devices.png")], ["demo", join(demos, "i-devices-light.png")], ["new (its screen stood in for)", join(out, "devices-light.png")]]],
    ["devices-dark", [["demo", join(demos, "i-devices-dark.png")], ["new (its screen stood in for)", join(out, "devices-dark.png")]]],
  ];
  for (const [name, parts] of beside) {
    const page = await browser.newPage({ viewport: { width: 720 * parts.length + 20, height: 620 } });
    const cells = parts.map(([words, path]) => `<figure><figcaption>${words}</figcaption><img src="${img(path)}"></figure>`);
    await page.setContent(
      `<style>body{display:flex;gap:20px;margin:20px;font:600 16px Segoe UI}figure{margin:0}img{width:680px;margin-top:8px;border:1px solid #999}</style>${cells.join("")}`,
    );
    const path = join(out, `side-by-side-${name}.png`);
    await page.screenshot({ path });
    console.log(path);
    await page.close();
  }
}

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

async function gallery() {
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
}

try {
  if (process.argv[3] === "main") await mainWindow();
  else await gallery();
} finally {
  await browser.close();
  await server.close();
}
