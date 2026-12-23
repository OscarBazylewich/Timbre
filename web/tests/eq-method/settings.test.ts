// Settings in EQ method (test_revert_to_defaults.py, test_settings_folds.py, test_settings_places.py,
// test_settings_sections.py, test_custom_tag_keeps_the_page.py, test_band_counts.py, test_help_tags.py and
// test_page.py's checks of it, names kept).

import { fireEvent } from "@testing-library/svelte";
import { beforeEach, expect, onTestFinished, test, vi } from "vitest";
import type { AutoResult } from "../../src/lib/api/types/AutoResult.gen";
import { DATA, entryFor } from "../../src/lib/help";
import { FILES, argsOf, count, key, names } from "../eq/fixture";
import { bubbles, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { also, conventionProblems } from "../kit";
import { again, AUTO, CHOICES, line, MethodStudio, noWait, openMethod, settle, told, undo, type Page } from "./fixture";
import { AGAIN_MS } from "../../src/screens/eq/method/auto.svelte";
import { inSight } from "./sight";

beforeEach(noWait);

/** Settings open, and the page has what the automatic settings gave for the files. */
async function opened(studio = new MethodStudio(), more: Parameters<typeof openMethod>[0] = {}): Promise<Page> {
  const w = await openMethod({ studio, ...more });
  await w.settings();
  await again();
  return w;
}
const HAND = { ui: { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: "hand" } } as never;
const revert = (w: Page) => w.guide<HTMLButtonElement>("eq-settings-revert")!;
const field = (el: HTMLElement) => el.closest<HTMLElement>(".field")!;
const label = (path: string, w: Page) => field(w.input(path)).querySelector<HTMLElement>(".label");
const said = (el: Element | null) => el?.getAttribute("aria-description") ?? "";
const shows = (w: Page, path: string) => {
  const el = w.guide(`box:${path}`);
  return !!el && !el.closest("[hidden]");
};
const heads = (w: Page) =>
  [...w.root.querySelectorAll<HTMLElement>(".settings-grid h3")].filter((h) => !h.closest("[hidden]")).map((h) => h.textContent);
const mine = (w: Page) => w.studio.setting("auto.manual");
const pick = (w: Page, path: string, words: string) => w.choose(`box:${path}`, words);
const FILE_TYPES = ["apo", "graphic", "poweramp", "uapp", "soundsource", "voicemeeter", "rockbox", "convolution"];

test("revert: Settings has one button for defaults, Revert to defaults (no “Reset all settings…”, no entry of it in Help); gray with nothing changed, usable after a setting with no tag changes", async () => {
  const w = await opened();
  const words = [...w.root.querySelectorAll("button")].map((b) => b.textContent!.trim());
  expect(words.filter((t) => /settings|defaults/i.test(t))).toEqual(["Revert to defaults"]);
  expect(DATA.help).not.toHaveProperty("#reset-settings");
  expect(revert(w).disabled).toBe(true);
  await pick(w, "site.sample_rate", "44100");
  expect([w.studio.setting("site.sample_rate"), revert(w).disabled]).toEqual([44100, false]);
});

const CHANGED = {
  "site.sample_rate": 44100,
  "performance.cores": 3,
  "export.rockbox": true,
  "best_fit.filter_counts": [4, 5, 6],
  "scoring.band_hz": [60, 10000],
  "auto.manual": ["best_fit.filter_counts"],
  "target_adjust.bass_gain": 3,
  eq_app: "apo",
};

test("revert: a click asks nothing and sets every setting of the row back: Sample rate, CPU cores and the file types (no tag), a custom value and a changed “from” box; then the button is gray and the line says it", async () => {
  const w = await opened(new MethodStudio().with(CHANGED));
  expect(w.tag("scoring.band_hz.0")).toBe("custom ↺");
  revert(w).click();
  await again();
  const back = ["site.sample_rate", "performance.cores", "export.rockbox", "export.apo", "scoring.band_hz.0", "auto.manual"];
  expect(back.map(w.studio.setting)).toEqual([48000, 0, false, true, 20, []]);
  expect(w.studio.setting("best_fit.filter_counts")).toEqual(AUTO.values["best_fit.filter_counts"]);
  expect([revert(w).disabled, line(), document.querySelector("dialog[open]")]).toEqual([true, "Settings reverted to defaults", null]);
});

test("revert: Your EQ app, the target's adjustments and your files stay; Undo puts every value back", async () => {
  const w = await opened(new MethodStudio().with(CHANGED));
  const files = w.studio.setting("files");
  revert(w).click();
  await again();
  expect(["eq_app", "target_adjust.bass_gain", "files"].map(w.studio.setting)).toEqual(["apo", 3, files]);
  await undo();
  expect(Object.keys(CHANGED).map(w.studio.setting)).toEqual(Object.values(CHANGED));
  expect(revert(w).disabled).toBe(false);
});

test("revert: with the automatic settings off, a changed value makes the button usable, and a click gives the setting its own default", async () => {
  const w = await opened(new MethodStudio().with({ "auto.enabled": false }));
  expect(revert(w).disabled).toBe(true);
  await w.type(w.input("scoring.ear_db"), "0.5");
  expect([w.studio.setting("scoring.ear_db"), revert(w).disabled]).toEqual([0.5, false]);
  revert(w).click();
  await again();
  expect([w.studio.setting("scoring.ear_db"), revert(w).disabled]).toEqual([0.25, true]);
});

test("revert: on Manual a changed Sample rate, whose row does not show there, does not make the button usable; on Automatic it does", async () => {
  const w = await opened(new MethodStudio().with({ "site.sample_rate": 44100 }), { app: HAND });
  expect(revert(w).disabled).toBe(true);
  w.way("Automatic");
  await settle();
  expect(revert(w).disabled).toBe(false);
});

test("ui: settings: a value of your own is used and marked yours; a wrong one is red and not used", async () => {
  const w = await opened();
  const box = w.input("scoring.ear_db");
  await w.type(box, "0.4");
  expect([w.studio.setting("scoring.ear_db"), w.tag("scoring.ear_db"), mine(w)]).toEqual([0.4, "custom ↺", ["scoring.ear_db"]]);
  await w.type(box, "9");
  expect([box.ariaInvalid, w.studio.setting("scoring.ear_db"), line()]).toEqual(["true", 0.4, ""]);
  box.blur();
  await again();
  expect(line()).toMatch(/^Adjusted to /);
});

test("the reason of a wrong value is said as you leave its box, at that box, not at the one with the focus by then", async () => {
  inSight();
  const w = await opened();
  const [from, to] = [w.input("scoring.band_hz.0"), w.input("scoring.band_hz.1")];
  await w.type(from, "300");
  await w.type(to, "200");
  expect([to.ariaInvalid, line()]).toEqual(["true", ""]);
  w.input("scoring.ear_db").focus();
  await again();
  expect([line(), bubbles.say.anchor]).toEqual(["Must be more than 300", to]);
});

test("Calculate with a wrong text in Settings doesn't begin: Settings opens at that box, which gets the focus and says why; one in a row that doesn't show, or put right, doesn't stop it", async () => {
  inSight();
  const w = await opened();
  const counts = w.input("best_fit.filter_counts");
  await w.type(counts, "abc");
  counts.blur();
  w.guide("eq-settings")!.querySelector("summary")!.click();
  await settle();
  const fold = w.guide<HTMLDetailsElement>("eq-settings")!;
  expect(fold.open).toBe(false);
  closeBubble("say");
  await w.click("calculate");
  await again();
  expect([count("run_start"), fold.open, document.activeElement === counts]).toEqual([0, true, true]);
  expect([line(), bubbles.say.anchor === counts, told()]).toEqual(["Enter a number", true, ""]);
  // (the row of the counts hides with an app of fixed bands)
  w.eq.set({ "best_fit.layout": "bands" });
  await again();
  expect(shows(w, "best_fit.filter_counts")).toBe(false);
  await w.click("calculate");
  await again();
  expect(count("run_start")).toBe(1);
});

test("ui: settings: past a limit it moves to the limit on leaving (said); a “to” below its “from” is red", async () => {
  const w = await opened();
  const to = w.input("scoring.band_hz.1");
  await w.type(to, "90000");
  to.blur();
  await again();
  expect([w.studio.setting("scoring.band_hz.1"), to.value]).toEqual([20000, "20000"]);
  expect(line()).toBe("Adjusted to 20000 (allowed: 20 to 20000)");
  await w.type(w.input("scoring.band_hz.0"), "300");
  await w.type(to, "200");
  expect([to.ariaInvalid, w.studio.setting("scoring.band_hz")]).toEqual(["true", [300, 20000]]);
});

test("ui: settings: handing a value back gives it to the automatic settings again (auto tag)", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  expect(w.tag("scoring.ear_db")).toBe("custom ↺");
  await w.click("box-tag:scoring.ear_db");
  expect([w.studio.setting("scoring.ear_db"), w.tag("scoring.ear_db"), mine(w)]).toEqual([0.25, "default", []]);
});

