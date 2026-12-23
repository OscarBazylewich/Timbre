// Target and Measurement: the lists, the lines under them, Add, Adjust, Rig change, Other measurements and History's
// line. Ported from tests\ui\test_page.py, test_opening.py, test_settings_places.py, test_features_page.py,
// test_run_and_result.py, test_fixes_kept.py, test_help_tags.py and test_adjust.py (names kept).

import { fireEvent, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import { deviceOf, devicesOf, stem } from "../../src/screens/eq/layout/files";
import { dayOf, previously } from "../../src/screens/eq/layout/history";
import { boxes } from "../../src/screens/main/boxes.svelte";
import cases from "../../../rust/store/tests/fixtures/store.json";
import { fromRust } from "../main/fixture";
import { also, cmdError, dialogs } from "../kit";
import { argsOf, box, count, FEATURES, FILES, NOTHING_YET, openEq, press, Studio, told } from "./fixture";
import { giveParts } from "./parts";

beforeEach(() => {
  giveParts();
  boxes.clear();
});

type W = Awaited<ReturnType<typeof openEq>>;
const list = (w: W, kind: "target" | "measurement") =>
  w.guide(`${kind}-list`)!.querySelector(".shown")!.textContent!.replace(/\s+/g, " ").trim();
const rows = () => [...document.querySelectorAll<HTMLElement>(".select-list [role='option']")];
const text = (el: Element) => el.textContent!.replace(/\s+/g, " ").trim();
async function choose(w: W, kind: "target" | "measurement", words: string) {
  await fireEvent.click(w.guide(`${kind}-list`)!);
  await fireEvent.click(rows().find((r) => text(r) === words)!);
}

test("look: with a measurement again, the line under Measurement shows its files", async () => {
  const studio = new Studio(NOTHING_YET);
  also(studio.handlers());
  const w = await openEq();
  expect([list(w, "target"), list(w, "measurement"), w.words("measurement-files"), w.title()]).toEqual([
    "No targets: click Find or Add",
    "No measurements: click Find or Add",
    null,
    "",
  ]);
  studio.files = structuredClone(FILES);
  studio.settings = { ...studio.settings, files: { active_target: "Flat.txt", excluded: ["IE 900.txt"] } };
  await told({ type: "InputsChanged" });
  await waitFor(() => expect(w.title()).toBe("HD 600 → Flat"));
  expect([list(w, "target"), list(w, "measurement"), w.words("measurement-files")]).toEqual([
    "Flat",
    "HD 600 (2 files)",
    "2 files selected · measured on 711",
  ]);
});

test("with no file ticked, Measurement shows “Select a measurement” in gray, no name of one that isn't in use, and no line under it", async () => {
  const studio = new Studio({ ...FILES, measurements: FILES.measurements.map((m) => ({ ...m, included: false })) });
  also(studio.handlers());
  const w = await openEq();
  const box = w.guide("measurement-list")!;
  expect([list(w, "target"), list(w, "measurement"), box.classList.contains("placeholder"), w.words("measurement-files")]).toEqual([
    "Harman 2018",
    "Select a measurement",
    true,
    null,
  ]);
  await choose(w, "measurement", "HD 600 (2 files)");
  await waitFor(() => expect(w.title()).toBe("HD 600 → Harman 2018"));
  expect(list(w, "measurement")).toBe("HD 600 (2 files)");
});

test("files of several measurements ticked (added together): the line under Measurement counts them all, and says of how many measurements, with every rig", async () => {
  also(new Studio({ ...FILES, measurements: FILES.measurements.map((m) => ({ ...m, included: true })) }).handlers());
  const w = await openEq();
  expect(w.words("measurement-files")).toBe("3 files selected from 2 measurements · measured on 5128, 711");
});

test("Make an EQ: the names of devices given one at a time read as a list does", () => {
  // (Rust's own answers for one name: store::inputs::device_name)
  const single = (cases.inputs.device_name as [string[], string][]).filter(([names]) => names.length === 1);
  expect(single.length).toBeGreaterThan(3);
  expect(single.map(([[name]]) => deviceOf(name))).toEqual(single.map(([, device]) => device));
  expect(["HD 6.5.txt", "no-ending", ".hidden", "a..txt"].map(stem)).toEqual(["HD 6.5", "no-ending", ".hidden", "a."]);
});

test("the lists: targets without their extension and measurements by device, A to Z with numbers as numbers", async () => {
  const names = ["IE 900.txt", "IE 80 R2.txt", "IE 80 L1.txt", "ie 80 left.csv"];
  const inputs = { ...FILES, measurements: names.map((name) => ({ name, included: name === "IE 900.txt" })) };
  expect(devicesOf(inputs).map((d) => [d.name, d.files.map((f) => f.name)])).toEqual([
    ["IE 80", ["IE 80 L1.txt", "IE 80 R2.txt"]],
    ["ie 80", ["ie 80 left.csv"]],
    ["IE 900", ["IE 900.txt"]],
  ]);
  const studio = new Studio({ ...inputs, targets: ["T9.txt", "T10.txt"], active_target: "" });
  also(studio.handlers());
  const w = await openEq();
  await fireEvent.click(w.guide("target-list")!);
  expect([list(w, "target"), rows().map(text)]).toEqual(["T9", ["T9", "T10"]]);
});

test("a target or a device chosen: only its files are ticked, saved in that moment, then the curves; the answer of the first when two are chosen quickly doesn't come back over the second", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  await choose(w, "measurement", "IE 900 (1 file)");
  await waitFor(() => expect(w.title()).toBe("IE 900 → Harman 2018"));
  expect((argsOf("eq_save_settings")[0].settings as { files: object }).files).toEqual({
    active_target: "Harman 2018.txt",
    excluded: ["HD 600 L.txt", "HD 600 R.txt"],
  });
  expect(w.words("measurement-files")).toBe("1 file selected · measured on 5128");
  await choose(w, "target", "Flat");
  await choose(w, "target", "Diffuse field 5128");
  await waitFor(() => expect(w.title()).toBe("IE 900 → Diffuse field 5128"));
  expect(list(w, "target")).toBe("Diffuse field 5128");
});

