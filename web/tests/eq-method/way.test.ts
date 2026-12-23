// Automatic and Manual (test_make_way.py, test_page.py, test_page_rules.py, test_features_page.py and
// test_help_tags.py's checks of them, names kept), and Your EQ app (test_eq_app_list.py, test_opening.py).

import { tick } from "svelte";
import { beforeEach, expect, test, vi } from "vitest";
import type { AppState } from "../../src/lib/api/types/AppState.gen";

import { runsOf } from "../../src/screens/eq/method/runs.svelte";
import { appNote } from "../../src/screens/eq/method/words";
import { savesDone } from "../../src/screens/eq/layout/saves";
import { argsOf, count, FEATURES } from "../eq/fixture";
import { also, cmdError, conventionProblems } from "../kit";
import { fromRust } from "../main/fixture";
import { AUTO, line, META, MethodStudio, openMethod, peak, profileEq, profileRow, settle, told, type Page } from "./fixture";
import { inSight } from "./sight";

beforeEach(() => inSight());

const hand = { ui: { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: "hand" } } as unknown as Partial<AppState>;
/** The parts of EQ method in sight, by their names. */
const parts = (w: Page) =>
  ["eq-app", "make-way", "settings-to-try", "hand-source", "hand-paste-name", "hand-paste", "eq-settings", "calculate", "hand-start", "hand-add"].filter((g) => w.guide(g));

test("make the EQ: Your EQ app first, then the two ways as tabs (their words lined up with the labels), then only the chosen way's steps (Settings to try and Calculate, or Start from and Start), their boxes in one column; Settings in one place with either tab", async () => {
  const w = await openMethod();
  expect(parts(w)).toEqual(["eq-app", "make-way", "settings-to-try", "eq-settings", "calculate"]);
  expect(w.wayNow()).toBe("Automatic");
  const inOrder = [...w.root.closest(".panel")!.querySelectorAll<HTMLElement>("[data-guide='eq-app'], [data-guide='make-way'], [data-guide='settings-to-try'], [data-guide='eq-settings'], [data-guide='calculate']")];
  expect(inOrder.map((e) => e.dataset.guide)).toEqual(["eq-app", "make-way", "settings-to-try", "eq-settings", "calculate"]);
  w.way("Manual");
  await settle();
  expect(w.wayNow()).toBe("Manual");
  expect(parts(w)).toEqual(["eq-app", "make-way", "hand-source", "eq-settings", "hand-start", "hand-add"]);
  expect(conventionProblems(w.root)).toEqual([]);
});

test("make the EQ: the tab you click is kept for the next start; one the app shows (a run, an EQ by hand begun elsewhere) isn't, and an EQ by hand shows By hand", async () => {
  const w = await openMethod();
  w.way("Manual");
  await settle();
  expect(argsOf("app_set_ui")).toEqual([{ key: "make_way", value: "hand" }]);
  w.way("Automatic");
  await settle();
  expect(argsOf("app_set_ui").at(-1)).toEqual({ key: "make_way", value: "auto" });
  // (an EQ by hand begun from Profiles shows Manual, and a calculation Automatic: neither is kept)
  w.studio.profileEqs = { p1: profileEq("HD 600 quiet", [peak(100, 3)]) };
  w.eq.editProfile("p1");
  await settle();
  expect(w.wayNow()).toBe("Manual");
  expect(count("app_set_ui")).toBe(2);
});

test("Manual, kept from the last start, shows as the page opens", async () => {
  const studio = new MethodStudio();
  studio.profiles = [profileRow("p1", "HD 600 quiet")];
  const w = await openMethod({ studio, app: hand });
  expect(w.wayNow()).toBe("Manual");
  expect(await w.rows("hand-source")).toContain("Profile: HD 600 quiet");
});

test("make the EQ: Add filter shows only with An empty EQ, and the Name and Filters boxes only on Manual with Pasted filters", async () => {
  const w = await openMethod({ app: hand });
  const seen: Record<string, string[]> = {};
  for (const source of await w.rows("hand-source")) {
    await w.choose("hand-source", source);
    seen[source] = parts(w).filter((g) => ["hand-add", "hand-paste-name", "hand-paste"].includes(g));
  }
  expect(seen).toEqual({
    "An empty EQ": ["hand-add"],
    "A copy of the selected EQ": [],
    "An EQ file": [],
    "Pasted filters": ["hand-paste-name", "hand-paste"],
    "A device's profile (none)": [],
  });
  await w.choose("hand-source", "Pasted filters");
  w.way("Automatic");
  await settle();
  expect(parts(w)).not.toContain("hand-paste");
});