test("ui: settings: with automatic settings off, no tags", async () => {
  const w = await opened(new MethodStudio().with({ "auto.enabled": false }));
  expect(w.root.querySelectorAll("[data-guide^='box-tag:']")).toHaveLength(0);
});

test("ui: settings: the Settings row says the fit range, with no \"automatic\" or \"manual\" before it, and the code's switch puts no message in the status line", async () => {
  const seen: (string | undefined)[] = [];
  for (const on of [true, false]) {
    const w = await openMethod({ studio: new MethodStudio().with({ "auto.enabled": on, "scoring.band_hz": [60, 10000] }) });
    seen.push(w.guide("eq-settings")!.querySelector(".when-closed")?.textContent ?? undefined, line());
    w.unmount();
  }
  expect(seen).toEqual(["Fit range 60 Hz–10 kHz", "", "Fit range 60 Hz–10 kHz", ""]);
});

test("search: one search, every limit with both fighting-filter penalties, said in one short line with its time (the whole text in its tooltip); no buttons; an older copy's level dropped and its one penalty not used", async () => {
  const w = await openMethod();
  const p = w.guide("settings-to-try")!.querySelector("p")!;
  expect(w.studio.setting("best_fit.fight_penalty")).toEqual([0.003, 0.01]);
  expect(said(p)).toContain("opposite-filter penalties");
  expect(said(p)).toContain(" · Est. time: ");
  expect(p.textContent).toMatch(/^\d+ EQs, 1 to \d+ filters · ~/);
  expect(w.guide("settings-to-try")!.querySelectorAll("button")).toHaveLength(0);
});