test("a choice that can't be saved is said, and the curves stay", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  also({
    eq_save_settings: () => {
      throw cmdError("words", "settings.json is open in another program");
    },
  });
  const curves = count("eq_curves");
  await choose(w, "target", "Flat");
  await waitFor(() =>
    expect(document.querySelector("[data-layer]")?.textContent).toContain(
      "Couldn't apply selection: settings.json is open in another program",
    ),
  );
  expect(count("eq_curves")).toBe(curves);
});

test("make an EQ: Add of one file with too few points names the file one time", async () => {
  // (Rust writes the words; the page shows them as they are, in the box titled Add)
  const studio = new Studio();
  also(studio.handlers());
  const said = ["Couldn't add short.txt: at least 10 points needed", "Couldn't add big.txt: over 20 MB"];
  also({ files_add: (a) => ({ kind: "target", name: "", names: [], said, settings: a.settings!, inputs: studio.inputs() }) });
  dialogs.answer("open many", ["C:\\short.txt", "C:\\big.txt"]);
  const w = await openEq();
  await fireEvent.click(w.guide("target-add")!);
  await fireEvent.click([...document.querySelectorAll(".mi")].find((m) => text(m) === "From this PC")!);
  await waitFor(() => expect(box("Add")).not.toBeNull());
  expect(box("Add")!.querySelector(".win-body")!.textContent).toBe(said.join("\n\n"));
  expect([dialogs.asked[0], argsOf("files_add")]).toEqual([
    ["open many", "Add target files"],
    [{ paths: ["C:\\short.txt", "C:\\big.txt"], kind: "target", settings: expect.any(Object) }],
  ]);
  press(box("Add")!, "OK");
  // (Windows' file window begins in your user folder, with the kinds of files Rust reads)
  expect(argsOf("plugin:dialog|open")[0].options).toMatchObject({
    multiple: true,
    defaultPath: "C:\\Users\\you",
    filters: [
      { name: "Frequency response", extensions: ["txt", "csv", "frd", "tsv"] },
      { name: "All files", extensions: ["*"] },
    ],
  });
});

test("make an EQ: Add of two measurement files, one with too few points: the message names the two files that were not added, then the file with the problem", async () => {
  also(new Studio().handlers());
  also({
    files_add: () => {
      throw cmdError("words", "Couldn't add a.txt, b.txt: b.txt: at least 10 points needed");
    },
  });
  const w = await openEq();
  await fireEvent.click(w.guide("measurement-add")!);
  const fromPc = () => fireEvent.click([...document.querySelectorAll(".mi")].find((m) => text(m) === "From this PC")!);
  await fromPc();
  await waitFor(() => expect(dialogs.asked).toHaveLength(1));
  expect(count("files_add")).toBe(0); // (the file window cancelled)
  dialogs.answer("open many", ["C:\\a.txt", "C:\\b.txt"]);
  await fireEvent.click(w.guide("measurement-add")!);
  await fromPc();
  await waitFor(() => expect(box("Add")?.textContent).toContain("Couldn't add a.txt, b.txt: b.txt: at least 10 points needed"));
  expect(dialogs.asked[0]).toEqual(["open many", "Add measurement files"]);
});

