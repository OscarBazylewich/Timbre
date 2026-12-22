// Pictures of Find and Sources and each of their dialogs, for a look:
//   node tests/find/pictures.mjs <folder> [<part of a picture's name>]
// and today's app, demo J and the new ones side by side, from the folders of the first two:
//   node tests/find/pictures.mjs <folder> beside <today> <demos>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Rust is stood in for (tests\find\pictures.ts).

import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures");
/** Find's pictures in the folder's find, Sources' in its sources. */
const place = (name) => join(out, name.startsWith("sources") ? "sources" : "find");
for (const name of ["find", "sources"]) mkdirSync(place(name), { recursive: true });
const wanted = process.argv[3] ?? "";

const FIND = { width: 900, height: 720 };
const FIND_SMALL = { width: 680, height: 420 };
const SOURCES = { width: 760, height: 820 };
const SOURCES_SMALL = { width: 560, height: 700 };
// (the room of a 1920 x 1080 laptop at 175 %, less its title bar)
const SOURCES_LOW = { width: 760, height: 537 };
/** A picture's name (find-… or sources-…), its size, the state asked for, and whether a contrast theme has it too. */
const SHOTS = [
  ["find", FIND, "", true],
  ["find-target", FIND, "target"],
  ["find-app", FIND, "app"],
  ["find-pc", FIND, "pc"],
  ["find-db", FIND, "db"],
  ["find-chosen", FIND, "chosen", true],
  ["find-files", FIND, "files", true],
  ["find-menu", FIND, "menu", true],
  ["find-filter", FIND, "filter", true],
  ["find-filtered", FIND, "filtered"],
  ["find-none", FIND, "none", true],
  ["find-loading", FIND, "loading"],
  ["find-offline", FIND, "offline"],
  ["find-busy", FIND, "busy"],
  ["find-error", FIND, "error", true],
  ["find-refused", FIND, "refused"],
  ["find-moved", FIND, "moved"],
  ["find-delete", FIND, "delete", true],
  ["find-small", FIND_SMALL, "chosen"],
  ["find-small-refused", FIND_SMALL, "refused"],
  ["find-small-delete", FIND_SMALL, "delete"],
  ["sources", SOURCES, "sources", true],
  ["sources-folders", SOURCES, "sources-folders", true],
  ["sources-none", SOURCES, "sources-none"],
  ["sources-undo", SOURCES, "sources-undo"],
  ["sources-add", SOURCES, "sources-add", true],
  ["sources-add-loading", SOURCES, "sources-add-loading"],
  ["sources-add-offline", SOURCES, "sources-add-offline"],
  ["sources-add-refused", SOURCES, "sources-add-refused"],
  ["sources-small", SOURCES_SMALL, "sources-folders"],
  ["sources-small-add", SOURCES_SMALL, "sources-add"],
  ["sources-low", SOURCES_LOW, "sources-folders"],
];

const browser = await chromium.launch({ channel: "msedge", headless: true });

async function pictures() {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0, strictPort: false },
    logLevel: "error",
    clearScreen: false,
  });
  await server.listen();
  const url = `${server.resolvedUrls?.local[0]}tests/find/pictures.html`;
  try {
    for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
      for (const [name, viewport, state, contrast] of SHOTS) {
        if (!name.includes(wanted) || (look === "contrast" && !contrast)) continue;
        const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
        page.on("pageerror", (e) => console.error(name, e));
        await page.goto(`${url}?state=${state}`);
        await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 20000 });
        await page.evaluate(() => document.fonts.ready);
        await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
        await page.screenshot({ path: join(place(name), `new-${name}-${look}.png`), animations: "disabled" });
        await page.close();
      }
    }
  } finally {
    await server.close();
  }
}

/** Each comparison: its name, then today's picture, the demo's and the new one (without the ones there are none of). */
async function beside(today, demos) {
  const rows = [
    ["find", "find", "j-find", "find"],
    ["find-none", "find-none", null, "find-none"],
    ["sources", "sources", "j-sources", "sources"],
    ["sources-add", "sources-add", null, "sources-add"],
  ];
  for (const look of ["light", "dark"]) {
    for (const [name, was, demo, now] of rows) {
      const cells = [
        ["Today", join(today, `${was}-${look}.png`)],
        ["Demo", demo && join(demos, `${demo}-${look}.png`)],
        ["New", join(place(now), `new-${now}-${look}.png`)],
      ].filter(([, path]) => path && existsSync(path));
      const page = await browser.newPage({ viewport: { width: 760 * cells.length + 20, height: 800 } });
      const figures = cells.map(
        ([words, path]) =>
          `<figure><figcaption>${words}</figcaption><img src="data:image/png;base64,${readFileSync(path).toString("base64")}"></figure>`,
      );
      await page.setContent(
        `<style>body{display:flex;align-items:flex-start;gap:20px;margin:20px;font:600 16px Segoe UI;background:#fff;color:#000}figure{margin:0}img{width:740px;margin-top:8px;border:1px solid #999}</style>${figures.join("")}`,
      );
      await page.screenshot({ path: join(place(name), `compare-${name}-${look}.png`), fullPage: true });
      await page.close();
    }
  }
}

try {
  if (wanted === "beside") await beside(resolve(process.argv[4]), resolve(process.argv[5]));
  else await pictures();
} finally {
  await browser.close();
}