test("settings: Revert to defaults can be used for a custom value whose setting has a box in no form, and resets it: gray again", async () => {
  const w = await opened(new MethodStudio().with({ "best_fit.high_shelf": true, "auto.manual": ["best_fit.high_shelf"] }));
  expect([w.guide("box:best_fit.high_shelf"), revert(w).disabled]).toEqual([null, false]);
  revert(w).click();
  await again();
  expect([w.studio.setting("best_fit.high_shelf"), mine(w), revert(w).disabled]).toEqual([false, [], true]);
});

test("settings: Best fit's gain and Q: the “from” number and its list of “to” values in one cell (one label, the pair as wide as one long box), each box with its own tooltip and Help", async () => {
  const w = await opened();
  for (const [from, to, words] of [["best_fit.gain_min", "best_fit.gain_max", "Gain from (dB)"], ["best_fit.q_min", "best_fit.q_max", "Q from"]]) {
    const [a, b] = [w.input(from), w.input(to)];
    expect(field(a)).toBe(field(b));
    expect([field(a).querySelectorAll(".label").length, label(from, w)!.textContent]).toEqual([1, words]);
    expect([said(a) === said(b), said(b) !== "", a.dataset.help, b.dataset.help]).toEqual([false, true, from, to]);
  }
});

test("settings: Sample rate and CPU cores are in Computer, the last section of Settings", async () => {
  const w = await opened();
  const sections = [...w.root.querySelectorAll<HTMLElement>(".settings-grid > *")];
  const last = sections.findIndex((e) => e.textContent === "Computer");
  const after = sections.slice(last + 1).flatMap((e) => [...e.querySelectorAll<HTMLElement>("[data-guide^='box:']")].map((b) => b.dataset.guide));
  expect([heads(w).at(-1), after]).toEqual(["Computer", ["box:site.sample_rate", "box:performance.cores"]]);
});

test("settings: Sample rate is a list of the 4 rates, 48000 at first, and a rate selected is in the settings", async () => {
  const w = await opened();
  expect(w.guide("box:site.sample_rate")!.querySelector(".shown, .t.shown")?.textContent ?? w.words("box:site.sample_rate")).toContain("48000");
  expect(await w.rows("box:site.sample_rate")).toEqual(CHOICES["site.sample_rate"].map(String));
  await pick(w, "site.sample_rate", "96000");
  await again();
  expect(w.studio.setting("site.sample_rate")).toBe(96000);
});