test("Find on the Target row and on the Measurement row opens Find for that kind; its tooltip says what it searches", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const tips = ["target", "measurement"].map((kind) => w.guide(`${kind}-find`)!.getAttribute("aria-description"));
  expect(tips).toEqual(Array(2).fill("Find in local files and online databases"));
  for (const kind of ["target", "measurement"]) await fireEvent.click(w.guide(`${kind}-find`)!);
  await waitFor(() =>
    expect(argsOf("win_open").map((a) => [a.label, (a.args as { kind: string }).kind])).toEqual([
      ["find", "target"],
      ["find", "measurement"],
    ]),
  );
});

test("add: with the feature Trace in sight, Add… of Target and of Measurement is a menu: From this PC… (the files of that row) and Trace a graph image… (the tracer)", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  for (const kind of ["target", "measurement"]) {
    await fireEvent.click(w.guide(`${kind}-add`)!);
    const items = [...document.querySelectorAll(".mi")];
    expect(items.map(text)).toEqual(["From this PC", "Trace a graph image"]);
    await fireEvent.click(items[1]);
  }
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["tracer", "tracer"]));
});

test("add: with Trace hidden, Add… has no menu and opens the files of its row at once", async () => {
  const shown = FEATURES.filter((f) => f !== "trace");
  also(new Studio().handlers({ features: { mode: "custom", on: shown, defaults: true, shown } }));
  const w = await openEq();
  await fireEvent.click(w.guide("measurement-add")!);
  await waitFor(() => expect(dialogs.asked).toEqual([["open many", "Add measurement files"]]));
  expect([w.guide("measurement-add")!.ariaDescription, document.querySelector(".mi")]).toEqual(["Add from this PC", null]);
});

test("adjust: under the Target, what is adjusted in words (only what isn't 0), nothing when nothing is", async () => {
  const studio = new Studio();
  also(studio.handlers());
  const w = await openEq();
  const none = w.words("target-adjusted");
  w.eq.set({ target_adjust: { tilt: -1, bass_gain: 4, halftilt_gain: 0, ear_gain: 0.5, treble_gain: -2.25, air_gain: 0 } });
  await waitFor(() =>
    expect(w.words("target-adjusted")).toBe("Adjusted: tilt −1 dB/oct, bass +4 dB, ear gain +0.5 dB, treble −2.25 dB"),
  );
  expect(none).toBeNull();
  await fireEvent.click(w.guide("target-adjust")!);
  await waitFor(() => expect(argsOf("win_open")).toEqual([{ label: "adjust", args: {} }]));
});

test("rig change: its tick box is the setting, saved in that moment, and the curves come again", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const tick = w.guide<HTMLInputElement>("rig-change")!;
  expect([tick.checked, tick.labels![0].textContent!.trim()]).toEqual([true, "Change the target for the measurement's rig"]);
  const curves = count("eq_curves");
  await fireEvent.click(tick);
  await waitFor(() => expect(count("eq_curves")).toBe(curves + 1));
  const [saved, asked] = [argsOf("eq_save_settings"), argsOf("eq_curves").at(-1)!];
  expect([saved, asked].flat().map((a) => (a.settings as { rig_convert: object }).rig_convert)).toEqual(Array(2).fill({ enabled: false }));
});

test("make an EQ: “Other measurements of this model…” has no tooltip of its own", async () => {
  also(new Studio().handlers());
  const w = await openEq();
  const button = w.guide("other-measurements")!;
  expect([text(button), button.ariaDescription, button.ariaLabel]).toEqual(["Other measurements of this model", null, null]);
  await fireEvent.click(button);
  await waitFor(() => expect(argsOf("win_open").map((a) => a.label)).toEqual(["others"]));
});