test("eq page: By hand's Start from lists an EQ's sources in the order every such list has (an empty EQ, a copy of the selected EQ, an EQ file, pasted filters), then the devices' profiles", async () => {
  const studio = new MethodStudio();
  studio.profiles = [profileRow("b", "EQ 10", "Headphones, Speakers"), profileRow("a", "EQ 2")];
  const w = await openMethod({ studio, app: hand });
  expect(await w.rows("hand-source")).toEqual([
    "An empty EQ",
    "A copy of the selected EQ",
    "An EQ file",
    "Pasted filters",
    "Profile: EQ 2",
    "Profile: EQ 10  ·  Headphones, Speakers",
  ]);
});

test("make the EQ: the ⓘ of Start from has the words of the selected item only, and with no profile the bubble at Start says the same words without the sentence about the filters", async () => {
  const w = await openMethod({ app: hand });
  const about = () => w.guide("hand-source-about")!.getAttribute("aria-description");
  expect(about()).toBe("Double-click the graph or click Add filter to add bands");
  await w.choose("hand-source", "Pasted filters");
  expect(about()).toBe("Paste Equalizer APO, REW, or line-by-line filters in the Filters box and click Start");
  await w.choose("hand-source", "A device's profile (none)");
  const none = "No device profiles yet. Add one in Devices first, then select it here.";
  expect(about()).toBe(none);
  await w.click("hand-start");
  expect(told()).toBe(none);
  expect(runsOf(w.eq).list).toEqual([]);
});

test("a profile's words are how its edits get back to it, and the profiles are read again after a change of one", async () => {
  const studio = new MethodStudio();
  studio.profiles = [profileRow("p1", "HD 600 quiet")];
  studio.profileEqs = { p1: profileEq("HD 600 quiet", [peak(100, 3)]) };
  const w = await openMethod({ studio, app: hand });
  await w.choose("hand-source", "Profile: HD 600 quiet");
  expect(w.guide("hand-source-about")!.getAttribute("aria-description")).toBe(
    "Edit a device profile's filters, then click Use on device › Update to save back to it",
  );
  studio.profiles = [profileRow("p1", "HD 600 loud")];
  await fromRust("switcher", { what: "profiles" });
  await settle();
  expect(w.guide("hand-source")!.textContent).toContain("Profile: HD 600 loud");
  // (one that is gone gives its place to An empty EQ)
  studio.profiles = [];
  await fromRust("switcher", { what: "profiles" });
  await settle();
  expect(w.guide("hand-add")).not.toBeNull();
});

test("features: a hidden tab is not gone to (Automatic stays)", async () => {
  const w = await openMethod({ app: hand, shown: FEATURES.filter((f) => f !== "manual") });
  expect(w.guide("make-way")).toBeNull();
  expect(parts(w)).toEqual(["eq-app", "settings-to-try", "eq-settings", "calculate"]);
  // (an EQ by hand can still come from Profiles: Automatic stays, and the choice of Manual with it)
  w.studio.profileEqs = { p1: profileEq("HD 600 quiet", [peak(100, 3)]) };
  w.eq.editProfile("p1");
  await settle();
  expect(w.eq.shown?.filters).toEqual([peak(100, 3)]);
  expect(parts(w)).toContain("calculate");
  expect(count("app_set_ui")).toBe(0);
});

test("Settings hides with its feature, and what it held is Rust's to put aside", async () => {
  const w = await openMethod({ shown: FEATURES.filter((f) => f !== "settings") });
  expect(w.guide("eq-settings")).toBeNull();
  expect(w.guide("calculate")).not.toBeNull();
});

test("help: the tabs Automatic and Manual show no tooltip and keep their name", async () => {
  const w = await openMethod();
  const tabs = [...w.guide("make-way")!.querySelectorAll("[role='tab']")];
  expect(tabs.map((t) => t.textContent!.trim())).toEqual(["Automatic", "Manual"]);
  expect(tabs.map((t) => t.getAttribute("aria-description"))).toEqual([null, null]);
});