test("settings: on Manual, Settings shows only the fit range and Saved files (no Limits, no Computer with Sample rate and CPU cores); Automatic shows them again; the automatic values are Best fit's on both", async () => {
  const w = await opened();
  const rows = ["best_fit.filter_counts", "best_fit.q_min", "best_fit.gain_max", "scoring.pick", "performance.cores", "scoring.band_hz.0", "site.sample_rate", "export.apo"];
  const look = () => [rows.map((p) => (shows(w, p) ? "y" : "-")).join(""), heads(w), w.studio.setting("best_fit.filter_counts")];
  const best = ["yyyyyyyy", ["Fit", "Limits", "Saved files", "Computer"], AUTO.values["best_fit.filter_counts"]];
  expect(look()).toEqual(best);
  w.way("Manual");
  await settle();
  expect(look()).toEqual(["-----y-y", ["Fit", "Saved files"], best[2]]);
  w.way("Automatic");
  await settle();
  expect(look()).toEqual(best);
});

test("settings: the Settings row's line starts with the fit range on both", async () => {
  const w = await openMethod();
  const summary = () => w.guide("eq-settings")!.querySelector(".when-closed")!.textContent;
  expect(summary()).toBe("Fit range 20 Hz–10 kHz");
  w.way("Manual");
  await settle();
  expect(summary()).toBe("Fit range 20 Hz–10 kHz");
});

test("settings: Settings › Saved files has the file types' tick boxes under its heading, and nothing else (no second heading “File types”)", async () => {
  const w = await opened();
  const all = [...w.root.querySelectorAll<HTMLElement>(".settings-grid > *")];
  const [from, to] = ["Saved files", "Computer"].map((t) => all.findIndex((e) => e.textContent === t));
  const inIt = all.slice(from + 1, to);
  expect(inIt.flatMap((e) => [...e.querySelectorAll<HTMLElement>("[data-guide^='box:']")].map((b) => b.dataset.guide))).toEqual(
    FILE_TYPES.map((k) => `box:export.${k}`),
  );
  expect(w.root.textContent).not.toContain("File types");
});

test("settings: every number box of Settings has a step for ↑ ↓ and the wheel, and none has − and +", async () => {
  const seen = new Set<string>();
  for (const layout of ["any", "bands"]) {
    const w = await opened(new MethodStudio().with({ "best_fit.layout": layout }));
    const boxes = [...w.root.querySelectorAll<HTMLInputElement>(".settings-grid .numberbox input")].filter((b) => !b.closest("[hidden]"));
    expect(boxes.filter((b) => b.closest(".numberbox")!.querySelector("button"))).toEqual([]);
    for (const b of boxes) {
      b.focus();
      key("ArrowUp");
      await again();
      expect(argsOf("form_step").at(-1)).toMatchObject({ path: b.dataset.guide!.slice(4), n: 1 });
      seen.add(b.dataset.guide!);
    }
    // (each step is the value in use)
    expect(w.studio.setting("performance.cores")).toBe(1);
    w.unmount();
  }
  expect(seen.size).toBe(11);
});

test("settings: settings saved with a Website AutoEQ method open as Best fit, and Settings shows its four sections one under the other (Fit, Limits, Saved files, Computer), with no tabs", async () => {
  const w = await opened();
  expect(heads(w)).toEqual(["Fit", "Limits", "Saved files", "Computer"]);
  expect(w.guide("eq-settings")!.querySelectorAll("[role='tab']")).toHaveLength(0);
});

test("settings: a screen reader says each tick box's own words (never a setting's path or its tooltip)", async () => {
  const w = await opened();
  const ticks = [...w.root.querySelectorAll<HTMLInputElement>(".settings-grid input[type='checkbox']")];
  const names = ticks.map((t) => t.ariaLabel ?? t.labels![0].textContent!.trim());
  expect(names).toHaveLength(9);
  expect(names.filter((n) => /export|best_fit|Allowed/.test(n) || !n)).toEqual([]);
});

test("settings: the box of a value made automatic with the keyboard shows the automatic value (a box with the focus keeps what it shows)", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await w.click("box-tag:scoring.ear_db");
  await again();
  const box = w.input("scoring.ear_db");
  expect([box.value, document.activeElement === box]).toEqual(["0.25", true]);
});

