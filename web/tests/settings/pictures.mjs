// Pictures of Settings and each of its dialogs, for a look:
//   node tests/settings/pictures.mjs <folder> [<part of a picture's name>]
// and today's app, demos I and J and the new ones side by side, from the folders of the first two:
//   node tests/settings/pictures.mjs <folder> beside <today> <demos>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Rust is stood in for (tests\settings\pictures.ts).

import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures/settings");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";

const WIDE = { width: 1040, height: 960 };
const NARROW = { width: 680, height: 900 };
const LOW = { width: 680, height: 420 };
const DIALOGS = [
  "setup", "setup-full", "setup-error", "features", "features-custom", "features-simple", "remove", "folder",
  "folder-use", "folder-refused", "folder-moved", "offer", "restore", "restore-busy", "restore-done",
];
/** A picture's name, its size, the state asked for, and whether a contrast theme has it too. */
const SHOTS = [
  ["settings", WIDE, "", true],
  ["settings-not", WIDE, "not", true],
  ["settings-none", WIDE, "none"],
  ["settings-notes", WIDE, "notes"],
  ["settings-narrow", NARROW, "", true],
  ["settings-narrow-notes", { width: 680, height: 1000 }, "notes"],
  ["settings-low", LOW, ""],
  ["settings-low-end", LOW, "end"],
  ...DIALOGS.map((s) => [s, { width: 1040, height: 760 }, s, true]),
  ...DIALOGS.map((s) => [`${s}-narrow`, LOW, s]),
];

const browser = await chromium.launch({ channel: "msedge", headless: true });

async function pictures() {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0, strictPort: false },
    logLevel: "error",
    clearScreen: false,
  });
  await server.listen();
  const url = `${server.resolvedUrls?.local[0]}tests/settings/pictures.html`;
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
        await page.screenshot({ path: join(out, `new-${name}-${look}.png`), animations: "disabled" });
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
    ["settings", "settings", "i-settings", "settings"],
    ["settings-not", "settings-not", null, "settings-not"],
    ["setup", "setup-full", "j-setup", "setup-full"],
    ["features", "features", "j-features", "features"],
    ["questions", "remove", "j-dialogs", "remove"],
  ];
  for (const look of ["light", "dark"]) {
    for (const [name, was, demo, now] of rows) {
      const cells = [
        ["Today", join(today, `${was}-${look}.png`)],
        ["Demo", demo && join(demos, `${demo}-${look}.png`)],
        ["New", join(out, `new-${now}-${look}.png`)],
      ].filter(([, path]) => path && existsSync(path));
      const page = await browser.newPage({ viewport: { width: 760 * cells.length + 20, height: 800 } });
      const figures = cells.map(
        ([words, path]) =>
          `<figure><figcaption>${words}</figcaption><img src="data:image/png;base64,${readFileSync(path).toString("base64")}"></figure>`,
      );
      await page.setContent(
        `<style>body{display:flex;align-items:flex-start;gap:20px;margin:20px;font:600 16px Segoe UI;background:#fff;color:#000}figure{margin:0}img{width:740px;margin-top:8px;border:1px solid #999}</style>${figures.join("")}`,
      );
      await page.screenshot({ path: join(out, `compare-${name}-${look}.png`), fullPage: true });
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
