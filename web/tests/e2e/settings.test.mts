// Settings on the test build (W3): what its commands change is this run's own (first of all, before anything is
// changed), a call with nothing in it changes nothing, each switch and hotkey is saved and kept at a new start, Set up
// adds AutoEQ Studio to a stand-in Equalizer APO that lacks it and Remove takes it out, a backup is saved, read and put
// back, and your files move to another folder, each with the restart asked for, also when the main window is closed
// instead of its last box. Four starts of the test build: the second one opens on the settings that the first one saved.
// Windows' file dialogs are stood in for in the page before the first click.

import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { basename, dirname, join, relative } from "node:path";
import { after, before, describe, it } from "node:test";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks, inside } from "./harness.mts";

const KEY = "Headset|EarPods";
const EQ = "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n";
const CONFIG = "Preamp: -6 dB\r\nInclude: Bass.txt\r\n# Include: Treble.txt\r\n";
const [F15, F16] = [0x7e, 0x7f];
/** How long the test build keeps the closed main window's web view (30 s in the app). */
const LIFE_MS = 1000;

interface App {
  offline: boolean;
  notify: boolean;
  autostart: boolean;
  hotkey: string;
  hotkey_note: string;
  onoff_hotkey: string;
  onoff_matched: boolean;
  profiles_matched: boolean;
  files_folder: string;
  files_custom: boolean;
  documents: string;
  features: { mode: string; on: string[]; defaults: boolean };
  apo: { found: boolean; linked: boolean; config: string | null };
}
interface StandIns {
  real: boolean;
  asked: string[];
}

let run: Run;
let main: Page;
/** What the first start leaves for the second. */
let saved = "";
let config = "";

const SETTINGS = "studio\\data\\settings.json";
const at = (path: string) => join(run.session, path);
const read = (path: string) => readFileSync(at(path), "utf8");
const settings = () => JSON.parse(read(SETTINGS));
const app = () => run.invoke<App>(main, "app_state", { args: { probe: false } });
const standIns = () => run.call<StandIns>("stand_ins");
const ctl = (name: string) => main.locator(`[data-guide='${name}']`);
const dialog = () => main.locator("dialog[open]").last();
const words = async (what: { innerText(): Promise<string> }) => (await what.innerText()).replace(/\s+/g, " ").trim();

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** Each file under a folder of the run with its bytes, by its path. */
function files(folder: string, out: Record<string, string> = {}): Record<string, string> {
  if (!existsSync(folder)) return out;
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (statSync(path).isDirectory()) files(path, out);
    else out[relative(run.session, path)] = readFileSync(path).toString("base64");
  }
  return out;
}
/** What these commands could change: the settings, Equalizer APO's folder, your files and Documents (never the web
 * view's own folders, which change by themselves). */
const everything = () => ({
  [SETTINGS]: read(SETTINGS),
  ...files(at("apo")),
  ...files(at("home\\Documents")),
  ...files(at("studio\\Targets")),
});

interface Picked {
  cmd: string;
  options: Record<string, unknown>;
}
interface Pickers {
  answers: Record<string, string | null>;
  picked: Picked[];
}

/** Windows' file dialogs stood in for in the page: every call of theirs is answered here and never reaches Windows
 * (Tauri's invoke can't be replaced; it sends each call with the page's fetch). */