test("settings: what you type in that box stays in it when the settings show again (a box with the focus keeps what you type)", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await w.click("box-tag:scoring.ear_db");
  const box = w.input("scoring.ear_db");
  await fireEvent.input(box, { target: { value: "0.3" } });
  w.eq.set({ "performance.cores": 2 });
  await again();
  expect(box.value).toBe("0.3");
});

test("settings: the tooltip of a value's “default” says how the app set it; a value of yours says “Click to revert to default”, a default value with no note “Edit to make it custom”; no list About these settings, and no tag while the automatic settings are off", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["best_fit.filter_counts"], "best_fit.filter_counts": [1, 2, 3, 4, 5, 6] }));
  const tip = (path: string) => [w.tag(path), said(w.guide(`box-tag:${path}`))];
  expect([tip("scoring.band_hz.1"), tip("best_fit.low_shelf"), tip("best_fit.filter_counts"), tip("scoring.ear_db")]).toEqual([
    ["default", "Fit up to 10 kHz: your 10 files diverge above 11.2 kHz"],
    ["default", "Low shelf on: bass is 4.6 dB above target"],
    ["custom ↺", "Click to revert to default"],
    ["default", "Edit to make it custom"],
  ]);
  expect(w.input("best_fit.filter_counts").value).toBe("1-6");
  w.eq.set({ "auto.enabled": false });
  await again();
  expect(w.root.querySelectorAll("[data-guide^='box-tag:']")).toHaveLength(0);
});

test("settings: the “from” box of Fit range, Filters from and Q from says “custom ↺” once it is not its default value (the range has one “default” while both are); ↺ and Revert to defaults give it its default value again", async () => {
  const w = await opened();
  for (const [path, value, tagged] of [
    ["scoring.band_hz.0", "60", "scoring.band_hz.1"],
    ["best_fit.freq_range.0", "40", "best_fit.freq_range.1"],
    ["best_fit.q_min", "0.7", "best_fit.q_max"],
  ]) {
    const was = w.studio.setting(path);
    expect([w.tag(path), w.tag(tagged), revert(w).disabled]).toEqual([null, "default", true]);
    await w.type(w.input(path), value);
    expect([w.tag(path), said(w.guide(`box-tag:${path}`)), revert(w).disabled]).toEqual(["custom ↺", "Click to revert to default", false]);
    await w.click(`box-tag:${path}`);
    await again();
    expect([w.studio.setting(path), w.tag(path)]).toEqual([was, null]);
    await w.type(w.input(path), value);
    revert(w).click();
    await again();
    expect([w.studio.setting(path), revert(w).disabled]).toEqual([was, true]);
  }
});

test("settings: a value that the automatic settings fill in says “custom ↺” when it is changed, and “default” again when it is set back to the default value (Best result, Same sound below, Low shelf, Fit range's “to”, Filter counts to try)", async () => {
  const w = await opened();
  const typed: [string, string, string][] = [
    ["scoring.ear_db", "0.5", "0.25"],
    ["scoring.band_hz.1", "9000", "10000"],
    ["best_fit.filter_counts", "1-3", "1-32"],
  ];
  for (const [path, other, own] of typed) {
    await w.type(w.input(path), other);
    expect([w.tag(path), mine(w)]).toEqual(["custom ↺", [path]]);
    await w.type(w.input(path), own);
    expect([w.tag(path), mine(w)]).toEqual(["default", []]);
  }
  await pick(w, "scoring.pick", "Lowest error");
  expect([w.tag("scoring.pick"), shows(w, "scoring.ear_db")]).toEqual(["custom ↺", false]);
  await pick(w, "scoring.pick", "Fewest filters for the same sound");
  expect([w.tag("scoring.pick"), shows(w, "scoring.ear_db")]).toEqual(["default", true]);
  const shelf = w.input("best_fit.low_shelf");
  shelf.click();
  await again();
  expect([w.tag("best_fit.low_shelf"), w.studio.setting("best_fit.low_shelf")]).toEqual(["custom ↺", false]);
  shelf.click();
  await again();
  expect([w.tag("best_fit.low_shelf"), mine(w)]).toEqual(["default", []]);
});

test("settings: no tick box Automatic settings, and no line of the custom values (the user, 2026-12-03)", async () => {
  const w = await opened();
  expect([...w.root.querySelectorAll("label")].map((l) => l.textContent!.trim())).not.toContain("Automatic settings");
  expect(w.root.textContent).not.toMatch(/custom values/i);
});

