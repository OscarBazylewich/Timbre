// Going from AutoEQ Studio 1.7.17 to this app and back: every file that 1.7.17 leaves (left.mts), put in the test
// build's stand-in folders, is on its screen as 1.7.17 shows it, and stays byte for byte as it was while it is only
// read. Then something is changed in each of them, by the screens, and 1.7.17's own readers read them and its own savers
// save them once more (rust\tools\check_back_compat.py), here as at each change of the app. A backup of 1.7.17's is put
// back over settings of older versions; and Set up and Remove leave a config.txt of any encoding as 1.7.17 leaves it.
// Two starts of the test build; nothing of 1.7.17 is started.

import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { type Server, createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { dirname, join } from "node:path";
import { after, before, describe, it } from "node:test";
import { isDeepStrictEqual } from "node:util";
import { gunzipSync } from "node:zlib";
import type { Page } from "playwright";
import { Checks, Run, TIME_FACTOR, endChecks } from "../harness.mts";
import { type Holds, type Setup, changed, configs, everyFile, full, older, place } from "./left.mts";
import * as python from "./python.mts";
import type { Said } from "./python.mts";
import { waitNow } from "../website.mts";

let run: Run;
let main: Page;
/** Every file as 1.7.17 left it. */
let was: Record<string, string>;
const LIMIT = { timeout: 120_000 * TIME_FACTOR };
const SETTINGS = "studio\\data\\settings.json";

async function start(setup: Setup): Promise<void> {
  await run?.stop();
  run = await Run.start({
    place: (session) => {
      place(setup)(session);
      was = everyFile(session);
    },
  });
  main = await run.window("main");
}
after(async () => {
  await run?.stop();
});

const at = (path: string) => join(run.session, path);
const by = (name: string, page = main) => page.locator(`[data-guide="${name}"]`);
const line = (text: string) => text.replace(/\s+/g, " ").trim();
const lines = async (page: Page, what: string) => (await page.locator(what).allInnerTexts()).map(line);
const tab = (name: string) => main.getByRole("tab", { name, exact: true }).click();

async function poll<T>(get: () => T | Promise<T>, ok: (v: T) => boolean, ms = 5_000 * TIME_FACTOR): Promise<T> {
  const deadline = performance.now() + ms;
  for (;;) {
    const v = await get();
    if (ok(v) || performance.now() > deadline) return v;
    await new Promise((r) => setTimeout(r, 10));
  }
}
/** What `get` gives once it is `want`, else what it last gave. */
const same = <T,>(get: () => T | Promise<T>, want: T) => poll(get, (v) => isDeepStrictEqual(v, want));

interface App {
  hotkey_note: string;
  onoff_note: string;
  features: Holds["features"] & { shown: string[] };
  apo: { linked: boolean };
  banner: unknown;
}
/** The measurement in use in the full setup. */
const PHONE = "Tête “X” 7";
const read = (path: string) => readFileSync(at(path), "utf8");

/** A check's answer: whether every file is as 1.7.17 left it, but for these values of settings.json, and which isn't. */
function unchanged(settings: Record<string, string> = {}): [boolean, string[]] {
  const now = everyFile(run.session);
  let text = Buffer.from(was[SETTINGS], "base64").toString("utf8");
  for (const [key, value] of Object.entries(settings)) text = text.replace(new RegExp(`^( "${key}": )".*?"`, "m"), `$1${JSON.stringify(value)}`);
  const other = changed({ ...was, [SETTINGS]: Buffer.from(text, "utf8").toString("base64") }, now);
  return [other.length === 0, other];
}

/** Each device of the list, clicked: its row, and its EQs, the one in use marked. */
async function devicesShown(holds: Holds): Promise<string[][]> {
  await tab("Devices");
  await poll(() => main.locator(".list-row").count(), (n) => n === holds.devices.length);
  const out = [];
  for (const d of await main.locator(".list-row").all()) {
    await d.click();
    const [name] = (await d.innerText()).split("\n");
    await poll(() => main.locator("h2:visible").first().innerText(), (t) => t === name.trim());
    const radios = main.locator("label.radio");
    const eqs = await radios.evaluateAll((all) =>
      all.map((r) => `${r.querySelector("input")!.checked ? "● " : ""}${(r.querySelector(".cut") ?? r).textContent!.trim()}`),
    );
    out.push([line(await d.innerText()), ...eqs]);
  }
  if (out.length !== holds.devices.length) out.push(["devices:", String(out.length)]);
  return out;
}
function devicesOf(setup: Setup): string[][] {
  const there = setup.devices.filter((d) => d.connected);
  return setup.holds.devices.map((d) => {
    const [name, conn] = d.key.split("|");
    const here = there.find((e) => e.name === name && e.conn === conn);
    const state = here?.guid === setup.playing ? "Active" : here ? "Connected" : "Not connected";
    const level = d.off_level && `Pre-amp ${d.off_level.db} dB, for the same loudness as “${d.off_level.name}”`;
    const off = level ? `Off ${level}` : "Off";
    const mark = (eq: string, on: boolean) => `${on ? "● " : ""}${eq}`;
    return [`${d.shown} ${state} · EQ${d.active === null ? " off" : `: ${d.active}`}`, mark(off, d.active === null), ...d.profiles.map((p) => mark(p, p === d.active))];
  });
}

/** Profiles' table: each row's texts, by the profile's name. */
async function profilesShown(): Promise<Record<string, string>> {
  const rows = await main.locator("tbody tr").evaluateAll((all) => all.map((r) => [...r.querySelectorAll("td")].slice(0, 4).map((d) => d.textContent!.replace(/\s+/g, " ").trim())));
  return Object.fromEntries(rows.map(([name, ...rest]) => [name, rest.join(" | ")]));
}
function profilesOf(holds: Holds): Record<string, string> {
  return Object.fromEntries(
    holds.profiles.map((p) => {
      const eq = p.graphic ? "GraphicEQ" : `${p.filters} filter${p.filters === 1 ? "" : "s"}`;
      const from = p.source?.split("\\").at(-1) ?? "–";
      return [p.name, `${eq}, pre-amp ${p.preamp} dB${p.missing ? " (file missing)" : ""} | ${p.used_by.join(", ") || "–"} | ${from}`];
    }),
  );
}

/** Windows' file dialogs stood in for in the main window's page: every call of theirs is answered here and never
 * reaches Windows (Tauri's invoke can't be replaced; it sends each call with the page's fetch). */
async function standInPickers(): Promise<void> {
  await main.evaluate(() => {
    const w = window as unknown as { answers: Record<string, unknown> };
    w.answers = {};
    const real = window.fetch;
    window.fetch = (input, init) => {
      const cmd = decodeURIComponent(new URL(String(input instanceof Request ? input.url : input), location.href).pathname.slice(1));
      if (!cmd.startsWith("plugin:dialog|")) return real(input, init);
      const name = cmd.slice("plugin:dialog|".length);
      const answer = name === "ready" ? "a stand-in" : (w.answers[name] ?? null);
      return Promise.resolve(
        new Response(JSON.stringify(answer), { headers: { "Tauri-Response": "ok", "Content-Type": "application/json" } }),
      );
    };
  });
  // (a dialog command that doesn't exist: without the stand-in the plugin refuses it, and nothing opens)
  const { ok } = await run.attempt(main, "plugin:dialog|ready");
  if (ok !== "a stand-in") throw new Error("Windows' file dialogs aren't stood in for");
}
const pick = (answers: Record<string, unknown>) =>
  main.evaluate((given) => void Object.assign((window as unknown as { answers: Record<string, unknown> }).answers, given), answers);

const settings = () => JSON.parse(read(SETTINGS));
/** One of Make an EQ's files ({} when it isn't there). */
const eqFile = (name: string) => {
  const path = `studio\\data\\eq\\${name}.json`;
  return existsSync(at(path)) ? JSON.parse(read(path)) : {};
};

/** What this app shows, in the form in which check_back_compat.py says what 1.7.17 shows. */
async function held(): Promise<Record<string, unknown>> {
  const ask = <T,>(command: string, args: Record<string, unknown> = {}) => run.invoke<T>(main, command, { args });
  const { rows } = await ask<{ rows: { key: string; name: string; eq: string }[] }>("sw_devices");
  const devices = [];
  for (const { key, name, eq } of rows) {
    const { card } = await ask<{ card: { profiles: { name: string }[] } }>("sw_devices", { key });
    devices.push({ key, shown: name, eq, profiles: card.profiles.map((p) => p.name) });
  }
  const profiles = await ask<{ name: string; eq: string; used_by: string; from_path: string }[]>("sw_profiles");
  const s = await ask<Record<string, unknown> & App & { ui: Record<string, unknown> }>("app_state", { probe: false });
  const state = await ask<{ settings: unknown; inputs: Record<string, unknown> }>("eq_state");
  const { rigs, ...inputs } = state.inputs;
  const listen: Record<string, unknown> = {};
  for (const device of Object.keys(eqFile("listen"))) listen[device] = (await ask<{ eqs: unknown }>("listen_list", { device })).eqs;
  const lists: Record<string, string[]> = {};
  for (const url of Object.keys(eqFile("cache\\databases"))) lists[url] = (await run.call<[string, string][]>("lists_kept", { url })).map(([, name]) => name);
  const { mode, shown, defaults } = s.features;
  const of = (...keys: string[]) => Object.fromEntries(keys.map((k) => [k, s[k]]));
  return {
    devices,
    profiles: Object.fromEntries(profiles.map((p) => [p.name, [p.eq, p.used_by, p.from_path]])),
    settings: { ...of("notify", "offline", "hotkey", "onoff_hotkey", "onoff_matched", "profiles_matched"), ...s.ui },
    features: { mode, on: [...shown].sort(), defaults },
    linked: s.apo.linked,
    eq_settings: state.settings,
    inputs,
    rigs,
    history: (await ask<{ entries: unknown }>("hist_list")).entries,
    listen,
    lists,
  };
}
/** What 1.7.17 shows of a setup, in held()'s form. */
function heldOf({ holds }: Setup): Record<string, unknown> {
  const count = (p: Holds["profiles"][0]) => (p.graphic ? "GraphicEQ" : `${p.filters} filter${p.filters === 1 ? "" : "s"}`);
  return {
    devices: holds.devices.map((d) => ({ key: d.key, shown: d.shown, eq: d.active ? `EQ: ${d.active}` : "EQ off", profiles: d.profiles })),
    profiles: Object.fromEntries(
      holds.profiles.map((p) => [
        p.name,
        [`${count(p)}, pre-amp ${p.preamp} dB${p.missing ? "  (file missing)" : ""}`, p.used_by.join(", ") || "–", p.source ?? ""],
      ]),
    ),
    features: { ...holds.features, on: [...holds.features.on].sort() },
    ...Object.fromEntries((["linked", "eq_settings", "inputs", "rigs", "history", "listen", "lists"] as const).map((k) => [k, holds[k]])),
  };
}
/** The parts of `a` that aren't as in `b`, each with both. */
const unlike = (a: Record<string, unknown>, b: Record<string, unknown>) =>
  Object.entries(b)
    .filter(([k, v]) => !isDeepStrictEqual(a[k], v))
    .map(([k, v]) => [k, a[k], v]);

describe("Going from 1.7.17 to this app", () => {
  before(() => start(full), LIMIT);

  it("Devices, Profiles and Settings show everything that 1.7.17 left", LIMIT, async () => {
    const c = new Checks("taking over: Devices, Profiles and Settings show everything that 1.7.17 left");
    const holds = full.holds;
    await main.locator("[data-guide='compare-name:3']").waitFor({ state: "attached" });
    c.check("taking over: the start alone, on Make an EQ, writes over none of 1.7.17's files and sets none aside", ...unchanged());

    const devices = await devicesShown(holds);
    c.check(
      "taking over: Devices lists 1.7.17's devices in its order, with your names for them, which one plays, and each \
one's EQs in their order with the one in use, Off too; a device that you removed stays away",
      isDeepStrictEqual(devices, devicesOf(full)),
      devices,
    );
    await tab("Profiles");
    const rows = await same(profilesShown, profilesOf(holds));
    c.check(
      "taking over: Profiles lists each of 1.7.17's profiles by its name (accents, an emoji, quotes) with its filters, \
its pre-amp, the devices that use it and the file it came from; one whose file is gone says so",
      isDeepStrictEqual(rows, profilesOf(holds)),
      rows,
    );

    await tab("Settings");
    const ticks = Object.fromEntries(
      await Promise.all(["notify", "offline", "onoff-matched", "profiles-matched"].map(async (n) => [n, await by(n).isChecked()] as const)),
    );
    const keys = [await by("hotkey").inputValue(), await by("onoff-hotkey").inputValue()];
    const state = await run.invoke<App>(main, "app_state", { args: { probe: false } });
    const s = holds.settings as Record<string, string | boolean>;
    c.check(
      "taking over: Settings has 1.7.17's choices: notifications, Offline, both Match loudness boxes, and Features with \
its ticks",
      isDeepStrictEqual(ticks, { notify: s.notify, offline: s.offline, "onoff-matched": s.onoff_matched, "profiles-matched": s.profiles_matched }) &&
        line(await by("features").locator(".t.shown").innerText()) === "Custom" &&
        isDeepStrictEqual([state.features.mode, state.features.on, state.features.defaults], [holds.features.mode, holds.features.on, holds.features.defaults]),
      { ticks, features: state.features },
    );
    c.check(
      "taking over: both hotkeys, kept as 1.7.17's own words for keys, are taken, with no problem said under their boxes",
      isDeepStrictEqual(keys, [s.hotkey, s.onoff_hotkey]) && state.hotkey_note === "" && state.onoff_note === "",
      { keys, notes: [state.hotkey_note, state.onoff_note] },
    );
    c.check("taking over: Equalizer APO's line of 1.7.17's is this app's too: connected, with nothing to set up", state.apo.linked && state.banner === null, state);
    c.check(
      "taking over: looking at the three screens writes only the screen shown last into settings.json",
      ...unchanged({ page: "settings" }),
    );
    c.done();
  });

  it("Make an EQ, History, Find and Sources show everything that 1.7.17 left", LIMIT, async () => {
    const c = new Checks("taking over: Make an EQ, History, Find and Sources show everything that 1.7.17 left");
    const holds = full.holds;
    await tab("Make an EQ");
    const { state } = await run.invoke<{ state: { settings: unknown; inputs: Holds["inputs"] & { rigs: Holds["rigs"] } } }>(main, "eq_open", { args: {} });
    const { rigs, ...inputs } = state.inputs;
    c.check(
      "taking over: your targets and measurements are in Make an EQ as 1.7.17 had them: the ones in use, the others, and \
the rig each was measured on",
      isDeepStrictEqual(inputs, holds.inputs) &&
        isDeepStrictEqual(rigs, holds.rigs) &&
        (await by("target-list").locator(".shown").innerText()) === "Test target" &&
        line(await by("measurement-list").locator(".shown").innerText()) === `${PHONE} (2 files)` &&
        line(await by("measurement-files").innerText()).endsWith("measured on 5128"),
      { inputs, rigs },
    );
    c.check(
      "taking over: Make an EQ's settings are 1.7.17's, each value, a part of a later version's too",
      isDeepStrictEqual(state.settings, holds.eq_settings) && (await by("box:scoring.band_hz.1").inputValue()) === "12000",
      state.settings,
    );
    const graph = {
      view: await by("graph-view").locator(".shown").innerText(),
      y: await by("graph-y-range").locator(".shown").innerText(),
      channels: await by("graph-channels").isChecked(),
      names: await main.locator("[data-guide^='curve-name:']").evaluateAll((all) => all.map((e) => `${e.textContent?.trim()} ${e.getAttribute("aria-pressed")}`)),
      way: await by("make-way").locator("[aria-selected='true']").innerText(),
    };
    c.check(
      "taking over: the graph has 1.7.17's view, range and channels, and the curves hidden there are hidden here",
      isDeepStrictEqual(graph, {
        view: "Difference from target",
        y: "40 dB",
        channels: true,
        names: ["Target false", "Measurement true", "Sliders ü true", "EQ 3 true"],
        way: "Manual",
      }),
      graph,
    );
    const listen = {
      names: await Promise.all([1, 2, 3].map((n) => by(`compare-name:${n}`).inputValue())),
      notes: await main.locator("[data-guide='compare-list'] [role='group']").evaluateAll((all) => all.map((e) => e.textContent?.match(/\d+ (?:filters?|bands)[^]*?(?=\s+Graph)/)?.[0].trim())),
      sound: await by("listen-sound").locator(".shown").innerText(),
      volume: await by("listen-volume").inputValue(),
      same: await by("listen-same-level").isChecked(),
      tone: [await by("listen-tone").getAttribute("aria-valuetext"), await by("listen-tone-from").inputValue(), await by("listen-tone-to").inputValue()],
    };
    c.check(
      "taking over: the EQs to compare of this measurement are there with their names and notes, and Listen has its \
sound, volume, level and tone",
      isDeepStrictEqual(listen, {
        names: ["Forum “EQ”", "Sliders ü", "EQ 3"],
        notes: ["3 filters · pasted", "2 bands · error 1.05 dB", "1 filter"],
        sound: "Tone (select a frequency)",
        volume: "-33",
        same: false,
        tone: ["308 Hz", "100", "9000"],
      }),
      listen,
    );

    await by("history").click();
    const history = await run.window("history");
    await history.locator(".h-row").first().waitFor();
    const about = (await lines(history, ".h-row .about")).map((t) => t.replace(/^\d\d:\d\d · /, ""));
    c.check(
      "taking over: History lists every EQ that 1.7.17 kept, the newest first, those of the older versions' methods and one \
whose error is no number too",
      isDeepStrictEqual(await lines(history, ".h-row .name"), [
        `${PHONE} → Test target`,
        `${PHONE} → Test target · saved/copied`,
        "IE 900 “neu” → Ziel (Komma) · saved/copied · edited",
        `${PHONE} → Test target`,
        `${PHONE} → Test target · saved/copied`,
      ]) &&
        isDeepStrictEqual(about, [
          "Best fit · 3 bands · error 1.05 dB · pre-amp -2.0 dB",
          "Best fit · 3 filters · error 0.31 dB · pre-amp -4.7 dB",
          "Manual · 1 filter · error 0.41 dB · pre-amp -5.5 dB",
          "Website AutoEQ · 1 filter · error – · pre-amp -2.0 dB",
          "Website best settings · 2 filters · error 0.62 dB · pre-amp -3.1 dB",
        ]) &&
        line(await by("history-keeps", history).locator(".shown").innerText()).startsWith("The result of every run"),
      { names: await lines(history, ".h-row .name"), about },
    );
    await run.fire(history, "win_close", { args: {} });
    await run.until((w) => !w.windows.history && w.active === "main");

    await by("measurement-find").click();
    const find = await run.window("find");
    await find.locator(".f-row").first().waitFor();
    const filters = await find.locator("body").innerText();
    await by("find-search", find).fill("truthear");
    const listed = await poll(() => lines(find, ".f-row"), (r) => r.length === 2);
    c.check(
      "taking over: Find has 1.7.17's filters on (B&K 5128, IEM, downloads), and lists the online databases' entries from \
the lists that 1.7.17 downloaded, offline",
      ["B&K 5128 (", "IEM (", "Offline"].every((t) => filters.includes(t)) &&
        isDeepStrictEqual(listed.sort(), [
          "Truthear GATe (Narrow Bore Tips) Truthear · listener800 5128 IEMs 5128 Use",
          "Truthear GATe (Wide Bore Tips) Truthear · listener800 5128 IEMs 5128 Use",
        ]),
      { listed, filters: filters.slice(0, 300) },
    );
    await by("find-sources", find).click();
    const sources = await run.window("sources");
    await sources.locator(".s-row", { hasText: "off.example" }).waitFor();
    const databases = await lines(sources, ".s-row.cols");
    const folders = line(await sources.locator("body").innerText());
    c.check(
      "taking over: Sources has 1.7.17's folder to search with its files, the databases switched off there, the ones that \
you added (one of them off), and the database that refuses downloads is still read from pictures",
      ["AutoEq (GitHub) off", "HBB IEM 711 off", "messungen.example/köpfe 1", "off.example off", "Precogvision IEM 711 18 · from image"].every((d) => databases.includes(d)) &&
        folders.startsWith("Folders to search %USERPROFILE%\\Downloads 3 "),
      { databases, folders: folders.slice(0, 80) },
    );
    c.check(
      "taking over: with every screen and window looked at, only the screen shown last is written into settings.json: \
every other byte of every file is 1.7.17's, the caches, the damaged files kept (.bad), Saved EQs and the backup too",
      ...unchanged({ page: "eq" }),
    );
    // (the picker's own filters are kept as they are cleared, so it comes after)
    await run.fire(sources, "win_close", { args: {} });
    await run.until((w) => !w.windows.sources && w.active === "find");
    await by("find-clear", find).click();
    const found: Record<string, string[]> = {};
    for (const [words, n] of [["tête", 3], ["found", 1]] as const) {
      await by("find-search", find).fill(words);
      found[words] = await poll(() => lines(find, ".f-row"), (r) => r.length === n);
    }
    c.check(
      "taking over: Find finds your files in the app, the files of this PC that 1.7.17 had read, and the database that you added",
      isDeepStrictEqual(found, {
        tête: [`✓ ${PHONE} 2 files · all selected 5128 Use`, `${PHONE} (2) 2 files rig ? Use`, "Tête 🎧 Studio Tête · messungen.example/köpfe rig ? Use"],
        found: ["Found ä 2 files · ~\\Downloads\\Kurven é rig ? Use"],
      }) && read("studio\\data\\eq\\cache\\library.json") === Buffer.from(was["studio\\data\\eq\\cache\\library.json"], "base64").toString("utf8"),
      found,
    );
    c.done();
  });
});

describe("Going back from this app to 1.7.17", () => {
  const curve = (height: number) =>
    Array.from({ length: 60 }, (_, i) => 20 * 1000 ** (i / 59))
      .map((hz) => `${hz.toFixed(2)}\t${(70 + height * Math.exp(-((Math.log2(hz / 3000) / 0.7) ** 2))).toFixed(2)}`)
      .join("\n");
  const SAVED_AS = "Zurück “1.7.17” é 🎧";
  /** Written only by a run with over a second of fitting work, and by squig.link's own answer. */
  const UNTOUCHED = ["studio\\data\\eq\\cache\\squigsites.json", "studio\\data\\eq\\cache\\timing.json"];
  /** Two websites of this PC with squig.link's graph tool: "own" gives its curves, "shut" refuses them (HTTP 403). */
  let server: Server;
  const site = (name: string) => `http://127.0.0.1:${(server.address() as AddressInfo).port}/${name}/`;

  before(async () => {
    server = createServer((ask, answer) => {
      const [, name, ...rest] = decodeURIComponent(ask.url ?? "").split("/");
      const file = rest.join("/");
      const page: Record<string, string> = {
        "": '<html><script src="config.js"></script></html>',
        "config.js": 'const DIR = "data/"; const default_channels = ["L", "R"]; const targets = [{type: "Reference", files: ["Eigen"]}];',
        "data/phone_book.json": JSON.stringify([{ name: "Örtlich", phones: [{ name: `Drei ${name}`, file: `Drei ${name}` }] }]),
      };
      if (page[file] !== undefined) answer.writeHead(200, { "Content-Type": "text/plain" }).end(page[file]);
      else if (name === "own" && file.startsWith("data/Drei")) answer.writeHead(200, { "Content-Type": "text/plain" }).end(curve(file.includes(" L") ? 3 : 4));
      else answer.writeHead(name === "shut" ? 403 : 404).end();
    });
    await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  }, LIMIT);
  after(() => {
    server?.closeAllConnections();
    server?.close();
  });

  const said = (words: string) => main.locator("[data-bubble='say'] .words", { hasText: words });
  const close = async () => {
    await main.locator("[data-bubble='say'] .x").click();
    await main.locator("[data-bubble='say']").waitFor({ state: "detached" });
  };
  const choose = async (what: string, option: string | RegExp, page = main) => {
    await by(what, page).click();
    await page.getByRole("option", { name: option, exact: typeof option === "string" }).click();
  };

  it("something is changed in every file, by the screens", LIMIT, async () => {
    const c = new Checks("going back: something is changed in every file, by the screens");
    await standInPickers();
    for (const page of ["find", "sources"]) if (await run.isOpen(page)) await run.fire(await run.window(page), "win_close", { args: {} });
    await run.until((w) => w.active === "main");
    const before = everyFile(run.session);

    // Devices: another EQ, your name, a device removed, and Off with the hotkey
    await tab("Devices");
    await main.locator(".list-row", { hasText: "old dongle" }).click();
    await by("dev-remove").click();
    await said("Removed “old dongle”").waitFor();
    await close();
    await main.locator(".list-row", { hasText: "Headset (EarPods)" }).click();
    await main.locator("label.radio", { hasText: "Night" }).click();
    await by("dev-rename").click();
    await main.getByRole("dialog", { name: "Rename the device" }).getByRole("textbox").fill("Meine “Buds” é 🎵");
    await main.keyboard.press("Enter");
    await main.locator(".list-row", { hasText: "Meine “Buds” é 🎵" }).waitFor();
    await run.call("hotkey", { which: "next" });
    await run.call("hotkey", { which: "next" });
    await poll(() => settings().devices["Headset|EarPods"].last, (l) => l !== undefined);

    // Profiles: one renamed, one deleted, one imported
    await tab("Profiles");
    await main.locator("tbody tr", { hasText: "Sliders" }).locator("[data-guide^='prof-rename:']").click();
    await main.locator("dialog[open]").getByRole("textbox").fill("Schieber “neu”: é/🎚");
    await main.keyboard.press("Enter");
    await main.locator("tbody tr", { hasText: "Schieber" }).waitFor();
    await main.locator("tbody tr", { hasText: "Night (2)" }).locator("[data-guide^='prof-delete:']").click();
    await main.getByRole("dialog", { name: "Delete" }).getByRole("button", { name: "Delete", exact: true }).click();
    await main.locator("tbody tr", { hasText: "Night (2)" }).waitFor({ state: "detached" });
    const given = at("given\\Nouveau “été” 🎧.txt");
    mkdirSync(dirname(given), { recursive: true });
    writeFileSync(given, "Preamp: -2.5 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 2.5 dB Q 1\r\n");
    await pick({ open: [given] });
    await by("prof-import").click();
    await main.locator("tbody tr", { hasText: "Nouveau" }).waitFor();

    // Settings: a box, a hotkey, every feature (which gives back the target's adjustment that 1.7.17 put aside), online
    await tab("Settings");
    await by("notify").click();
    await run.call("activate", { label: "main" });
    await by("hotkey").click();
    await run.call<string>("post_key", { vk: 0x7e });
    await poll(() => settings().hotkey, (k) => k === "F15");
    await choose("features", "Advanced");
    await poll(() => settings().features.mode, (m) => m === "advanced");
    await by("offline").click();
    await poll(() => settings().offline, (o) => o === false);

    // Make an EQ: the graph, Listen, a setting; then an EQ calculated, saved, kept and used
    await tab("Make an EQ");
    const adjusted = await poll(() => eqFile("settings").target_adjust.bass_gain, (g) => g === 4);
    c.check(
      "going back: the target's adjustment that 1.7.17 had put aside with its hidden feature comes back once the feature \
shows, and is no longer put aside",
      adjusted === 4 && eqFile("settings").target_adjust.tilt === -0.5 && !settings().features_kept?.["eq adjust"],
      { adjusted, kept: settings().features_kept },
    );
    await choose("graph-y-range", "50 dB");
    await choose("listen-sound", "Pink noise");
    await main.getByRole("tab", { name: "Automatic" }).click();
    const counts = by("box:best_fit.filter_counts");
    if (!(await counts.isVisible())) await by("eq-settings").locator("summary").first().click();
    await counts.fill("1-2");
    await counts.press("Enter");
    await poll(() => eqFile("settings").best_fit.filter_counts.length, (n) => n === 2);
    await by("calculate").click();
    await by("save-filters").waitFor({ timeout: 60_000 * TIME_FACTOR });
    await by("file-name").fill(SAVED_AS);
    await by("save-filters").click();
    await said("Saved ").waitFor();
    await close();
    await by("keep-to-compare").click();
    await said("Added ").waitFor();
    await close();
    await by("use-on-device").click();
    await main.getByRole("menuitem", { name: "Meine “Buds”" }).click();
    await said("is now active on").waitFor();
    await close();

    // History: an older version's EQ removed
    await by("history").click();
    const history = await run.window("history");
    const old = history.locator(".h-row", { hasText: "Website AutoEQ" });
    await old.locator("[data-guide^='history-more:']").click();
    await history.getByRole("menuitem", { name: "Remove from History" }).click();
    await old.waitFor({ state: "detached" });
    await run.fire(history, "win_close", { args: {} });
    await run.until((w) => !w.windows.history && w.active === "main");

    // Sources: a database switched on, two added; a curve downloaded and put in use, one refused; This PC read again
    await main.getByRole("tab", { name: "Choose", exact: true }).click();
    const openSources = async () => {
      await by("measurement-find").click();
      await by("find-sources", await run.window("find")).click();
      return run.window("sources");
    };
    let sources = await openSources();
    const find = await run.window("find");
    await sources.locator(".s-row.cols", { hasText: "HBB" }).getByRole("switch").click();
    for (const name of ["own", "shut"]) {
      await by("sources-add-database", sources).click();
      await by("sources-add-url", sources).fill(site(name));
      await by("sources-add-button", sources).click();
      await sources.keyboard.press("Escape");
      await sources.locator("dialog[open]").waitFor({ state: "detached" });
      const row = async () => (await lines(sources, ".s-row.cols")).find((r) => r.includes(`/${name}`));
      await poll(row, (r) => r?.endsWith(" 2") === true, 20_000 * TIME_FACTOR);
    }
    await run.fire(sources, "win_close", { args: {} });
    await run.until((w) => !w.windows.sources && w.active === "find");
    // (a refused curve is waited for as a picture: not for long here)
    await waitNow(run, { limit: 1_000 });
    await by("find-search", find).fill("drei shut");
    await find.locator(".f-row", { hasText: "Drei shut" }).getByRole("button", { name: "Use", exact: true }).click();
    await poll(() => Object.keys(eqFile("cache\\list_only").sites).length, (n) => n === 2);
    await poll(() => run.isOpen("wait"), (open) => !open, 15_000 * TIME_FACTOR);
    await by("find-search", find).fill("drei own");
    await find.locator(".f-row", { hasText: "Drei own" }).getByRole("button", { name: "Use", exact: true }).click();
    await by("measurement-list").locator(".shown", { hasText: "Drei own" }).waitFor();
    writeFileSync(at("home\\Downloads\\Nouveau ß.txt"), curve(5));
    sources = await openSources();
    await by("sources-search-again", sources).click();
    await poll(() => read("studio\\data\\eq\\cache\\library.json"), (t) => t.includes("nouveau"));
    await run.fire(sources, "win_close", { args: {} });
    await run.until((w) => !w.windows.sources && w.active === "find");
    await run.fire(await run.window("find"), "win_close", { args: {} });
    await run.until((w) => !w.windows.find && w.active === "main");

    // Settings again: AutoEQ Studio out of Equalizer APO and in again; and the EQ off and on with the hotkey
    await tab("Settings");
    await by("apo-remove").click();
    await by("talk-yes").click();
    await by("apo-add").click();
    await by("setup-add").click();
    await by("apo-remove").waitFor();
    for (const _ of ["off", "on"]) await run.call("hotkey", { which: "onoff" });
    await tab("Make an EQ");
    const still = () => {
      const now = everyFile(run.session);
      return Object.keys(before).filter((f) => before[f] === now[f] && f.startsWith("studio\\data\\") && !f.endsWith(".bad"));
    };
    const kept = await same(still, UNTOUCHED);
    c.check(
      "going back: this app has changed each of 1.7.17's own files, but the two that only a long calculation and \
squig.link itself change",
      isDeepStrictEqual(kept, UNTOUCHED),
      kept,
    );
    writeFileSync(at("held.json"), JSON.stringify({ ...(await held()), saved_as: SAVED_AS }, null, 1));
    await pick({ save: at("new backup.zip") });
    await tab("Settings");
    await by("backup-save").click();
    await poll(() => existsSync(at("new backup.zip")), (there) => there);
    await said("Saved ").waitFor();
    c.done();
  });

  it("1.7.17 reads and saves everything that this app wrote", { timeout: 180_000 * TIME_FACTOR }, async (t) => {
    const c = new Checks("going back: 1.7.17 reads and saves everything that this app wrote");
    const why = python.missing();
    if (why) {
      console.log(`skipped: ${why}`);
      endChecks(c, await run.stop());
      c.done();
      t.skip(why);
      return;
    }
    const session = run.session;
    const HISTORY = join(session, "studio", "data", "eq", "history.json");
    let first: Said | undefined;
    let spoilt: Said | undefined;
    const end = await run.stop(false, () => {
      first = python.check(session, "--backup", join(session, "new backup.zip"));
      const text = readFileSync(HISTORY, "utf8");
      writeFileSync(HISTORY, text.replace('"rms": 0.31', '"rms": 0.32'));
      spoilt = python.check(session);
    });
    for (const { name, ok, detail } of first!.checks) c.check(`going back: ${name}`, ok, detail);
    c.check("going back: the whole check of 1.7.17 ends well (exit code 0)", first!.code === 0 && first!.checks.length >= 26, first);
    const wrong = spoilt!.checks.filter((s) => !s.ok).map((s) => s.name);
    c.check(
      "going back: the same check on a file spoilt on purpose (one error of History changed) says so, and ends with \
another exit code",
      spoilt!.code === 1 && wrong.length > 0 && wrong.every((n) => n.includes("History")),
      spoilt,
    );
    endChecks(c, end);
    c.done();
  });
});

describe("Going from an older version, with a backup of 1.7.17's", () => {
  before(() => start(older), LIMIT);

  it("the files of older versions are read as 1.7.17 reads them", LIMIT, async () => {
    const c = new Checks("taking over: the files of older versions are read as 1.7.17 reads them");
    await by("dev-rename").waitFor();
    // (an EQ to compare kept with no time gets the time it is read at, in both apps)
    const timeless = (all: Record<string, unknown>) => ({
      ...all,
      listen: Object.values(all.listen as Record<string, object[]>).flat().map((e) => ({ ...e, added: 0 })),
    });
    const shown = timeless(await held());
    const wanted = timeless(heldOf(older));
    c.check(
      "taking over: settings of older versions (older forms of Features, a curve that is gone, a profile without its \
counts, a device without a name, methods that are gone, databases switched on), History and the EQs to compare show what \
1.7.17 shows of them",
      unlike(shown, wanted).length === 0,
      unlike(shown, wanted),
    );
    const devices = await devicesShown(older.holds);
    c.check("taking over: Devices shows them so", isDeepStrictEqual(devices, devicesOf(older)), devices);
    const s = (await held()).settings as Record<string, unknown>;
    c.check(
      "taking over: the hotkeys, Match loudness (one box kept aside with a feature once) and the page of an older version are kept",
      isDeepStrictEqual([s.hotkey, s.onoff_hotkey, s.onoff_matched, s.profiles_matched], ["F13", "F14", false, true]),
      s,
    );
    await tab("Make an EQ");
    await by("history").click();
    const history = await run.window("history");
    await poll(() => history.locator(".h-row").count(), (n) => n === 3);
    const about = (await lines(history, ".h-row .about")).map((t) => t.replace(/^\d\d:\d\d · /, ""));
    c.check(
      "taking over: History names the EQs of older versions' methods (the website's best settings, site_single, manual)",
      about.length === 3 && about[0].startsWith("Manual") && about[1].startsWith("Website"),
      about,
    );
    await run.fire(history, "win_close", { args: {} });
    await run.until((w) => !w.windows.history && w.active === "main");
    const other = changed(was, everyFile(run.session));
    c.check(
      "taking over: only the two settings files of an older version are written in today's form (and the search of this PC \
keeps what it found, as 1.7.17's does)",
      other.every((f) => [`${SETTINGS} changed`, "studio\\data\\eq\\settings.json changed", "studio\\data\\eq\\cache\\library.json made"].includes(f)),
      other,
    );
    c.done();
  });

  it("Set up and Remove leave each config.txt as 1.7.17 leaves it", LIMIT, async () => {
    const c = new Checks("taking over: Set up and Remove leave each config.txt as 1.7.17 leaves it");
    const path = at("apo\\config\\config.txt");
    const bytes = () => readFileSync(path).toString("base64");
    for (const { name, was, added, taken } of configs) {
      writeFileSync(path, Buffer.from(was, "base64"));
      await run.invoke(main, "apo_add", { args: { turn_off: true, files: [] } });
      const set = bytes();
      await run.invoke(main, "apo_remove", { args: {} });
      c.check(
        `taking over: a config.txt in ${name}: Set up and then Remove leave the bytes that 1.7.17 leaves`,
        set === added && bytes() === taken,
        { set, added, removed: bytes(), taken },
      );
    }
    await run.invoke(main, "apo_add", { args: { turn_off: true, files: [] } });
    c.done();
  });

  it("a backup of 1.7.17's is put back whole", LIMIT, async () => {
    const c = new Checks("taking over: a backup of 1.7.17's is put back whole");
    const zip = at("from 1.7.17.zip");
    const file = full.files.find((f) => f.path.endsWith(".zip"))!;
    writeFileSync(zip, gunzipSync(Buffer.from(file.gz!, "base64")));
    await standInPickers();
    await pick({ open: zip });
    await tab("Settings");
    await by("backup-load").click();
    await by("talk-yes").click();
    await by("talk-ok").click();
    await run.logLine((l) => l.includes("The app starts again, with its window"));
    let now: Record<string, string> = {};
    const end = await run.stop(true, () => {
      now = everyFile(run.session);
    });
    // (each file of the backup, where 1.7.17 had it; settings.json without what is of the other PC, as 1.7.17 puts it back)
    const inBackup = full.files.filter(
      (f) => /^(studio\\(Targets|Measurements|Saved EQs)|apo\\config\\AutoEQ Studio\\profiles)\\|\\eq\\(settings|history|listen|sources)\.json$/.test(f.path),
    );
    const wrong = inBackup
      .filter((f) => now[f.path] !== (f.gz ? gunzipSync(Buffer.from(f.gz, "base64")) : Buffer.from(f.text!, "utf8")).toString("base64"))
      .map((f) => f.path);
    const back = JSON.parse(Buffer.from(now[SETTINGS], "base64").toString("utf8"));
    const there = JSON.parse(full.files.find((f) => f.path === SETTINGS)!.text!);
    delete there.files_folder;
    for (const p of Object.values(there.profiles) as { source?: string }[]) delete p.source;
    c.check(
      `taking over: a backup that 1.7.17 made is put back: each of its files byte for byte, and its settings but for what is \
of the other PC (where your files were, the files that the profiles came from)`,
      wrong.length === 0 && inBackup.length > 20 && isDeepStrictEqual(back, there),
      { wrong, back, there },
    );
    endChecks(c, end);
    c.done();
  });
});
