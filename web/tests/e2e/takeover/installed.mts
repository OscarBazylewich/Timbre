// The new app's installed test build used by its screens, for the trial of both installers (check's installer
// --try-back, rust\check\src\installer\trial\back.rs):
//
//     node installed.mts <the debugging address of the app's web view> <the trial's folder>
//
// The app was just installed over 1.7.17, whose left.json in the folder says what it showed: this app must show the
// same. Then something is changed in each of its files, and held.json says what this app shows. It is a release build:
// it has none of the e2e tests' commands. A line for each check; the exit code is 1 when one is wrong.

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";
import { type Page, chromium } from "playwright";
import { shownBy } from "./held.mts";

const [ws, folder] = process.argv.slice(2);
const DATA = join(folder, "home", "AppData", "Roaming", "AutoEQ Studio (test)");
const CACHE = join(folder, "home", "AppData", "Local", "AutoEQ Studio (test)", "cache");
const SAVED_AS = "Zurück “1.7.17” é 🎧";
const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 10_000): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 20));
  }
}
let failed = false;
function check(name: string, ok: boolean, detail: unknown = ""): void {
  console.log(ok ? `ok   ${name}` : `FAIL ${name}  (${JSON.stringify(detail).slice(0, 1500)})`);
  failed ||= !ok;
}

async function use(main: Page): Promise<void> {
  const by = (name: string) => main.locator(`[data-guide="${name}"]`);
  const tab = (name: string) => main.getByRole("tab", { name, exact: true }).click();
  const said = (words: string) => main.locator("[data-bubble='say'] .words", { hasText: words });
  const ask = <T,>(command: string, args: Record<string, unknown> = {}) =>
    main.evaluate(
      ([c, a]) => (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: unknown, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__.invoke(c, a),
      [command, { args }] as const,
    ) as Promise<T>;
  const lists = () => Object.keys(json(join(DATA, "eq", "listen.json")));

  const { lists: _names, ...left } = json(join(folder, "left.json"));
  let shown: Record<string, unknown> = {};
  await poll(async () => (shown = await shownBy(ask, lists())), (s) => isDeepStrictEqual(s, left));
  const other = Object.keys(left).filter((k) => !isDeepStrictEqual(shown[k], left[k]));
  check(
    "the installed new app shows what the installed 1.7.17 showed: devices, profiles, Settings, Features, Make an EQ, \
History, the EQs to compare",
    other.length === 0,
    other.map((k) => [k, shown[k], left[k]]),
  );

  const files = ["settings.json", ...["settings", "history", "listen"].map((n) => `eq\\${n}.json`)].map((n) => join(DATA, n));
  files.push(...["timing", "library"].map((n) => join(CACHE, `${n}.json`)), join(folder, "apo", "config", "AutoEQ Studio", "switcher.txt"));
  const before = files.map((f) => readFileSync(f, "utf8"));
  await tab("Devices");
  await main.locator(".list-row", { hasText: "Headset (EarPods)" }).click();
  await main.locator("label.radio", { hasText: "Night" }).click();
  await by("dev-rename").click();
  await main.getByRole("dialog", { name: "Rename the device" }).getByRole("textbox").fill("Meine “Buds” é 🎵");
  await main.keyboard.press("Enter");
  await main.locator(".list-row", { hasText: "Meine “Buds” é 🎵" }).waitFor();
  await tab("Profiles");
  await main.locator("tbody tr", { hasText: "Sliders" }).locator("[data-guide^='prof-rename:']").click();
  await main.locator("dialog[open]").getByRole("textbox").fill("Schieber “neu”: é/🎚");
  await main.keyboard.press("Enter");
  await main.locator("tbody tr", { hasText: "Schieber" }).waitFor();

  await tab("Make an EQ");
  await main.getByRole("tab", { name: "Automatic" }).click();
  const counts = by("box:best_fit.filter_counts");
  if (!(await counts.isVisible())) await by("eq-settings").locator("summary").first().click();
  await counts.fill("1-14");
  await counts.press("Enter");
  await poll(() => json(join(DATA, "eq", "settings.json")).best_fit.filter_counts.length, (n) => n === 14);
  await by("calculate").click();
  await by("save-filters").waitFor({ timeout: 120_000 });
  await by("file-name").fill(SAVED_AS);
  await by("save-filters").click();
  await said("Saved ").waitFor();
  await main.locator("[data-bubble='say'] .x").click();
  await main.locator("[data-bubble='say']").waitFor({ state: "detached" });
  await by("keep-to-compare").click();
  await said("Added ").waitFor();
  writeFileSync(join(folder, "home", "Downloads", "Nouveau ß.txt"), readFileSync(join(folder, "home", "Downloads", "Kurven é", "Found ä L.txt")));
  await ask("lib_scan", { force: true });
  const same = () => files.filter((f, i) => existsSync(f) && readFileSync(f, "utf8") === before[i]);
  const kept = await poll(same, (k) => k.length === 0);
  check("the installed new app writes each of them once something is changed, the run times too", kept.length === 0, kept);
  writeFileSync(join(folder, "held.json"), JSON.stringify({ ...(await shownBy(ask, lists())), saved_as: SAVED_AS }));
}

const browser = await chromium.connectOverCDP(ws, { noDefaults: true, artifactsDir: join(folder, "playwright"), timeout: 30_000 });
try {
  const ready = async () => {
    for (const page of browser.contexts()[0].pages()) {
      const d = await page.evaluate(() => ({ ...document.documentElement.dataset })).catch(() => ({}) as DOMStringMap);
      if (d.window === "main" && d.ready === "1") return page;
    }
  };
  const main = await poll(ready, (p) => p !== undefined, 30_000);
  if (!main) throw new Error("the main window's page isn't ready");
  main.setDefaultTimeout(10_000);
  await use(main);
} catch (e) {
  check("the installed new app was used by its screens", false, String(e));
} finally {
  // (only the connection: the app goes on)
  await browser.close();
}
process.exit(failed ? 1 : 0);