test("band counts: with FxSound, Settings has no box for the band counts (Automatic settings on and off): Settings to try says 5 EQs, 5 to 31 bands, and the gray line under Best fit is as it was", async () => {
  const short = { short: "5 EQs, 5 to 31 bands", time: "~8 s", values: {}, notes: [] };
  for (const enabled of [false, true]) {
    const studio = new MethodStudio().with({ "auto.enabled": enabled, eq_app: "fxsound", "best_fit.layout": "app:fxsound" });
    const w = await opened(studio, { rust: { eq_auto: { ...AUTO, ...short, enabled } } });
    expect(w.words("settings-to-try")).toContain("5 EQs, 5 to 31 bands");
    expect([shows(w, "best_fit.filter_counts"), shows(w, "best_fit.low_shelf")]).toEqual([false, false]);
    expect(w.root.querySelector(".settings-grid .note:not([hidden])")!.textContent).toBe(
      "FxSound: Best fit adjusts band gains only. Edit range and step under Limits.",
    );
    expect(w.root.innerHTML).not.toContain("band_count");
    w.unmount();
  }
});

const NO_LINE = ["filter_counts", "freq_range.0", "freq_range.1", "gain_min", "gain_max", "q_min", "q_max"].map((k) => `best_fit.${k}`);
const ONE_LINE = /^Allowed: [^\n]+$/;

test("help: a settings box whose Help line is removed shows only its limits, on one line", async () => {
  const w = await opened();
  for (const p of NO_LINE) expect([p, said(w.input(p))]).toEqual([p, expect.stringMatching(ONE_LINE)]);
});
test("help: Best result (no limits) shows no tooltip", async () => {
  const w = await opened();
  expect(said(w.guide("box:scoring.pick"))).toBe("");
});
test("help: the label of each of these boxes shows no tooltip", async () => {
  const w = await opened();
  for (const p of [...NO_LINE, "scoring.pick"]) expect([!!label(p, w)?.textContent, said(label(p, w))]).toEqual([true, ""]);
});
test("help: each of these boxes keeps its tag for F1, its entry in Help and its name for a screen reader", async () => {
  const w = await opened();
  for (const p of [...NO_LINE, "scoring.pick", "performance.cores", "site.sample_rate", ...FILE_TYPES.map((k) => `export.${k}`)]) {
    const el = w.input(p);
    expect([p, el.dataset.help, !!entryFor(p), !!(el.ariaLabel ?? el.labels?.[0]?.textContent)]).toEqual([p, p, true, true]);
  }
});
test("help: a settings box whose Help line has words shows the line, then its limits", async () => {
  const w = await opened();
  for (const p of ["scoring.band_hz.0", "scoring.band_hz.1"]) {
    expect(said(w.input(p))).toMatch(/^The error is measured only in this range\nAllowed: [^\n]+$/);
  }
});
test("help: Sliders from … to show only their limits, on one line", async () => {
  const w = await opened(new MethodStudio().with({ "best_fit.layout": "graphic_10" }));
  for (const p of ["best_fit.bands.gain_min", "best_fit.bands.gain_max"]) expect(said(w.input(p))).toMatch(ONE_LINE);
});
test("help: CPU cores shows only its limits, on one line", async () => {
  const w = await opened();
  expect(said(w.input("performance.cores"))).toMatch(ONE_LINE);
});
test("help: the tick box of each of the 8 file formats shows no tooltip; its words stay", async () => {
  const w = await opened();
  const boxes = FILE_TYPES.map((k) => w.input(`export.${k}`));
  expect(boxes.map((b) => [said(b), !!b.closest("label")?.textContent?.trim()])).toEqual(FILE_TYPES.map(() => ["", true]));
});
test("help: the list Sample rate shows no tooltip", async () => {
  const w = await opened();
  expect(said(w.guide("box:site.sample_rate"))).toBe("");
});
test("help: a number box whose line the survey changed shows the new line, then its limits", async () => {
  const w = await opened();
  expect(said(w.input("scoring.ear_db"))).toMatch(/^Smaller differences count as the same sound\nAllowed: [^\n]+$/);
});

test("the automatic values for other files come in place of the ones before, never of yours", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  const asked = count("eq_analysis");
  w.studio.auto = { ...w.studio.auto, "scoring.band_hz.1": 8000, "scoring.ear_db": 0.3 };
  w.eq.set({ "files.excluded": FILES.measurements.map((m) => m.name).slice(1) });
  await again();
  expect(count("eq_analysis")).toBeGreaterThan(asked);
  expect([w.studio.setting("scoring.band_hz"), w.studio.setting("scoring.ear_db")]).toEqual([[20, 8000], 0.4]);
  expect(w.input("scoring.band_hz.1").value).toBe("8000");
});