test("what was typed for Manual, the EQs made and Settings open come back with the page after the window was away", async () => {
  const w = await openMethod({ app: hand });
  await w.choose("hand-source", "Pasted filters");
  await w.settings();
  w.guide<HTMLTextAreaElement>("hand-paste")!.value = "100 3 1";
  w.guide("hand-paste")!.dispatchEvent(new Event("input"));
  runsOf(w.eq).begin({ filters: [peak(100, 3)], source: "from scratch" });
  w.eq.edit([peak(100, 5)]);
  await savesDone();
  await fromRust("window-hiding");
  await settle();
  const kept = argsOf("session_save").at(-1)!;
  w.unmount();

  const again = await openMethod({ app: hand, rust: { session_load: kept as never } });
  expect(again.guide<HTMLTextAreaElement>("hand-paste")!.value).toBe("100 3 1");
  expect((again.guide("eq-settings") as HTMLDetailsElement).open).toBe(true);
  const runs = runsOf(again.eq);
  expect(again.eq.shown).toMatchObject({ id: "run:1:1", filters: [peak(100, 5)] });
  expect([runs.list.length, runs.orig, runs.edited]).toEqual([1, [peak(100, 3)], true]);
  expect(runs.begin({ filters: [], source: "from scratch" }).n).toBe(2);
});

// ---------------------------------------------------------------- Your EQ app

const app = (key: string) => META.eq_apps.find((a) => a.key === key)!;
const GENERIC = ["other", "other_graphic_10", "other_graphic_15", "other_graphic_31", "other_bands"];
const rowOf = (key: string) => {
  const a = app(key);
  return `${a.name}  ·  ${a.generic ? a.spec : a.platforms.join(", ")}`;
};
const shownRows = (w: Page) =>
  [...w.root.querySelectorAll<HTMLElement>(".settings-grid .field:not([hidden]) > .label")].map((l) => l.textContent);

test("Your EQ app: its box says in its tooltip what it sets", async () => {
  const w = await openMethod();
  expect(w.root.querySelector("[data-guide='eq-app']")!.getAttribute("aria-description")).toContain("Sets the filter limits and the file type");
});

test("Your EQ app: the five entries for an EQ that isn't listed are its first rows, in their order, pinned; the apps follow A to Z, each with its platforms", async () => {
  const w = await openMethod();
  const rows = await w.rows("eq-app");
  expect(rows.slice(0, 5)).toEqual([
    "Other parametric EQ, or not sure  ·  no limits",
    "Other graphic EQ  ·  10 bands",
    "Other graphic EQ  ·  15 bands",
    "Other graphic EQ  ·  31 bands",
    "Other graphic EQ  ·  your own bands",
  ]);
  const apps = rows.slice(5);
  expect(apps).toEqual([...apps].sort((a, b) => a.localeCompare(b, "en", { sensitivity: "base", numeric: true })));
  expect([...apps].sort()).toEqual(META.eq_apps.filter((a) => !a.generic).map((a) => rowOf(a.key)).sort());
});

test("Your EQ app: each entry sets its layout; the band rows show only with your own bands, the sliders' rows with a graphic EQ, the filters' ranges with a parametric one; each generic entry saves the Equalizer APO file", async () => {
  const w = await openMethod();
  const FREE = ["Filters from (Hz)", "Gain from (dB)", "Q from"];
  const SLIDERS = ["Sliders from (dB)", "Slider step (dB)"];
  const rows: Record<string, string[]> = {
    other: FREE,
    other_graphic_10: SLIDERS,
    other_graphic_15: SLIDERS,
    other_graphic_31: SLIDERS,
    other_bands: ["Band frequencies (Hz)", "Q of each band", ...SLIDERS],
    qudelix_5k: FREE,
  };
  const all = [...FREE, ...SLIDERS, "Band frequencies (Hz)", "Q of each band"];
  for (const [key, want] of Object.entries(rows)) {
    if (!META.eq_apps.some((a) => a.key === key)) continue;
    await w.choose("eq-app", rowOf(key));
    expect(w.studio.setting("eq_app")).toBe(key);
    expect(w.studio.setting("best_fit.layout")).toBe(app(key).layout);
    expect(shownRows(w).filter((r) => all.includes(r!)).sort()).toEqual([...want].sort());
    if (GENERIC.includes(key)) {
      const saved = Object.entries(w.studio.setting("export") as object).filter(([, v]) => v === true);
      expect(saved).toEqual([["apo", true]]);
    }
  }
});

test("Your EQ app: the ⓘ of each generic entry gives its line of limits", async () => {
  const w = await openMethod();
  for (const key of GENERIC) {
    await w.choose("eq-app", rowOf(key));
    expect(w.guide("eq-app-about")!.getAttribute("aria-description")).toBe(app(key).note);
  }
});

