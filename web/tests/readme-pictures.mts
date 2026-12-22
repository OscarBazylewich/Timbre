// The README's pictures docs\result.png and filters.png, taken from the test build with the sample curves: an EQ really
// calculated, and its filters. From web\, after `node tests/e2e/build.mts`: node tests/readme-pictures.mts
// (docs\devices.png is pictures\devices\usual-dark.png, which tests\devices\pictures.mjs takes)

import { readFileSync, readdirSync } from "node:fs";
import { join, resolve } from "node:path";
import type { Locator } from "playwright";
import { Run } from "./e2e/harness.mts";

const ROOT = resolve(import.meta.dirname, "../..");
const SAMPLES = join(ROOT, "samples");
const SIZE = [1280, 860];

/** The sample files of a folder whose names begin so, for the run's own folder. */
const given = (folder: string, begins = "") =>
  readdirSync(join(SAMPLES, folder))
    .filter((f) => f.startsWith(begins))
    .map((f) => [`given\\${f}`, readFileSync(join(SAMPLES, folder, f), "utf8")] as const);
const iem = given("measurements/Truthear GATe - B&K 5128, 10 seatings");
const target = given("targets", "Diffuse field 5128");

const run = await Run.start({
  files: {
    ...Object.fromEntries([...iem, ...target]),
    "studio\\data\\settings.json": JSON.stringify({
      page: "eq",
      theme: "dark",
      hotkey: "F13",
      onoff_hotkey: "F14",
    }),
    "studio\\data\\eq\\settings.json": JSON.stringify({ eq_app: "apo" }),
    "apo\\config\\config.txt": "Include: AutoEQ Studio\\switcher.txt\r\n",
  },
});
try {
  await run.call("stand_in_devices", { devices: [["{5}", "Headphones", "FiiO KA17"]], playing: "{5}" });
  await run.call("poll_now");
  const main = await run.window("main");
  const by = (name: string): Locator => main.locator(`[data-guide="${name}"]`);
  await main.emulateMedia({ colorScheme: "dark" });
  await run.call("win_resize", { label: "main", w: SIZE[0], h: SIZE[1] });
  for (const [kind, files] of [["target", target], ["measurement", iem]] as const) {
    await run.invoke(main, "files_add", { args: { paths: files.map(([f]) => join(run.session, f)), kind } });
  }
  await run.invoke(main, "win_tell", { args: { to: "main", message: { type: "InputsChanged" } } });
  await main.locator("[data-curve='meas']").waitFor({ state: "attached" });
  const picture = async (name: string) => {
    await main.mouse.move(2, 400);
    await main.evaluate(() => (document.activeElement as HTMLElement | null)?.blur());
    await main.locator("[data-bubble] .x").first().click({ timeout: 500 }).catch(() => {});
    await main.waitForTimeout(400);
    await main.screenshot({ path: join(ROOT, "docs", `${name}.png`) });
    console.log(`docs\\${name}.png`);
  };
  await by("calculate").click();
  await by("save-filters").waitFor({ timeout: 300_000 });
  await picture("result");
  await by("filters-fold").locator("summary").click();
  await picture("filters");
} finally {
  await run.stop();
}