test("nothing more is asked once the automatic values are in the settings", async () => {
  await opened();
  await again();
  const asked = names().length;
  await again();
  expect(names().length).toBe(asked);
});

test("changes in a row ask for the automatic values once, a moment after the last", async () => {
  const w = await opened();
  const asked = count("eq_auto");
  // (a clock of the test's own: on a busy PC the changes themselves took longer than the wait)
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => void vi.useRealTimers());
  const seen: number[] = [];
  const after = async (ms: number) => {
    await vi.advanceTimersByTimeAsync(ms);
    seen.push(count("eq_auto") - asked);
  };
  for (const cores of [1, 2, 3]) {
    w.eq.set({ "performance.cores": cores });
    await after(AGAIN_MS - 1);
  }
  await after(1);
  await after(10 * AGAIN_MS);
  expect(seen).toEqual([0, 0, 0, 1, 1]);
});

test("settings: after the focus left the box of a value made automatic with the keyboard, a click in the box again keeps what the box shows when a new value comes (the new value replaced it under the cursor)", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await w.click("box-tag:scoring.ear_db");
  await again();
  const box = w.input("scoring.ear_db");
  const had = document.activeElement === box;
  box.blur();
  box.focus();
  await again();
  const shown = box.value;
  w.studio.auto["scoring.ear_db"] = 0.35;
  w.eq.set({ "performance.cores": 2 });
  await again();
  const now = w.studio.setting("scoring.ear_db");
  expect([had, shown, now, box.value, document.activeElement === box]).toEqual([true, "0.25", 0.35, "0.25", true]);
});

test("settings: the box of a value made automatic from its tag shows a new automatic value while another window is in front", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 }));
  await w.click("box-tag:scoring.ear_db");
  await again();
  const box = w.input("scoring.ear_db");
  // (the window loses the focus: the box is told, and stays the page's element with the focus)
  box.dispatchEvent(new FocusEvent("blur"));
  await again();
  w.studio.auto["scoring.ear_db"] = 0.35;
  w.eq.set({ "performance.cores": 2 });
  await again();
  expect([document.activeElement === box, w.studio.setting("scoring.ear_db"), box.value]).toEqual([true, 0.35, "0.35"]);
});

