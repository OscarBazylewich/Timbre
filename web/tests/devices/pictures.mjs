// Pictures of Devices and Profiles in light, dark and a contrast theme, for a look:
//   node tests/devices/pictures.mjs <folder> [<part of a picture's name, for those only>] [<today> <demos>]
// Each screen's in its own folder there (devices, profiles). Headless Edge (already on the PC: no browser is
// downloaded, no window shows); the page served by Vite on this PC only, over the tests' stand-in for Rust. With
// <today> (1.7.17's devices.png …) and <demos> (demo I's shots): today, the demo and the new screen side by side.

import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { createServer } from "vite";
import { chromium } from "playwright";

const out = resolve(process.argv[2] ?? "pictures");
const wanted = process.argv[3] ?? "";
const [today, demos] = [process.argv[4], process.argv[5]];

const server = await createServer({
  server: { host: "127.0.0.1", port: 0, strictPort: false },
  logLevel: "error",
  clearScreen: false,
});
await server.listen();
const site = server.resolvedUrls?.local[0];
const browser = await chromium.launch({ channel: "msedge", headless: true });

const DEMO = [1400, 900];
const USUAL = [1040, 760];
const NARROW = [680, 520];
const press = (name) => (page) => page.getByRole("button", { name }).first().click();
const bubble = (name) => async (page) => {
  await press(name)(page);
  await page.waitForSelector(".bubble");
};
/** A picture's name, its size, what tests\devices\pictures.ts is asked for, what is done then. */
const SHOTS = {
  devices: [
    ["usual", DEMO, "check=good"],
    ["none", USUAL, "show=none"],
    ["one", USUAL, "show=one&check=asking"],
    ["many", USUAL, "show=many&check=bad"],
    ["many-narrow", NARROW, "show=many&check=bad"],
    ["narrow", NARROW, "check=good"],
    ["off", USUAL, "off&check=failed"],
    ["no-apo", USUAL, "device=Speakers%7CRealtek&check=failed"],
    ["no-apo-narrow", NARROW, "device=Speakers%7CRealtek&check=failed"],
    ["compare", USUAL, "bar=compare"],
    ["menu", USUAL, "show=many", press("Add a profile")],
    ["menu-long", NARROW, "show=many&device=Speakers%7CRealtek", press("Add a profile")],
    ["menu-long-end", NARROW, "show=many&device=Speakers%7CRealtek", async (page) => {
      await press("Add a profile")(page);
      await page.keyboard.press("End");
    }],
    ["rename", USUAL, "", press(/^Rename Headphones/)],
    ["refused", USUAL, "", bubble(/^Remove Headphones .* from Devices/)],
    ["removed", USUAL, "device=Headphones%7CBuds", bubble(/^Remove Headphones .* from Devices/)],
    ["check-again", USUAL, "check=bad", bubble("Check again")],
    ["keys", USUAL, "", async (page) => {
      await page.getByRole("radio", { name: "Off" }).focus();
      await page.keyboard.press("ArrowDown");
      await page.keyboard.press("Tab");
    }],
  ],
  profiles: [
    ["usual", DEMO, ""],
    ["none", USUAL, "show=none"],
    ["one", USUAL, "show=one"],
    ["many", USUAL, "show=many", (page) => page.locator("tbody tr").nth(2).click()],
    ["many-narrow", NARROW, "show=many"],
    ["narrow", NARROW, ""],
    ["typing", USUAL, "", (page) => page.locator("[data-name]").nth(1).dblclick()],
    ["delete", USUAL, "", press(/^Delete Galaxy/)],
    ["tooltip", USUAL, "", async (page) => {
      await page.getByRole("button", { name: /^Edit Truthear/ }).first().hover();
      await page.waitForSelector("[data-tooltip]:not([hidden])");
    }],
  ],
};
const CONTRAST = ["usual", "many", "no-apo", "keys", "none", "menu-long-end"];

async function screen(name) {
  const folder = join(out, name);
  mkdirSync(folder, { recursive: true });
  for (const [look, scheme, forced] of [["light", "light", "none"], ["dark", "dark", "none"], ["contrast", "dark", "active"]]) {
    for (const [shot, [width, height], asked, act] of SHOTS[name]) {
      if (!`${name}-${shot}-${look}`.includes(wanted) || (look === "contrast" && !CONTRAST.includes(shot))) continue;
      const page = await browser.newPage({ viewport: { width, height }, colorScheme: scheme, forcedColors: forced });
      page.on("pageerror", (e) => console.error(name, shot, e));
      await page.goto(`${site}tests/devices/pictures.html?page=${name}&${asked}`);
      await page.waitForSelector("html[data-ready]", { state: "attached" });
      await page.waitForSelector(name === "devices" ? ".rows" : ".table-wrap");
      await page.evaluate(() => document.fonts.ready);
      if (asked.includes("check=asking")) await page.getByText("Checking Equalizer APO…").waitFor();
      if (act) await act(page);
      await page.evaluate(() => Promise.all(document.getAnimations().map((a) => a.finished)));
      await page.screenshot({ path: join(folder, `${shot}-${look}.png`), animations: "disabled" });
      await page.close();
    }
  }
}

async function beside(name) {
  const png = (path) => `data:image/png;base64,${readFileSync(path).toString("base64")}`;
  for (const look of ["light", "dark"]) {
    const parts = [
      ["today (1.7.17)", join(today, `${name}${look === "dark" ? "_dark" : ""}.png`)],
      ["demo", join(demos, `i-${name}-${look}.png`)],
      ["new", join(out, name, `usual-${look}.png`)],
    ].filter(([, path]) => existsSync(path));
    const page = await browser.newPage({ viewport: { width: 720 * parts.length + 20, height: 620 } });
    const cells = parts.map(([words, path]) => `<figure><figcaption>${words}</figcaption><img src="${png(path)}"></figure>`);
    await page.setContent(
      `<style>body{display:flex;gap:20px;margin:20px;font:600 16px Segoe UI}figure{margin:0}img{width:680px;margin-top:8px;border:1px solid #999}</style>${cells.join("")}`,
    );
    await page.screenshot({ path: join(out, name, `side-by-side-${look}.png`) });
    await page.close();
  }
}

try {
  for (const name of Object.keys(SHOTS)) {
    await screen(name);
    if (today && demos) await beside(name);
  }
} finally {
  await browser.close();
  await server.close();
}