test("make an EQ: the line below Measurement says “Previously EQ'd once” for 1 EQ in History and “n times” for more, then the day of the last one", async () => {
  const now = new Date(2026, 11, 21, 12);
  const at = (...when: [number, number, number, number?]) => new Date(...when).getTime() / 1000;
  expect([
    dayOf(at(2026, 11, 21, 1), now),
    dayOf(at(2026, 11, 15, 23), now),
    dayOf(at(2026, 11, 14, 23), now),
    dayOf(at(2025, 11, 3), now),
  ]).toEqual(["Monday", "Tuesday", "14 December", "3 December 2025"]);
  const eq = (device: string, ...when: [number, number, number]) => ({ device, when: at(...when) });
  const history = [eq("HD 600", 2026, 11, 3), eq("IE 900", 2026, 11, 20), eq("HD 600", 2026, 10, 9)];
  expect([previously(history, "IE 900", now), previously(history, "HD 600", now), previously(history, "Other", now)]).toEqual([
    "Previously EQ'd once · Last: Sunday",
    "Previously EQ'd 2 times · Last: 3 December",
    "",
  ]);

  const studio = new Studio();
  studio.history = [{ device: "HD 600", when: Date.now() / 1000 }];
  also(studio.handlers());
  const w = await openEq();
  const today = new Date().toLocaleDateString("en-GB", { weekday: "long" });
  expect(w.words("eqd-before")).toBe(`Previously EQ'd once · Last: ${today}`);
  await fireEvent.click(w.guide("show-in-history")!);
  await waitFor(() => expect(argsOf("win_open")).toEqual([{ label: "history", args: { device: "HD 600", only_device: true } }]));
  // (its window took the EQ out of History: the line goes once this window has the focus again)
  studio.history = [];
  await fireEvent.focus(window);
  await waitFor(() => expect(w.guide("eqd-before")).toBeNull());
  await fireEvent.focus(window);
  expect(count("hist_list")).toBe(1);
  // (and what its window says it changed shows at once, while it is open: an EQ put back, then all taken out)
  studio.history = [{ device: "HD 600", when: 1 }];
  await told({ type: "HistoryChanged" });
  await waitFor(() => expect(w.words("eqd-before")).toMatch(/^Previously EQ'd once/));
  studio.history = [];
  await told({ type: "HistoryChanged" });
  await waitFor(() => expect(w.guide("eqd-before")).toBeNull());
  // (History's tick box turns it off)
  studio.history = [{ device: "HD 600", when: 1 }];
  w.eq.history = studio.history;
  await waitFor(() => expect(w.guide("eqd-before")).not.toBeNull());
  w.eq.set({ "history.eqd_before": false });
  await waitFor(() => expect(w.guide("eqd-before")).toBeNull());
});

test("help: History…, Hide previews, Show in History… and Clear the adjustments show no tooltip; their words name them (2026-11-27)", async () => {
  // (History is a symbol in demo I's look, so its name is its tooltip; Clear the adjustments is Adjust's window's, W6)
  const studio = new Studio();
  studio.history = [{ device: "HD 600", when: 1 }];
  also(studio.handlers());
  const w = await openEq();
  await told({ type: "PreviewAdd", key: "k", name: "Other", kind: "measurement", vals: [], body: {} });
  const seen = ["history", "hide-previews", "show-in-history"].map((name) => {
    const el = w.guide(name)!;
    return [el.ariaLabel ?? text(el), el.ariaDescription];
  });
  expect(seen).toEqual([
    ["History", null],
    ["Hide previews", null],
    ["Show in History", null],
  ]);
});

const PARTS = ["history", "graph-view", "graph-y-range", "target-adjust", "other-measurements"];
const START = "Double-click here to add a filter and start a manual EQ";
test.each([
  ["features: with every feature in sight the page shows each of these parts", FEATURES, PARTS, START, "Drag handle"],
  ["features: Simple hides each of them", [], [], undefined, undefined],
  ["features: Custom shows the ticked features only (the handles and History…)", ["handles", "history"], ["history"], undefined, "Drag handle"],
])("%s", async (_, shown, parts, words, tip) => {
  also(new Studio().handlers({ features: { mode: "custom", on: shown, defaults: true, shown } }));
  const w = await openEq();
  const graph = w.guide("eq-graph")!;
  expect(PARTS.filter((name) => w.guide(name))).toEqual(parts);
  expect([graph.querySelector(".words")?.textContent, graph.ariaDescription?.slice(0, 11)]).toEqual([words, tip]);
});

test("features: Advanced shows every part again", async () => {
  const studio = new Studio();
  let features = { mode: "simple", on: [] as string[], defaults: true, shown: [] as string[] };
  const { app_state } = studio.handlers();
  also(studio.handlers());
  also({ app_state: (a) => ({ ...(app_state as (a: unknown) => object)(a), features }) as never });
  const w = await openEq();
  const before = PARTS.filter((name) => w.guide(name));
  features = { mode: "advanced", on: [], defaults: true, shown: FEATURES };
  await fromRust("switcher", { what: "settings" });
  await waitFor(() => expect(PARTS.filter((name) => w.guide(name))).toEqual(PARTS));
  expect(before).toEqual([]);
});

test("help: View, Start from, Start and Use on device show no tooltip, and keep their name for a screen reader and their tag for F1", async () => {
  // (Start from and Start are EQ method's, W6; Use on device is Your result's, W7)
  also(new Studio().handlers());
  const w = await openEq();
  const seen = ["graph-view", "graph-y-range"].map((name) => {
    const el = w.guide(name)!;
    return [el.ariaLabel, el.ariaDescription, el.dataset.help];
  });
  expect(seen).toEqual([
    ["View", null, "#opt-view"],
    ["Y range", null, "#opt-y"],
  ]);
});
