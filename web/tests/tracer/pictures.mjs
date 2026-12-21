// Pictures of the tracer's window in light and dark, for a look:
//   node tests/tracer/pictures.mjs <folder>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Empty, with the sample graph (1 Axes), traced (2 Trace), while a picture is read, zoomed with the pointer on
// it, a message box and Remove image's question, a long name at a small size, and a contrast theme.

import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createServer } from "vite";
import { chromium } from "playwright";

const out = resolve(process.argv[2] ?? "pictures/tracer");
mkdirSync(out, { recursive: true });
const sample = `data:image/png;base64,${readFileSync(resolve("../rust/studio/src/tracer_sample.png")).toString("base64")}`;

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const url = `${server.resolvedUrls?.local[0]}tests/tracer/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

const USUAL = { width: 1320, height: 860 };
const LONG = "A graph with a very long file name that no top row has the room for, 2026-12-21, left and right channel.final";
const SHOTS = [
  ["empty", USUAL, "empty", {}],
  ["picture", USUAL, "opened", {}],
  ["traced", USUAL, "traced", {}],
  ["read", USUAL, "opened", { busy: "read", status: "Analyzing graph…" }],
  [
    "zoomed",
    USUAL,
    "traced",
    { tool: "erase" },
    async (page) => {
      await page.mouse.move(700, 400);
      for (let i = 0; i < 6; i++) await page.mouse.wheel(0, -100);
      await page.mouse.move(560, 330);
      await page.mouse.down();
      await page.mouse.move(760, 430);
    },
  ],
  ["question", USUAL, "traced", {}, async (page) => page.getByRole("button", { name: "Remove image" }).click()],
  ["small", { width: 860, height: 560 }, "traced", { name: LONG, status: "Frame found. Check the 2 red and 2 blue lines, then type the values that are missing." }],
];

try {
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [name, viewport, state, change, act] of SHOTS) {
      if (look === "contrast" && !["empty", "traced"].includes(name)) continue;
      const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate(([s, st, ch]) => ((window.sample = s), window.show(st, ch)), [sample, state, change]);
      await page.waitForSelector(state === "empty" ? ".drop" : ".stage canvas");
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