async function standInPickers(): Promise<void> {
  await main.evaluate(() => {
    const w = window as unknown as { pickers: Pickers };
    w.pickers = { answers: {}, picked: [] };
    const real = window.fetch;
    window.fetch = (input, init) => {
      const cmd = decodeURIComponent(new URL(String(input instanceof Request ? input.url : input), location.href).pathname.slice(1));
      if (!cmd.startsWith("plugin:dialog|")) return real(input, init);
      const name = cmd.slice("plugin:dialog|".length);
      w.pickers.picked.push({ cmd: name, options: JSON.parse(String(init?.body ?? "{}")).options ?? {} });
      const answer = name === "ready" ? "a stand-in" : (w.pickers.answers[name] ?? null);
      return Promise.resolve(
        new Response(JSON.stringify(answer), { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } }),
      );
    };
  });
  // (a dialog command that doesn't exist: without the stand-in the plugin refuses it, and nothing opens)
  const { ok } = await run.attempt(main, "plugin:dialog|ready");
  if (ok !== "a stand-in") throw new Error("Windows' file dialogs aren't stood in for");
  await pickers({});
}
const pickers = (answers: Record<string, string | null>) =>
  main.evaluate((given) => {
    (window as unknown as { pickers: Pickers }).pickers = Object.assign((window as unknown as { pickers: Pickers }).pickers, {
      answers: given,
      picked: [],
    });
  }, answers);
const picked = () => main.evaluate(() => (window as unknown as { pickers: Pickers }).pickers.picked);

/** What this PC's own Start with Windows runs (read, never written). */
function realRunKey(): string {
  return execFileSync("reg", ["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run"], {
    encoding: "utf8",
    windowsHide: true,
  });
}

async function start(text: string, apoConfig: string, env: Record<string, string> = {}, shows = "hotkey"): Promise<void> {
  // (a run that a failed check left open)
  await run?.stop();
  run = await Run.start({
    env,
    files: {
      [SETTINGS]: text,
      "apo\\config\\config.txt": apoConfig,
      "apo\\config\\Bass.txt": EQ,
      "apo\\config\\Treble.txt": EQ,
      // (only its name is looked at: starting it is a stand-in's)
      "apo\\DeviceSelector.exe": "",
    },
  });
  main = await run.window("main");
  await standInPickers();
  await run.call("stand_in_devices", { devices: [["{5}", "Headset", "EarPods"]], playing: "{5}" });
  await run.call("poll_now");
  await (shows === "hotkey" ? ctl(shows) : main.locator(shows)).waitFor();
}

before(async () => {
  await start(
    JSON.stringify({ page: "settings", hotkey: "F13", onoff_hotkey: "F14", devices: { [KEY]: { name: "Headset", conn: "EarPods", profiles: [] } } }),
    CONFIG,
  );
});

after(async () => {
  await run?.stop();
});

