// Pictures of Other measurements, All results and History, for a look:
//   node tests/others/pictures.mjs <folder> [<part of a picture's name>]
// what they show, as a file from which 1.7.17's windows can be pictured:
//   node tests/others/pictures.mjs <folder> data <file>
// and today's app, demo J and the new ones side by side, from the folders of the first two:
//   node tests/others/pictures.mjs <folder> beside <today> <demos>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Rust is stood in for (tests\others\pictures.ts).

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { chromium } from "playwright";
import { createServer } from "vite";

const out = resolve(process.argv[2] ?? "pictures");
const FOLDERS = { others: "compare", results: "results", history: "history" };
const place = (name) => join(out, FOLDERS[name.split("-")[0]]);
for (const name of Object.keys(FOLDERS)) mkdirSync(place(name), { recursive: true });
const wanted = process.argv[3] ?? "";

// (their sizes: rust\app\src\rules.rs, less nothing: the title bar is Windows')
const OTHERS = { width: 940, height: 860 };
const OTHERS_SMALL = { width: 700, height: 690 };
// (the room of a 1920 x 1080 laptop at 175 %, less its title bar)
const OTHERS_LOW = { width: 940, height: 537 };
const RESULTS = { width: 940, height: 720 };
// (as wide as its grid of nine filter counts by six maximum Qs asks for: rust\app\src\commands\compare.rs)
const RESULTS_WIDE = { width: 1150, height: 720 };
const RESULTS_SMALL = { width: 720, height: 560 };
const HISTORY = { width: 760, height: 640 };
const HISTORY_SMALL = { width: 520, height: 380 };
/** A picture's name, its size, the state asked for, and whether a contrast theme has it too. */
const SHOTS = [
  ["others", OTHERS, "others", true],
  ["others-noted", OTHERS, "others-noted", true],
  ["others-none", OTHERS, "others-none"],
  ["others-search", OTHERS, "others-search"],
  ["others-hot", OTHERS, "others-hot", true],
  ["others-folds", OTHERS, "others-folds"],
  ["others-end", OTHERS, "others-end"],
  ["others-busy", OTHERS, "others-busy"],
  ["others-error", OTHERS, "others-error"],
  ["others-small", OTHERS_SMALL, "others-noted"],
  ["others-small-folds", OTHERS_SMALL, "others-folds"],
  ["others-low", OTHERS_LOW, "others"],
  ["results", RESULTS, "results", true],
  ["results-sorted", RESULTS, "results-sorted"],
  ["results-bands", RESULTS, "results-bands", true],
  ["results-wide", RESULTS_WIDE, "results-wide"],
  ["results-small", RESULTS_SMALL, "results-wide"],
  ["history", HISTORY, "history", true],
  ["history-only", HISTORY, "history-only"],
  ["history-empty", HISTORY, "history-empty"],
  ["history-keeps", HISTORY, "history-keeps"],
  ["history-menu", HISTORY, "history-menu", true],
  ["history-undo", HISTORY, "history-undo"],
  ["history-clear", HISTORY, "history-clear", true],
  ["history-error", HISTORY, "history-error"],
  ["history-small", HISTORY_SMALL, "history"],
  ["history-small-clear", HISTORY_SMALL, "history-clear"],
];

const browser = await chromium.launch({ channel: "msedge", headless: true });

async function served(use) {
  const server = await createServer({
    server: { host: "127.0.0.1", port: 0, strictPort: false },
    logLevel: "error",
    clearScreen: false,
  });
  await server.listen();
  try {
    await use(`${server.resolvedUrls?.local[0]}tests/others/pictures.html`);
  } finally {
    await server.close();
  }
}

async function shown(url, state, look = {}) {
  const page = await browser.newPage(look);
  page.on("pageerror", (e) => console.error(state, e));
  await page.goto(`${url}?state=${state}`);
  await page.waitForSelector("html[data-ready]", { state: "attached", timeout: 20000 });
  return page;
}

async function pictures(url) {
  for (const [look, colorScheme, forcedColors] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, viewport, state, contrast] of SHOTS) {
      if (!name.includes(wanted) || (look === "contrast" && !contrast)) continue;
      const page = await shown(url, state, { viewport, colorScheme, forcedColors });
      await page.evaluate(() => document.fonts.ready);
      await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
      await page.screenshot({ path: join(place(name), `new-${name}-${look}.png`), animations: "disabled" });
      await page.close();
    }
  }
}

/** Each comparison: its name, then today's picture, the demo's and the new one (without the ones there are none of). */
async function beside(today, demos) {
  const rows = [["others", "j-others"], ["others-none", null], ["results", "j-results"], ["history", "j-history"], ["history-empty", null]];
  for (const look of ["light", "dark"]) {
    for (const [name, demo] of rows) {
      const cells = [
        ["Today", join(today, `${name}-${look}.png`)],
        ["Demo", demo && join(demos, `${demo}-${look}.png`)],
        ["New", join(place(name), `new-${name}-${look}.png`)],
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
  else if (wanted === "data") {
    await served(async (url) => writeFileSync(resolve(process.argv[4]), await (await shown(url, "data")).textContent("body")));
  } else await served(pictures);
} finally {
  await browser.close();
}
