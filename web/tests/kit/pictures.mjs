// Pictures of what the page kit draws (tests\kit\KitPictures.svelte) in light and dark, for a look:
//   node tests/kit/pictures.mjs <folder>
// Headless Edge (already on the PC: no browser is downloaded, no window shows); the page served by Vite on this PC
// only. Each look: the settings boxes with a wrong value typed and the focus ring on "custom ↺" (reached with Tab);
// pairs with two tags in cells too narrow for them side by side; then the ring on the accent button, on a tick box
// and on a tab with no padding at its sides; last, a dialog opened with Enter from a dialog: no ring in it until a
// key is pressed in it, then the ring on its Cancel and on its tab with no padding at its sides (Shift+Tab each).
// And every kind of button, as it is and as it is pointed at (all of them at once), in a contrast theme too.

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
const url = `${server.resolvedUrls?.local[0]}tests/kit/pictures.html`;
const browser = await chromium.launch({ channel: "msedge", headless: true });

/** A picture of one part of the page. */
async function shot(page, part, name) {
  const path = `${out}\\${name}.png`;
  await page.locator(`[data-part='${part}']`).screenshot({ path, animations: "disabled" });
  console.log(path);
}

try {
  for (const look of ["light", "dark"]) {
    const page = await browser.newPage({ viewport: { width: 1160, height: 900 }, colorScheme: look, reducedMotion: "reduce" });
    await page.goto(url);
    await page.waitForSelector("html[data-ready]");
    const fold = page.locator("[data-part='form']");
    // (a wrong value typed: the box red, its reason as its tooltip)
    await fold.getByRole("textbox", { name: "Filter counts to try" }).fill("4 to 9");
    // (Tab from the box before "custom ↺": the ring on the tag)
    await fold.getByRole("textbox", { name: "Fit range (Hz) (to)" }).click();
    await fold.getByRole("textbox", { name: "Same sound below (dB)" }).click();
    await page.keyboard.press("Tab");
    await shot(page, "form", `kit-form-${look}`);
    await shot(page, "tight", `kit-tight-${look}`);
    for (const [name, locate] of [
      ["accent", (p) => p.getByRole("button", { name: "Calculate" })],
      ["tick", (p) => p.getByRole("checkbox", { name: "Tick box" })],
      ["flush", (p) => p.getByRole("button", { name: "Automatic" })],
    ]) {
      await page.locator("[data-part='ring']").click({ position: { x: 900, y: 10 } });
      await locate(page.locator("[data-part='ring']")).focus();
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Tab");
      await shot(page, "ring", `kit-ring-${name}-${look}`);
    }
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("DOM.enable");
    await cdp.send("CSS.enable");
    const { root } = await cdp.send("DOM.getDocument");
    const { nodeIds } = await cdp.send("DOM.querySelectorAll", { nodeId: root.nodeId, selector: ".pointed .btn" });
    for (const nodeId of nodeIds) await cdp.send("CSS.forcePseudoState", { nodeId, forcedPseudoClasses: ["hover"] });
    await shot(page, "buttons", `kit-buttons-${look}`);
    await page.emulateMedia({ forcedColors: "active" });
    await shot(page, "buttons", `kit-buttons-contrast-${look}`);
    await page.emulateMedia({ forcedColors: "none" });
    // (the window as it shows: the dialogs are in the page's top layer, over everything)
    const whole = async (name) => {
      const path = `${out}\\${name}.png`;
      await page.screenshot({ path, animations: "disabled" });
      console.log(path);
    };
    await page.evaluate(() => window.nestedDialogs());
    await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Shift+Tab");
    await page.keyboard.press("Enter");
    await whole(`kit-nested-${look}`);
    await page.keyboard.press("Shift+Tab");
    await whole(`kit-nested-cancel-${look}`);
    await page.keyboard.press("Shift+Tab");
    await whole(`kit-nested-tab-${look}`);
    await page.close();
  }
} finally {
  await browser.close();
  await server.close();
}