describe("Settings", () => {
  it("everything that its commands change is this run's own", async () => {
    const c = new Checks("settings: everything that its commands change is this run's own");
    const s = await standIns();
    const places = await run.call<Record<string, unknown> & { apo: [string, string] }>("places");
    const state = await app();
    const paths = [
      ...["data", "settings", "root", "default_files", "downloads", "eq_switcher_settings", "temp"].map((k) => places[k] as string),
      ...places.apo,
      state.apo.config!,
      state.files_folder,
      state.documents,
    ];
    c.check(
      "settings: before anything is changed: every part that reaches this PC is a stand-in (the registry of Start with \
Windows, the hotkeys, the programs opened), and Equalizer APO's folder, your files, Documents, the settings and EQ \
Switcher's are in this run's own folder",
      s.real === false && s.asked.length === 0 && places.test_build === true && paths.every((p) => inside(p, run.session)),
      { s, outside: paths.filter((p) => !inside(p, run.session)) },
    );
    const before = realRunKey();
    const on = await run.invoke<{ on: boolean; error: string | null }>(main, "app_set_autostart", { args: { on: true } });
    const ticked = (await app()).autostart;
    const during = realRunKey();
    await run.invoke(main, "app_set_autostart", { args: { on: false } });
    c.check(
      "settings: Start with Windows switched on and off in the test build: its app_state says what the stand-in registry \
then holds, and this PC's own Run key never has a line of the test build",
      on.on &&
        ticked &&
        on.error === null &&
        !(await app()).autostart &&
        [before, during, realRunKey()].every((t) => !t.includes("target\\debug") && !t.includes(run.session)),
      { on, ticked },
    );
    c.done();
  });

  it("a call with nothing in it changes nothing", async () => {
    const c = new Checks("settings: a call with nothing in it changes nothing");
    const missing: Record<string, string> = {
      app_set_notify: "on",
      app_set_autostart: "on",
      app_set_hotkey: "which",
      sw_set_matched: "which",
      files_folder_check: "folder",
      files_folder_count: "folder",
      files_folder_change: "folder",
      features_set: "mode",
      apo_add: "files",
      apo_open: "what",
      backup_save: "path",
      backup_read: "path",
      backup_restore: "path",
    };
    const was = [everything(), await app(), await standIns()];
    const answers: Record<string, unknown> = {};
    for (const name of Object.keys(missing)) answers[name] = (await run.attempt(main, name, { args: {} })).error;
    const now = [everything(), await app(), await standIns()];
    c.check(
      "settings: each command that needs something says what is missing, and no file, setting, registry value, hotkey \
or program changed or opened",
      Object.entries(missing).every(([n, field]) => JSON.stringify(answers[n]) === JSON.stringify({ kind: "missing", field })) &&
        JSON.stringify(was) === JSON.stringify(now),
      { answers, changed: Object.keys(now[0]).filter((k) => (now[0] as Record<string, string>)[k] !== (was[0] as Record<string, string>)[k]) },
    );
    // (these take nothing: what they do on a config.txt without AutoEQ Studio, and on a files' folder that is there)
    const removed = await run.attempt(main, "apo_remove", { args: {} });
    const info = await run.attempt(main, "apo_setup_info", { args: {} });
    c.check(
      "settings: Remove AutoEQ Studio from APO on a config.txt without it leaves every line as it was, and Set up's \
question only reads",
      removed.error === undefined && info.error === undefined && read("apo\\config\\config.txt") === CONFIG,
      { removed, info, config: read("apo\\config\\config.txt") },
    );
    c.done();
  });

  it("each switch and hotkey is saved at once", async () => {
    const c = new Checks("settings: each switch and hotkey is saved at once");
    for (const name of ["notify", "offline", "onoff-matched", "profiles-matched"]) await ctl(name).click();
    const state = await poll(app, (a) => a.profiles_matched && a.offline);
    const kept = await poll(settings, (s) => s.profiles_matched === true);
    c.check(
      "SH-SE-02, SH-SE-03: the notification, Offline and both Match loudness boxes: each click is in app_state \
and in settings.json",
      !state.notify && state.offline && !state.onoff_matched && state.profiles_matched &&
        kept.notify === false && kept.offline === true && kept.onoff_matched === false,
      { state, kept },
    );
    await run.call("activate", { label: "main" });
    await ctl("hotkey").click();
    const got = await run.call<string>("post_key", { vk: F15 });
    const next = await poll(() => settings().hotkey, (k) => k === "F15");
    await ctl("onoff-hotkey").click();
    await run.call<string>("post_key", { vk: F16 });
    const onoff = await poll(() => settings().onoff_hotkey, (k) => k === "F16");
    c.check(
      "SH-SE-04, SH-HG-03: a key pressed in each hotkey box, from Windows to the page, is its hotkey, saved",
      got.startsWith("main") && next === "F15" && onoff === "F16" && (await ctl("hotkey").inputValue()) === "F15",
      { got, next, onoff },
    );
    await ctl("features").click();
    await main.getByRole("option", { name: "Simple", exact: true }).click();
    const features = await poll(() => settings().features, (f) => f?.mode === "simple");
    c.check("SH-FE-01: Features' selection is saved", features?.mode === "simple" && features.defaults === true, features);
    c.done();
  });

  it("Set up adds AutoEQ Studio to an Equalizer APO that lacks it, and Remove takes it out", async () => {
    const c = new Checks("settings: Set up adds AutoEQ Studio to an Equalizer APO that lacks it, and Remove takes it out");
    await ctl("apo-add").click();
    const shown = await words(dialog().locator(".win-body"));
    c.check(
      "SH-SU-01 to 05: the dialog shows config.txt's lines that are on, and its EQ files, on and off, each ticked",
      ["Preamp: -6 dB", "Include: Bass.txt", "Bass.txt", "Treble.txt", "The enabled EQ file becomes the active EQ for Headset"].every((w) => shown.includes(w)) &&
        (await dialog().locator("input:not(:checked)").count()) === 0,
      shown,
    );
    await ctl("setup-file-2").click();
    await ctl("setup-add").click();
    await ctl("apo-remove").waitFor();
    config = read("apo\\config\\config.txt");
    const backup = existsSync(at("apo\\config\\config.txt.autoeq-studio-backup")) ? read("apo\\config\\config.txt.autoeq-studio-backup") : "";
    const s = settings();
    const device = s.devices[KEY];
    const names = Object.values(s.profiles as Record<string, { name: string }>).map((p) => p.name);
    c.check(
      "SH-SU-06: Add to APO saves config.txt's backup, adds its one line, turns the others off, and makes the ticked \
file a profile that is the playing device's active EQ",
      backup === CONFIG &&
        /^Include: AutoEQ Studio\\switcher\.txt\r?$/m.test(config) &&
        !/^(Preamp|Include: Bass)/m.test(config) &&
        names.join() === "Bass" &&
        device.profiles.length === 1 &&
        device.active === device.profiles[0] &&
        read("apo\\config\\AutoEQ Studio\\switcher.txt").includes("Bass.txt"),
      { config, backup, names, device },
    );
    c.check(
      "SH-SE-06, SH-SE-10: the card then says that Equalizer APO loads AutoEQ Studio, and Remove has the focus",
      (await words(main.locator(".state"))).includes("Connected to Equalizer APO") &&
        (await poll(() => main.evaluate(() => (document.activeElement as HTMLElement)?.dataset.guide), (g) => g === "apo-remove")) === "apo-remove",
      await words(main.locator(".state")),
    );
    await ctl("apo-remove").click();
    await ctl("talk-yes").click();
    await ctl("apo-add").waitFor();
    const after = read("apo\\config\\config.txt");
    const kept = existsSync(at("apo\\config\\AutoEQ Studio\\profiles"));
    c.check(
      "SH-SE-09: Remove AutoEQ Studio from APO, once its question is answered Yes, takes its line out and turns the \
others on again; the profiles stay",
      after === CONFIG && kept,
      { after, kept },
    );
    c.done();
  });

  it("the folders and the Configurator open", async () => {
    const c = new Checks("settings: the folders and the Configurator open");
    const before = (await standIns()).asked.length;
    await ctl("apo-folder").click();
    // (two asked at once may reach Windows in either order)
    await poll(standIns, (s) => s.asked.length === before + 1);
    await ctl("files-open").click();
    const { asked } = await poll(standIns, (s) => s.asked.length === before + 2);
    await ctl("apo-configurator").click();
    const started = (await poll(standIns, (s) => s.asked.length === before + 3)).asked.at(-1)!;
    c.check(
      "SH-SE-07, SH-SE-11: Equalizer APO's config folder and your files' folder are asked of Windows (a stand-in here), and \
your files' folder is there",
      asked.length === before + 2 && asked.at(-2)!.includes("config") && existsSync((await app()).files_folder),
      asked,
    );
    c.check(
      "SH-SE-08, SW-008: Open APO's Configurator asks Windows to start the one in Equalizer APO's folder (a stand-in here)",
      started.includes("DeviceSelector.exe") && started.includes(basename(run.session)),
      started,
    );
    c.done();
  });

  it("a backup is saved, read and put back, and the app starts again", async () => {
    const c = new Checks("settings: a backup is saved, read and put back, and the app starts again");
    const state = await app();
    const target = join(state.files_folder, "Targets", "My target.csv");
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, "frequency,raw\n20,0\n20000,0\n");
    const zip = at("my backup.zip");
    await pickers({ save: zip, open: zip });
    saved = read(SETTINGS);
    await ctl("backup-save").click();
    const said = await poll(async () => ((await main.locator(".bubble .words").count()) ? words(main.locator(".bubble .words").first()) : ""), (t) => t.startsWith("Saved"));
    const asked = (await picked())[0];
    c.check(
      "SH-SE-14: Save a backup asks where, starting in Documents with a name of today's date, and says what is in it",
      /^Saved \d+ files \(1 profile\) to /.test(said) &&
        existsSync(zip) &&
        asked.cmd === "save" &&
        /\\AutoEQ Studio backup \d{4}-\d\d-\d\d\.zip$/.test(asked.options.defaultPath as string) &&
        inside(asked.options.defaultPath as string, run.session),
      { said, asked },
    );
    // (changed after it: the notification, and your target)
    await ctl("notify").click();
    await poll(settings, (s) => s.notify === true);
    writeFileSync(target, "frequency,raw\n20,9\n20000,9\n");
    await ctl("backup-load").click();
    await ctl("talk-yes").waitFor();
    const question = await words(dialog().locator(".win-body"));
    await ctl("talk-yes").click();
    await ctl("talk-ok").waitFor();
    const restored = await words(dialog().locator(".win-body"));
    const now = settings();
    c.check(
      "SH-SE-15: Load a backup says what is in it and asks; Yes puts back the settings and your files, with what was \
there saved first",
      /^Restore backup from .+ \(\d+ files, 1 profile\)\? This replaces your current settings/.test(question) &&
        /^Restored \d+ files\. Your previous data was backed up to .+\. AutoEQ Studio will now restart\.$/.test(restored) &&
        now.notify === false &&
        now.hotkey === "F15" &&
        readFileSync(target, "utf8").includes("20,0"),
      { question, restored, notify: now.notify },
    );
    // (the page behind the box can't be used: nothing is saved over what was put back)
    const covered = await main.evaluate(() => {
      const r = document.querySelector("[data-guide='notify']")!.getBoundingClientRect();
      const top = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
      return document.querySelector("dialog[open]")?.matches(":modal") === true && top?.closest("dialog") !== null;
    });
    await ctl("talk-ok").click();
    const again = await run.logLine((l) => l.startsWith("The app starts again"));
    await run.logLine((l) => l === "AutoEQ Studio ended");
    const end = settings();
    c.check(
      "SH-ST-20: OK starts the app again, with its window (a new copy asked of Windows, a stand-in here), then this copy \
quits, and writes nothing over what was put back",
      covered && again === "The app starts again, with its window" && end.notify === false && end.hotkey === "F15",
      { covered, again, end },
    );
    endChecks(c, await run.stop(true));
    c.done();
  });

  it("a new start shows every switch as it was left, and your files move to another folder", async () => {
    const c = new Checks("settings: a new start shows every switch as it was left, and your files move to another folder");
    const s = JSON.parse(saved);
    await start(saved, config || CONFIG);
    const shown = await Promise.all(["notify", "offline", "onoff-matched", "profiles-matched"].map((n) => ctl(n).isChecked()));
    const keys = await Promise.all(["hotkey", "onoff-hotkey"].map((n) => ctl(n).inputValue()));
    const features = await words(ctl("features").locator(".t.shown"));
    c.check(
      "settings: each switch, both hotkeys and Features are kept after a new start",
      JSON.stringify([shown, keys, features]) === JSON.stringify([[false, true, false, true], ["F15", "F16"], "Simple"]),
      { shown, keys, features, s },
    );
    const from = (await app()).files_folder;
    const to = at("moved files");
    for (const [folder, name] of [["Targets", "My target.csv"], ["Measurements", "My headphone.csv"]]) {
      mkdirSync(join(from, folder), { recursive: true });
      writeFileSync(join(from, folder, name), "frequency,raw\n20,0\n20000,0\n");
    }
    mkdirSync(join(to, "Targets"), { recursive: true });
    writeFileSync(join(to, "Targets", "My target.csv"), "another\n");
    await pickers({ open: null });
    await ctl("files-change").click();
    const cancelled = await poll(picked, (p) => p.length === 1);
    const cancelledSaid = await main.locator("dialog[open]").count();
    await pickers({ open: to });
    await ctl("files-change").click();
    await ctl("talk-move").waitFor();
    const question = await words(dialog().locator(".win-body"));
    await ctl("talk-move").click();
    await ctl("talk-ok").waitFor();
    const moved = await words(dialog().locator(".win-body"));
    c.check(
      "SH-SE-13, EW-Y06, EW-Y07: Change asks for a folder from the one in use on; cancelled, it does nothing; Move and start again \
moves your files, and one of the same name is kept beside the other",
      cancelledSaid === 0 &&
        cancelled[0].options.directory === true &&
        cancelled[0].options.defaultPath === from &&
        /^Move \d+ files to .+moved files\? Existing files won't be overwritten\./.test(question) &&
        /^Moved \d+ files to .+moved files\. 1 had duplicate names and was renamed with \(2\) to keep both copies\.$/.test(moved) &&
        readFileSync(join(to, "Targets", "My target.csv"), "utf8") === "another\n" &&
        existsSync(join(to, "Targets", "My target (2).csv")) &&
        existsSync(join(to, "Measurements", "My headphone.csv")) &&
        !existsSync(join(from, "Targets", "My target.csv")) &&
        settings().files_folder === to,
      { question, moved, cancelled, to: files(to) },
    );
    await ctl("talk-ok").click();
    const again = await run.logLine((l) => l.startsWith("The app starts again"));
    await run.logLine((l) => l === "AutoEQ Studio ended");
    c.check("EW-Y07: then the app starts again", again === "The app starts again, with its window", again);
    endChecks(c, await run.stop(true));
    c.done();
  });

  /** The app starts again by itself, once, in the tray (its window was closed), and this copy ends. */
  async function againInTheTray(): Promise<{ lines: string[]; ended: boolean }> {
    await run.logLine((l) => l.startsWith("The app starts again"));
    const ended = (await run.logLine((l) => l === "AutoEQ Studio ended", 5_000 * TIME_FACTOR)) !== undefined;
    return { lines: run.appLog().filter((l) => l.startsWith("The app starts again")), ended };
  }
  const inTheTray = (a: { lines: string[]; ended: boolean }) => a.ended && a.lines.join() === "The app starts again, with no window";

  it("the banner's button opens Set up on the screen it is on", async () => {
    const c = new Checks("settings: the banner's button opens Set up on the screen it is on");
    await start(JSON.stringify({ page: "devices", devices: { [KEY]: { name: "Headset", conn: "EarPods", profiles: [] } } }), CONFIG, {}, "[data-bar='banner'] .btn");
    await main.locator("[data-bar='banner'] .btn").click();
    await dialog().waitFor();
    const title = await words(dialog().locator(".win-title"));
    const at = await main.evaluate(() => document.querySelector<HTMLElement>(".slot:not([hidden])")?.dataset.screen);
    c.check(
      "SH-BN-03, SW-025: with Settings never shown, the banner's button on Devices opens Set up there",
      title === "Add AutoEQ Studio to Equalizer APO" && at === "devices",
      { title, at },
    );
    c.done();
  });

  it("a main window closed at the last box of a restore starts the app again all the same", async () => {
    const c = new Checks("settings: a main window closed at the last box of a restore starts the app again all the same");
    await start(saved, CONFIG, { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) });
    const zip = at("my backup.zip");
    await run.invoke(main, "backup_save", { args: { path: zip } });
    await run.invoke(main, "app_set_notify", { args: { on: true } });
    await pickers({ open: zip });
    await ctl("backup-load").click();
    await ctl("talk-yes").click();
    await ctl("talk-ok").waitFor();
    await run.fire(main, "post_close", { label: "main" });
    const again = await againInTheTray();
    c.check(
      "SH-SE-15: the main window closed (Alt+F4) while the box says what was restored: the app starts again at once, \
in the tray, and nothing is written over what was put back",
      inTheTray(again) && settings().notify === false,
      { again, notify: settings().notify },
    );
    endChecks(c, await run.stop(again.ended));
    c.done();
  });

  it("a move of your files that ends after the main window has closed starts the app again", async () => {
    const c = new Checks("settings: a move of your files that ends after the main window has closed starts the app again");
    await start(saved, CONFIG, { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) });
    const from = (await app()).files_folder;
    mkdirSync(join(from, "Targets"), { recursive: true });
    writeFileSync(join(from, "Targets", "My target.csv"), "frequency,raw\n20,0\n20000,0\n");
    await run.invoke(main, "win_open", { args: { label: "tracer" } });
    const tracer = await run.window("tracer");
    await run.invoke(tracer, "post_close", { label: "main" });
    const gone = await poll(() => run.wins(), (w) => !w.windows.main, LIFE_MS + 5_000 * TIME_FACTOR);
    // (from another window's page, as Settings' page went with its window: the answer's end alone is what counts)
    const used = await run.attempt(tracer, "files_folder_change", { args: { folder: at("another folder"), move: false } });
    const waits = await run.attempt(tracer, "files_folder_count", { args: { folder: at("moved files") } });
    c.check(
      "SH-SE-13: a folder used with nothing moved leaves the restart to the page, which may have files to move into it \
first (Make an EQ's first opening)",
      !gone.windows.main && (used.ok as { restart: boolean })?.restart === true && waits.error === undefined &&
        !run.appLog().some((l) => l.startsWith("The app starts again")),
      { used, waits },
    );
    await run.fire(tracer, "files_folder_change", { args: { folder: at("moved files"), move: true } });
    const again = await againInTheTray();
    c.check(
      "SH-SE-13, EW-Y07: a move that ends with the main window's page gone: your files are in the new folder, it is \
saved, and the app starts again by itself, in the tray",
      inTheTray(again) && settings().files_folder === at("moved files") && existsSync(at("moved files\\Targets\\My target.csv")),
      { again, folder: settings().files_folder, to: Object.keys(files(at("moved files"))) },
    );
    endChecks(c, await run.stop(again.ended));
    c.done();
  });

  it("an older copy's files moved into a folder you chose, with the main window gone, start the app again", async () => {
    const c = new Checks("settings: an older copy's files moved into a folder you chose, with the main window gone, start the app again");
    await start(saved, CONFIG, { AUTOEQSTUDIO_WEBVIEW_LIFE_MS: String(LIFE_MS) });
    await run.invoke(main, "win_open", { args: { label: "tracer" } });
    const tracer = await run.window("tracer");
    await run.invoke(tracer, "post_close", { label: "main" });
    await poll(() => run.wins(), (w) => !w.windows.main, LIFE_MS + 5_000 * TIME_FACTOR);
    const folder = at("chosen folder");
    await run.invoke(tracer, "files_folder_change", { args: { folder, move: false } });
    await run.fire(tracer, "files_move_old", { args: { choice: "move", folder } });
    const again = await againInTheTray();
    c.check(
      "EW-Y03, EW-Y04: the page that would ask for the restart is gone: the app starts again by itself once they have \
moved, in the tray, with the folder you chose",
      inTheTray(again) && settings().files_folder === folder,
      { again, folder: settings().files_folder },
    );
    endChecks(c, await run.stop(again.ended));
    c.done();
  });
});