test("Your EQ app: with your own bands, the line in Settings says where to enter them", async () => {
  const w = await openMethod();
  await w.choose("eq-app", rowOf("other_bands"));
  const note = () => w.root.querySelector(".settings-grid .note:not([hidden])")?.textContent;
  expect(note()).toBe("Your bands: Best fit adjusts band gains only. Edit bands, range and step under Limits.");
  await w.choose("eq-app", rowOf("other_graphic_10"));
  expect(note()).toBe("10-band graphic EQ: Best fit adjusts band gains only. Edit range and step under Limits.");
  await w.choose("eq-app", rowOf("other"));
  expect(note()).toBeUndefined();
});

test("Settings: no Layout row and no box for the layout (Your EQ app sets it)", async () => {
  const w = await openMethod();
  expect(shownRows(w)).not.toContain("Layout");
  expect(w.guide("box:best_fit.layout")).toBeNull();
});

test("Your EQ app: with no app chosen the box shows the gray placeholder “Select your EQ app”, which is no row of the list (“Other parametric EQ, or not sure” is its first row); choosing that row works as before; with no app again the placeholder shows again", async () => {
  const w = await openMethod();
  const box = () => w.guide("eq-app")!;
  expect(box().classList.contains("placeholder")).toBe(true);
  expect(box().querySelector(".shown")!.textContent).toBe("Select your EQ app");
  expect((await w.rows("eq-app"))[0]).toBe("Other parametric EQ, or not sure  ·  no limits");
  await w.choose("eq-app", rowOf("other"));
  expect(box().classList.contains("placeholder")).toBe(false);
  expect(w.studio.setting("eq_app")).toBe("other");
  w.eq.set({ eq_app: "" });
  await tick();
  expect(box().querySelector(".shown")!.textContent).toBe("Select your EQ app");
});

test("Your EQ app: the ⓘ after its label is hidden while no app is chosen, and shows for “Other parametric EQ, or not sure”", async () => {
  const w = await openMethod();
  expect(w.guide("eq-app-about")).toBeNull();
  await w.choose("eq-app", rowOf("other"));
  expect(w.guide("eq-app-about")!.ariaLabel).toBe("About Your EQ app");
});

/** The link Source in the bubble of Your EQ app's ⓘ, clicked. */
async function source(w: Page): Promise<void> {
  await w.click("eq-app-about");
  const links = [...document.querySelectorAll<HTMLElement>("[data-layer] a, [data-layer] button")];
  links.find((e) => e.textContent?.trim() === "Source")!.click();
  await settle();
}

const SHAPES = "Band shapes for this app aren't published, so the actual EQ may differ slightly from the preview";
test("make the EQ: the ⓘ of Your EQ app shows the one line of limits of the app and no steps to load the EQ; the sentence about band shapes that are not published follows it for an app with “approx” only; no words about another layout", () => {
  const note = (more: object) => appNote({ ...app("peace"), note: "10 fixed bands", source: null, ...more } as never);
  expect([note({}), note({ approx: true }), note({ approx: true, how: "Set its sliders." }), appNote(undefined)]).toEqual([
    "10 fixed bands",
    `10 fixed bands. ${SHAPES}`,
    `10 fixed bands. ${SHAPES}`,
    "",
  ]);
});

test("make the EQ: the ⓘ of Your EQ app, each app of the list: its one line of limits and the link Source; the sentence about band shapes only for the 6 apps whose maker does not publish them", async () => {
  const w = await openMethod();
  const opened: unknown[] = [];
  also({ open_url: (a) => (opened.push(a.url), null) });
  expect(META.eq_apps.filter((a) => a.approx)).toHaveLength(6);
  for (const a of META.eq_apps.filter((x) => !x.generic)) {
    w.eq.set({ eq_app: a.key });
    await tick();
    expect(w.guide("eq-app-about")!.getAttribute("aria-description")).toBe(
      `${a.note}${a.approx ? `. ${SHAPES}` : ""} Source`,
    );
  }
  w.eq.set({ eq_app: "peace" });
  await tick();
  await source(w);
  expect(opened).toEqual([app("peace").source]);
});

test("Your EQ app: with Offline on, the ⓘ's link Source says so in the window's message for 6 seconds, with no box to close", async () => {
  const offline = "Offline: untick Offline in Settings to open websites";
  const refuses = () => {
    throw cmdError("offline", offline);
  };
  const w = await openMethod({ studio: new MethodStudio().with({ eq_app: "peace" }), rust: { open_url: refuses } });
  const say = vi.spyOn(w.eq, "say");
  await source(w);
  expect([line(), document.querySelector("dialog[open]")]).toEqual([offline, null]);
  expect(say.mock.calls).toEqual([[offline, { ms: 6000 }]]);
});

