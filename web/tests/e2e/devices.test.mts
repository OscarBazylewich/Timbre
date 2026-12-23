// Devices and Profiles on the test build (W2): the two screens over the one Studio, whose Equalizer APO folder is the
// session's own: an EQ chosen and Off written to its switcher.txt, a device and a profile renamed, a device and a
// device's profile removed and put back (Undo's button, Ctrl+Z), a profile deleted after its question, files imported,
// a change from outside shown by the poll, and the commands called with nothing. One start of the test build.

import { existsSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "./harness.mts";

const KEY = "Headset|EarPods";
const OLD = "Headphones|Old dongle";
const INCLUDE = "Include: AutoEQ Studio\\switcher.txt\r\n";
const eq = (gain: number) => `Preamp: ${-gain} dB\r\nFilter 1: ON PK Fc 1000 Hz Gain ${gain} dB Q 1\r\n`;

let run: Run;
let main: Page;

before(async () => {
  run = await Run.start({
    files: {
      "studio\\data\\settings.json": JSON.stringify({
        page: "devices",
        hotkey: "F13",
        onoff_hotkey: "F14",
        match_off_level: false,
        profiles: { p1: { name: "Day", file: "Day.txt" }, p2: { name: "Night", file: "Night.txt" } },
        devices: {
          [KEY]: { label: "Headset (EarPods)", guids: ["{5}"], profiles: ["p1", "p2"], active: "p1" },
          [OLD]: { label: "Headphones (Old dongle)", guids: ["{6}"], profiles: ["p2"], active: "p2" },
        },
      }),
      "apo\\config\\config.txt": INCLUDE,
      "apo\\config\\AutoEQ Studio\\profiles\\Day.txt": eq(3),
      "apo\\config\\AutoEQ Studio\\profiles\\Night.txt": eq(5),
      "eqs\\Imported.txt": eq(2),
      "eqs\\Not an EQ.txt": "Nothing of an EQ\r\n",
    },
  });
  await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
  await run.call("poll_now");
  main = await run.window("main");
});

after(async () => {
  await run?.stop();
});

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

const config = (...p: string[]) => join(run.session, "apo", "config", ...p);
/** What Equalizer APO reads of the app in the session's folder. */
const switcher = () => {
  const path = config("AutoEQ Studio", "switcher.txt");
  return existsSync(path) ? readFileSync(path, "utf8") : "";
};
/** switcher.txt's EQ of each device, by its comment line. */
const playing = () => [...switcher().matchAll(/^# (.+): (.+?)\r\nDevice: /gm)].map((m) => `${m[1]}: ${m[2]}`);
const files = () => readdirSync(config("AutoEQ Studio", "profiles")).sort();
const by = (name: string) => main.locator(`[data-guide="${name}"]`);
const rows = () => main.locator(".list-row").allInnerTexts();
const said = (p: Page) => p.locator("[data-bubble='say'] .words");
const names = async () => (await main.locator("tbody tr td:first-child").allInnerTexts()).map((t) => t.trim());
const tab = (name: string) => main.getByRole("tab", { name, exact: true }).click();
const undo = () => main.locator("[data-bubble='say'] .undo");
/** The files and settings a command could change. */
const all = () => JSON.stringify([switcher(), readFileSync(config("config.txt"), "utf8"), files(), readFileSync(join(run.session, "studio", "data", "settings.json"), "utf8")]);

describe("Devices and Profiles", () => {
  it("an EQ chosen, and Off, are written to the session's Equalizer APO folder", async () => {
    const c = new Checks("devices: an EQ chosen, and Off, are written to the session's Equalizer APO folder");
    // (the stand-in devices came after the window opened: the first one of the list was chosen till then)
    await main.locator(".list-row", { hasText: "Headset" }).click();
    const card = await poll(() => main.locator("h2").innerText(), (t) => t === "Headset (EarPods)");
    await by("dev-profile:p2").click();
    const night = await poll(playing, (p) => p.includes("Headset (EarPods): Night"));
    const included = switcher().includes("Include: profiles\\Night.txt");
    await by("dev-off").click();
    const off = await poll(playing, (p) => p.includes("Headset (EarPods): off"));
    const row = await poll(rows, (r) => r[0].includes("EQ off"));
    c.check(
      "SH-DV-13: a profile's round button and Off write switcher.txt in the \
session's own Equalizer APO folder, and the list says the EQ",
      card === "Headset (EarPods)" && night.includes("Headset (EarPods): Night") && included && off.includes("Headset (EarPods): off") && row[0].includes("EQ off"),
      { card, night, included, off, row },
    );
    await by("dev-profile:p1").click();
    await poll(playing, (p) => p.includes("Headset (EarPods): Day"));
    c.done();
  });

  it("a device renamed", async () => {
    const c = new Checks("devices: a device renamed");
    await by("dev-rename").click();
    const box = main.getByRole("dialog", { name: "Rename the device" });
    await box.getByRole("textbox").fill("My dongle");
    await main.keyboard.press("Enter");
    const title = await poll(() => main.locator("h2").innerText(), (t) => t === "My dongle");
    const under = await main.locator(".who p").innerText();
    c.check("SH-DV-08: Rename gives the device your name, Windows' name under it", title === "My dongle" && under === "Active · Windows name: Headset (EarPods)", { title, under });
    c.done();
  });

  it("a connected device stays; one that is away is removed, and Undo puts it back", async () => {
    const c = new Checks("devices: a connected device stays; one that is away is removed, and Undo puts it back");
    const before = await rows();
    await by("dev-remove").click();
    const why = await main.locator("[data-bubble='tell'] .words").innerText();
    await main.locator(".list-row", { hasText: "Old dongle" }).click();
    await poll(() => main.locator("h2").innerText(), (t) => t.includes("Old dongle"));
    await by("dev-remove").click();
    await undo().waitFor();
    const [less, words, gone] = [await rows(), await said(main).innerText(), playing()];
    await undo().click();
    const back = await poll(rows, (r) => r.length === before.length);
    const plays = await poll(playing, (p) => p.length === 2);
    c.check(
      "SH-DV-09, SH-DV-10, SH-DV-11: Remove tells at the button why a connected device stays; one that is away goes from the \
list and from switcher.txt, and Undo puts it back as it was",
      why.trim() === "Disconnect this device before removing it" &&
        less.length === 1 &&
        words.trim() === "Removed “Headphones (Old dongle)” from Devices." &&
        gone.join() === "Headset (EarPods): Day" &&
        JSON.stringify(back) === JSON.stringify(before) &&
        plays.includes("Headphones (Old dongle): Night"),
      { why, less, words, gone, before, back, plays },
    );
    await main.locator(".list-row", { hasText: "My dongle" }).click();
    await poll(() => main.locator("h2").innerText(), (t) => t === "My dongle");
    c.done();
  });

  it("a device's profile taken off comes back by Undo's button and by Ctrl+Z", async () => {
    const c = new Checks("devices: a device's profile taken off comes back by Undo's button and by Ctrl+Z");
    const seen: unknown[] = [];
    for (const how of ["button", "keys"]) {
      await by("dev-eq-remove:p1").click();
      await undo().waitFor();
      const off = await poll(playing, (p) => p.includes("Headset (EarPods): off"));
      const words = (await said(main).innerText()).trim();
      if (how === "button") await undo().click();
      else await main.keyboard.press("Control+z");
      const on = await poll(playing, (p) => p.includes("Headset (EarPods): Day"));
      await undo().waitFor({ state: "detached" });
      // (switcher.txt is written before the page has drawn it)
      const guides = () => main.locator("[data-guide^='dev-profile:']").evaluateAll((l) => l.map((e) => (e as HTMLElement).dataset.guide));
      const order = await poll(guides, (g) => g.length === 2);
      seen.push([off[0], words, on[0], order.join()]);
    }
    const want = ["Headset (EarPods): off", "Removed “Day” from Headset (EarPods)", "Headset (EarPods): Day", "dev-profile:p1,dev-profile:p2"];
    c.check(
      "SH-DV-18, SH-MS-02: a profile's Remove takes it off the device and says so with Undo; Undo, by its button and \
by Ctrl+Z, puts it back in its place, playing",
      JSON.stringify(seen) === JSON.stringify([want, want]),
      seen,
    );
    c.done();
  });

  it("a change from outside shows with the poll", async () => {
    const c = new Checks("devices: a change from outside shows with the poll");
    await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"], ["{7}", "Speakers", "Realtek"]], playing: "{7}" });
    await run.call("poll_now");
    const now = await poll(rows, (r) => r.length === 3 && r.some((x) => x.includes("Speakers") && x.includes("Active")));
    const still = await main.locator("h2").innerText();
    // (the focus isn't taken by the redraw)
    await by("dev-rename").focus();
    writeFileSync(config("config.txt"), "Preamp: 0 dB\r\n");
    await run.call("poll_now");
    await main.locator("[data-bar='banner']").waitFor();
    const focus = await main.evaluate(() => (document.activeElement as HTMLElement).dataset.guide);
    writeFileSync(config("config.txt"), INCLUDE);
    await run.call("poll_now");
    await main.locator("[data-bar='banner']").waitFor({ state: "detached" });
    c.check(
      "SH-WN-07: a device connected and played on outside the app shows by itself, the device chosen stays chosen, and \
a change of config.txt leaves the focus where it was",
      now.length === 3 && now.some((r) => r.includes("Headset") || r.includes("My dongle")) && still === "My dongle" && focus === "dev-rename",
      { now, still, focus },
    );
    c.done();
  });

  it("a profile is renamed in the table with its file, and deleted after its question", async () => {
    const c = new Checks("profiles: a profile is renamed in the table with its file, and deleted after its question");
    await tab("Profiles");
    await poll(names, (n) => n.length === 2);
    await main.locator("tbody [data-name]", { hasText: "Day" }).dblclick();
    await by("prof-name").fill("Morning");
    await main.keyboard.press("Enter");
    const renamed = await poll(names, (n) => n.includes("Morning"));
    const [there, plays] = [files(), await poll(playing, (p) => p.includes("Headset (EarPods): Morning"))];
    await by("prof-delete:p2").click();
    const box = main.getByRole("dialog", { name: "Delete" });
    const asked = await box.locator("p").allInnerTexts();
    await box.getByRole("button", { name: "Cancel" }).click();
    const kept = files();
    await by("prof-delete:p2").click();
    await box.getByRole("button", { name: "Delete", exact: true }).click();
    const left = await poll(names, (n) => n.length === 1);
    const [after, off] = [files(), await poll(playing, (p) => p.includes("Headphones (Old dongle): off"))];
    c.check(
      "SH-PR-06, SH-PR-07: a name typed in the table renames the profile, its file and what switcher.txt loads",
      renamed.join() === "Morning,Night" && there.join() === "Morning.txt,Night.txt" && plays.includes("Headset (EarPods): Morning"),
      { renamed, there, plays },
    );
    c.check(
      "SH-PR-09: Delete asks first and Cancel keeps the profile; Delete takes the profile, its file and its place on \
every device",
      asked[0] === "Delete “Night” and its file?" &&
        asked[1]?.startsWith("This also removes it from ") &&
        kept.length === 2 &&
        left.join() === "Morning" &&
        after.join() === "Morning.txt" &&
        off.includes("Headphones (Old dongle): off"),
      { asked, kept, left, after, off },
    );
    c.done();
  });

  it("files imported become profiles, and those refused are said", async () => {
    const c = new Checks("profiles: files imported become profiles, and those refused are said");
    const paths = ["Imported.txt", "Not an EQ.txt"].map((f) => join(run.session, "eqs", f));
    // (Windows' own file dialog never opens: the page's request for it is answered here. Seen first with a command that
    // shows nothing: a request that went another way would open the dialog)
    const stood = await main.evaluate(async (chosen) => {
      const real = window.fetch;
      let seen = 0;
      window.fetch = (to, o) => {
        const what = decodeURIComponent(String(to));
        if (what.endsWith("sw_profiles")) seen++;
        if (!what.endsWith("plugin:dialog|open")) return real(to, o);
        const headers = { "Tauri-Response": "ok", "content-type": "application/json" };
        return Promise.resolve(new Response(JSON.stringify(chosen), { headers }));
      };
      const tauri = (window as unknown as { __TAURI_INTERNALS__: { invoke: (c: string, a: unknown) => Promise<unknown> } }).__TAURI_INTERNALS__;
      await tauri.invoke("sw_profiles", { args: {} });
      // (the page may ask for its own list in between)
      return seen >= 1;
    }, paths);
    if (!stood) throw new Error("Windows' file dialog has no stand-in here");
    await by("prof-import").click();
    const box = main.getByRole("dialog", { name: "Import EQ files" });
    const words = await box.locator(".words").innerText();
    await main.keyboard.press("Escape");
    const now = await poll(names, (n) => n.length === 2);
    c.check(
      "SH-PR-10: Import EQ files copies each file to the session's profiles folder; a file that is no EQ is listed with \
why",
      now.join() === "Imported,Morning" && files().join() === "Imported.txt,Morning.txt" && words.startsWith("Not an EQ.txt: ") && !words.includes("Imported"),
      { now, files: files(), words },
    );
    c.done();
  });

  it("the commands called with nothing change nothing", async () => {
    const c = new Checks("devices: the commands called with nothing change nothing");
    const before = all();
    const answers: Record<string, unknown> = {};
    const COMMANDS = [
      ...["sw_devices", "sw_set_active", "sw_rename_device", "sw_remove_device", "sw_restore_device", "sw_add_to_device"],
      ...["sw_remove_from_device", "sw_check", "sw_profiles", "sw_import_profiles", "sw_rename_profile", "sw_delete_profile"],
    ];
    for (const name of COMMANDS) answers[name] = await run.attempt(main, name, { args: {} });
    const words = JSON.stringify(answers);
    c.check(
      "commands: each command of Devices and Profiles called with no arguments answers, and no file, profile, device or \
setting is changed or deleted",
      all() === before && !/not built yet|invalid args|state not managed/i.test(words),
      { same: all() === before, answers },
    );
    c.done();
  });

  it("the run ends cleanly", async () => {
    const c = new Checks("devices: the run ends cleanly");
    endChecks(c, await run.stop());
    c.done();
  });
});
