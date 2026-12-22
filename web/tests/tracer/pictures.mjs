// Pictures of the tracer's window in light and dark, for a look:
//   node tests/tracer/pictures.mjs <folder> <part of a picture's name, for those only>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Empty, with the sample graph (1 Axes), its axis labels read, traced (2 Trace), while a picture is read, zoomed with the pointer on
// it, a message box and Remove image's question, a long name at a small size, a contrast theme, and each step: with no
// picture, several curves, a website's graph after its automatic read (OK, with a target line, and not), values that
// are the user's, a difference from a target, and at the window's smallest size.

import { mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { createServer } from "vite";
import { chromium } from "playwright";

const out = resolve(process.argv[2] ?? "pictures/tracer");
mkdirSync(out, { recursive: true });
const wanted = process.argv[3] ?? "";
const png = (path) => `data:image/png;base64,${readFileSync(resolve(path)).toString("base64")}`;
const sample = png("../rust/studio/src/tracer_sample.png");
const website = png("../rust/tracer/tests/fixtures/read/target-solid-1000.png");
const states = JSON.parse(readFileSync(resolve("tests/tracer/states.json"), "utf8"));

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
/** Where the sample graph's axis labels are (the numbers read off the picture). */
const LABELS = [
  ...[76, 188, 300, 412, 524, 636].map((y) => [60, y - 9, 84, y + 9]),
  ...[[96, 12], [237, 12], [343, 18], [450, 18], [591, 18], [699, 12], [805, 12], [946, 12], [1053, 17], [1160, 17]].map(([x, w]) => [x - w, 652, x + w, 670]),
];
const SMALLEST = { width: 860, height: 560 };
const curve = (name, count, more = {}) => ({ name, count, colour: null, traced: count !== "empty", target: false, ...more });
const { traced, website: read } = states;
const FOUR = [traced.curves[0], curve("R", "612 px", { colour: [59, 130, 232] }), curve("L2", "empty"), curve("Long name 12", "1812 px")];
const yours = Object.fromEntries(Object.entries(traced.tags).map(([k, t]) => [k, { ...t, yours: k !== "ppo", shown: true, tip: "Click to revert to default" }]));
const DIFFERENCE = {
  ...traced.save,
  shows: "difference",
  from_target: true,
  what: "Adds the selected target to the curve, then saves it as a measurement",
};
const SHOTS = [
  ["step2-empty", USUAL, "empty", { tab: 1 }],
  ["step3-empty", USUAL, "empty", { tab: 2 }],
  [
    "step2-curves",
    USUAL,
    "traced",
    {
      curves: FOUR,
      traces: [traced.traces[0], traced.traces[0].map((y) => y && y + 40), [], traced.traces[0].map((y) => y && y + 90)],
      curves_note: "Saved as one measurement: one file per curve, named after each curve (e.g. L, R)",
      tags: yours,
      revert: true,
    },
  ],
  ["step3", USUAL, "traced", { tab: 2 }],
  ["step3-difference", USUAL, "traced", { tab: 2, save: DIFFERENCE, tags: yours, revert: true }],
  ["read-ok", USUAL, "website", {}],
  [
    "read-axes",
    USUAL,
    "website",
    {
      tab: 0,
      status: "Couldn't auto-trace this image. Only 2 frequency labels match the grid. Need at least 3 matching labels.\nFix this step, then go to 3 Save.",
      axis_note: "Couldn't auto-trace this image. Only 2 frequency labels match the grid. Need at least 3 matching labels.\nFix this step, then go to 3 Save.",
      values: { ...read.values, d1: "", d2: "" },
      lines: { ...read.lines, y1: { ...read.lines.y1, words: "Enter dB" }, y2: { ...read.lines.y2, words: "Enter dB" } },
      axes: null,
    },
  ],
  ["small-step1", SMALLEST, "opened", {}],
  ["small-step2", SMALLEST, "traced", { curves: FOUR.slice(0, 2), traces: [traced.traces[0], []], tags: yours, revert: true }],
  ["small-step3", SMALLEST, "website", { tags: yours, revert: true }],
  [
    "bad-value",
    USUAL,
    "opened",
    {},
    async (page) => {
      const box = page.getByRole("textbox", { name: "Top red line (dB)" });
      await box.fill("abc");
      await page.waitForFunction(() => document.querySelector(".textbox.bad"));
      await box.hover();
      await page.waitForSelector("[data-tooltip]:not([hidden])");
    },
  ],
  ["empty", USUAL, "empty", {}],
  ["picture", USUAL, "opened", {}],
  ["labels", USUAL, "opened", { labels: LABELS }],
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
      if (!name.includes(wanted) || (look === "contrast" && !["empty", "traced", "step2-curves"].includes(name))) continue;
      const page = await browser.newPage({ viewport, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, e));
      await page.goto(url);
      await page.waitForSelector("html[data-ready]");
      await page.evaluate(([s, st, ch]) => ((window.sample = s), window.show(st, ch)), [state === "website" ? website : sample, state, change]);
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