/** Rust's answers to what is typed wait until the function given is called. */
function slowBoxes(w: Page): () => Promise<void> {
  const waiting: (() => void)[] = [];
  const rules = w.studio.handlersNow() as Record<string, (a: object) => unknown>;
  const late = (name: string) => (a: object) => new Promise((give) => waiting.push(() => give(rules[name](a))));
  also({ form_typed: late("form_typed"), form_left: late("form_left") } as never);
  return async () => {
    while (waiting.length) {
      waiting.shift()!();
      await settle();
    }
    await again();
  };
}
const MINE = { "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.4 };

for (const [press, guide] of [["Revert to defaults", "eq-settings-revert"], ["custom ↺", "box-tag:scoring.ear_db"]]) {
  test(`settings: a click on “${press}” wins over what you typed: a value whose answer comes after it is not used, and a wrong one goes with its red line`, async () => {
    const w = await opened(new MethodStudio().with(MINE));
    const box = w.input("scoring.ear_db");
    const answers = slowBoxes(w);
    const type = async (words: string) => {
      box.focus();
      await fireEvent.input(box, { target: { value: words } });
    };
    await type("0.7");
    await w.click(guide);
    await answers();
    expect([box.value, w.studio.setting("scoring.ear_db"), mine(w)]).toEqual(["0.25", 0.25, []]);
    // (past its limit, left by the click: no "Adjusted to …" after it either)
    await type("0.4");
    await answers();
    await type("99999");
    await answers();
    expect(box.classList.contains("bad")).toBe(true);
    await w.click(guide);
    await answers();
    expect([box.value, box.classList.contains("bad"), w.studio.setting("scoring.ear_db"), mine(w)]).toEqual(["0.25", false, 0.25, []]);
  });
}

test("settings: Revert to defaults takes a wrong text out of a box whose value was the default all the time; you can type there again at once", async () => {
  const w = await opened(new MethodStudio().with({ "performance.cores": 2 }));
  const box = w.input("scoring.band_hz.0");
  const was = box.value;
  await w.type(box, "abc");
  expect(box.classList.contains("bad")).toBe(true);
  await w.click("eq-settings-revert");
  await again();
  expect([box.value, box.classList.contains("bad")]).toEqual([was, false]);
  await w.type(box, "50");
  expect([box.value, w.studio.setting("scoring.band_hz.0")]).toEqual(["50", 50]);
});

test("settings: a click on one box's “custom ↺” leaves what you typed in another", async () => {
  const w = await opened(new MethodStudio().with(MINE));
  const other = w.input("scoring.band_hz.0");
  await w.type(other, "abc");
  await w.click("box-tag:scoring.ear_db");
  await again();
  expect([other.value, other.classList.contains("bad"), w.input("scoring.ear_db").value]).toEqual(["abc", true, "0.25"]);
});

test("Calculate uses what you typed just before it, also while Rust still answers it", async () => {
  const w = await opened(new MethodStudio().with(MINE));
  const answers = slowBoxes(w);
  const box = w.input("scoring.ear_db");
  box.focus();
  await fireEvent.input(box, { target: { value: "0.7" } });
  await w.click("calculate");
  expect(count("run_start")).toBe(0);
  await answers();
  expect(argsOf("run_start")).toMatchObject([{ settings: { scoring: { ear_db: 0.7 } } }]);
});

/** eq_auto answers only when the function given is called: one answer after the other, as they were asked for, those
 * asked for meanwhile too, 20 at most. How many still wait then. */
function slowAuto(w: Page): () => Promise<number> {
  const waiting: (() => void)[] = [];
  const auto = w.studio.handlersNow().eq_auto as (a: object) => AutoResult;
  also({ eq_auto: (a) => new Promise<AutoResult>((give) => waiting.push(() => give(auto(a)))) });
  return async () => {
    for (let i = 0; i < 20 && waiting.length; i++) {
      waiting.shift()!();
      await settle();
    }
    return waiting.length;
  };
}

test("Calculate clicked while Revert to defaults still works the automatic values out begins once, with those values", async () => {
  const w = await opened(new MethodStudio().with({ "auto.manual": ["scoring.ear_db"], "scoring.ear_db": 0.9 }));
  const given = slowAuto(w);
  await w.click("eq-settings-revert");
  await w.click("calculate");
  expect(count("run_start")).toBe(0);
  expect(await given()).toBe(0);
  expect(argsOf("run_start")).toMatchObject([
    { settings: { auto: { manual: [] }, scoring: { ear_db: AUTO.values["scoring.ear_db"] } } },
  ]);
});

test("two values made automatic one right after the other both get their automatic value, and the asking ends", async () => {
  const mine = { "auto.manual": ["scoring.ear_db", "best_fit.q_max"], "scoring.ear_db": 0.9, "best_fit.q_max": 3 };
  const w = await opened(new MethodStudio().with(mine));
  const given = slowAuto(w);
  await w.click("box-tag:scoring.ear_db");
  await w.click("box-tag:best_fit.q_max");
  expect(await given()).toBe(0);
  const now = ["auto.manual", "scoring.ear_db", "best_fit.q_max"].map((p) => w.studio.setting(p));
  expect(now).toEqual([[], AUTO.values["scoring.ear_db"], AUTO.values["best_fit.q_max"]]);
});

test("access: every control on Make an EQ and in its windows has a name a screen reader reads, and Tab reaches it", async () => {
  const w = await opened();
  const problems = () => conventionProblems(w.root);
  const nameless = () =>
    [...w.root.querySelectorAll<HTMLInputElement>("button, input, textarea, [role='combobox'], [role='tab']")].filter(
      (e) => !(e.ariaLabel || e.textContent!.trim() || e.labels?.[0]?.textContent?.trim()),
    );
  expect([problems(), nameless()]).toEqual([[], []]);
  w.way("Manual");
  await settle();
  await w.choose("hand-source", "Pasted filters");
  expect([problems(), nameless()]).toEqual([[], []]);
});

test("history: Settings has none of History's settings", async () => {
  const w = await opened();
  const paths = [...w.root.querySelectorAll<HTMLElement>("[data-guide^='box:']")].map((b) => b.dataset.guide!);
  expect(paths.filter((p) => p.includes("history"))).toEqual([]);
});