test("band counts: Peace shows Filter counts to try, and its ⓘ reads “Up to 31 bands · ±30 dB”", async () => {
  const w = await openMethod();
  await w.choose("eq-app", rowOf("peace"));
  expect(shownRows(w)).toContain("Filter counts to try");
  expect(w.guide("eq-app-about")!.getAttribute("aria-description")).toBe("Up to 31 bands · ±30 dB Source");
});

test("ui: your EQ app sets the method and Save writes exactly its file", async () => {
  const w = await openMethod();
  await w.choose("eq-app", rowOf("wavelet"));
  const on = Object.entries(w.studio.setting("export") as object).filter(([, v]) => v === true);
  expect([w.studio.setting("best_fit.layout"), on]).toEqual([app("wavelet").layout, [[app("wavelet").file, true]]]);
  expect(argsOf("features_set").at(-1)).toMatchObject({ app_chosen: true, settings: { eq_app: "wavelet" } });
});

test("a graphic EQ app's sliders have its range and steps, within the limits", async () => {
  const w = await openMethod();
  for (const a of META.eq_apps.filter((x) => x.kind === "graphic" && x.bands_gain)) {
    w.eq.set({ "best_fit.bands.gain_min": -1, "best_fit.bands.gain_max": 1 });
    await w.choose("eq-app", rowOf(a.key));
    const { gain_min, gain_max, step } = w.studio.setting("best_fit.bands") as Record<string, number>;
    expect([a.key, gain_min, gain_max, step]).toEqual([a.key, Math.max(a.bands_gain![0], -16), Math.min(a.bands_gain![1], 35), a.bands_step ?? 0.1]);
  }
});

test("ui: your EQ app names the file types of yours that it unticks (not the one the EQ app before set), with their place", async () => {
  const studio = new MethodStudio().with({ "export.convolution": true, "export.poweramp": true, "export.graphic": true });
  const w = await openMethod({ studio });
  await w.choose("eq-app", rowOf("wavelet"));
  expect(line()).toBe("Unticked Poweramp (.json) and impulse response (.wav) in Settings › Saved files");
  w.eq.say("another");
  await tick();
  // (GraphicEQ was Wavelet's, not yours)
  await w.choose("eq-app", rowOf("peace"));
  expect(line()).toBe("another");
  for (const f of ["poweramp", "uapp", "rockbox"]) w.eq.set({ [`export.${f}`]: true });
  await tick();
  await w.choose("eq-app", rowOf("other"));
  expect(line()).toBe("Unticked Poweramp (.json), USB Audio Player PRO (.xml), and Rockbox (.cfg) in Settings › Saved files");
});

// ---------------------------------------------------------------- Settings to try

const tries = (w: Page) => w.guide("settings-to-try")!.querySelector("p")!;

test("make an EQ: with no curves (no measurement), Settings to try still says what a run tries and how long it takes (it had no value)", async () => {
  const studio = new MethodStudio();
  studio.files.measurements = [];
  const w = await openMethod({ studio });
  expect(w.eq.curves).toBeNull();
  expect(tries(w).textContent).toBe("36 EQs, 1 to 32 filters · ~3.3 min");
  expect(count("eq_analysis")).toBe(0);
});

test("help: the row Settings to try has no tooltip of its own and a screen reader reads only its name; the text of the row keeps its tooltip", async () => {
  const w = await openMethod();
  const row = w.guide("settings-to-try")!;
  expect([row.ariaLabel, row.getAttribute("aria-description")]).toEqual(["Settings to try", null]);
  expect(tries(w).getAttribute("aria-description")).toBe(`${AUTO.search} · Est. time: ${AUTO.time}`);
});

test("an error of the automatic settings is cut in its line and whole in its tooltip", async () => {
  const words = "The automatic settings couldn't be worked out, as the measurement has no data between 20 Hz and 20 kHz";
  const fails = () => {
    throw cmdError("words", words);
  };
  const w = await openMethod({ rust: { eq_auto: fails } });
  expect(tries(w).textContent).toMatch(/^The automatic settings couldn't .{20,30}…$/);
  expect(tries(w).textContent!.length).toBeLessThanOrEqual(60);
  expect(tries(w).getAttribute("aria-description")).toBe(words);
});

