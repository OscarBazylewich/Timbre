// The steps of Make an EQ's Guide, in 1.7.17's order (ui\guide_eq.py's eq_steps). Each step shows its tab of the panel,
// its way of EQ method and its fold first, laid over the page (show.ts): yours is there again when the step is left.

import { call } from "../../../api";
import { fault } from "../../../api/faults";
import type { MakeEq } from "../../../../screens/eq/layout/eq.svelte";
import type { Guided } from "../../../../screens/eq/layout/guided";
import { SCREENS } from "../../../../screens/main/shell.svelte";
import { DATA } from "../../../help";
import { named, type Action, type Staging, type Step } from "../../index";
import { adjustActions } from "./adjust";
import {
  appDemo, countDemo, dragActions, earDemo, editDemo, graphDemo, listenDemo, manualDemo, one, pointAt, rigDemo, runDemo,
  saveDemo, tab, valueDemo, viewDemo, wayDemo,
} from "./demos";
import { findMeasurement, findTarget, manyResults } from "./find";
import { Show } from "./show";
import { historyWindow, otherMeasurements } from "./windows";
import { compareText, EXAMPLE, linesOf, manyText, plain, resultText, rigText, stepOf, wordsOf } from "./words";

/** The features (Settings › Features) that a step is about: hidden, the step goes. "Graph views" isn't in 1.7.17's list:
 * there the views were never hidden. */
const FEATURES: Readonly<Record<string, readonly string[]>> = {
  ...(DATA.guide.step_features as Record<string, string[]>),
  "Graph views": ["graph_views"],
};

const VIEWS = ["Difference from target", "Frequency response"];
const Y_RANGES = ["Automatic", "30 dB", "40 dB", "50 dB", "60 dB"];

/** A row of Choose, with its label and lines. */
const field = (name: string) => () => named(name)?.closest(".field");
const title = (name: string) => () => named(name)?.querySelector("summary");
/** A tick box with its words. */
const tick = (name: string) => () => named(name)?.closest("label");
const all = (...found: (() => Element | null | undefined)[]) => () => found.map((f) => f());

export function eqSteps(eq: MakeEq, show = new Show(eq)): Step[] {
  const stage = (more: Guided) => (staging: Staging) => show.stage(staging, more);
  const choose = stage({ pane: "choose" });
  const auto = stage({ pane: "choose", way: "auto" });
  const curves = () => eq.curves !== null;
  const listens = () => named("listen") !== null;
  const settings = (more: Guided = {}) => stage({ pane: "choose", way: "auto", settingsOpen: true, ...more });
  const withExample = (words: string) => () => words + (show.isExample ? EXAMPLE : "");
  const at = (names: string[], says: readonly string[]): Action[] => names.map((name, i) => ({ at: one(name), say: says[i] }));
  const topBar = () => named("screens") !== null;

  const first = wordsOf("How to make an EQ");
  const target = wordsOf("Select a target");
  const adjust = wordsOf("Adjust the target (optional)");
  const measurement = wordsOf("Select your IEM or headphone");
  const many = wordsOf("Many results?");
  const others = wordsOf("More than one measurement of the same model?");
  const rig = wordsOf("Measured on a different rig?");
  const way = wordsOf("Automatic or manual");
  const app = wordsOf("Your EQ app");
  const values = wordsOf("Default values");
  const tries = wordsOf("The settings that the app tries");
  const custom = wordsOf("Custom values");
  const run = wordsOf("Calculate");
  const manual = wordsOf("Or make it manually");
  const check = wordsOf("Check it on the graph");
  const views = wordsOf("Graph views");
  const result = wordsOf("Your result");
  const edit = wordsOf("Edit the filters");
  const drag = wordsOf("Edit on the EQ graph");
  const save = wordsOf("Save it, or use it on a device");
  const listen = wordsOf("Listen");
  const compare = wordsOf("Your EQs to compare");
  const ear = wordsOf("Compare by ear");
  const history = wordsOf("History");
  const image = wordsOf("Do you have only an image of a graph?");
  const devices = wordsOf("Your devices");
  const setting = wordsOf("Settings");
  const help = wordsOf("Help, and the end of the Guide");

  const changed = () => {
    const now = eq.curves?.rig;
    if (!now?.applied || !now.target_rig || !now.meas_rig) return null;
    const short = (key: string) => (now.names[key] ?? key).split(" (")[0];
    return { target: short(now.target_rig), measured: short(now.meas_rig) };
  };
  const screen = (value: string) => tab("screens", SCREENS.findIndex((s) => s.value === value));
  /** A box of Settings, by its setting. */
  const box = (path: string) => one(`box:${path}`);

  const steps: (Step | false)[] = [
    {
      ...first,
      before: auto,
      target: all(field("target-list"), field("rig-change"), field("measurement-list")),
      demo: [
        ...["target-list", "measurement-list", "settings-to-try"].flatMap((name, i): Action[] => [
          { spot: one(name) },
          { at: one(name), say: first.says[i] },
        ]),
        { spot: one("calculate") },
        { click: one("calculate"), say: first.says[3] },
        { spot: one("graph") },
        { at: one("graph"), y: 0.4, say: first.says[4] },
      ],
    },
    {
      ...target,
      before: choose,
      target: field("target-list"),
      demo: [{ click: one("target-find"), say: target.says[0], then: findTarget(show) }],
    },
    {
      ...adjust,
      before: stage({ pane: "choose", adjustOpen: false }),
      target: one("target-adjust"),
      demo: () => adjustActions(show),
    },
    {
      ...measurement,
      before: choose,
      target: field("measurement-list"),
      demo: [{ click: one("measurement-find"), say: measurement.says[0], then: findMeasurement(show) }],
    },
    {
      ...many,
      text: manyText(eq.shows("sources")),
      before: choose,
      target: field("measurement-list"),
      demo: [{ click: one("measurement-find"), say: many.says[0], then: manyResults(show) }],
    },
    {
      ...others,
      before: choose,
      target: one("other-measurements"),
      demo: [{ click: one("other-measurements"), say: others.says[0], then: otherMeasurements(show) }],
    },
    {
      ...rig,
      before: choose,
      text: () => rigText(changed()),
      target: () => (changed() ? [named("curve-names")] : [named("measurement-files") ?? named("rig-change")?.closest(".field")]),
      demo: () => [
        ...(changed()
          ? [
              { at: one("curve-names"), x: 0.1, hold: 1300, say: rig.says[0] },
              { run: rigDemo(show), say: rig.says[1] },
            ]
          : named("measurement-files")
            ? [{ at: one("measurement-files"), x: 0.3, hold: 1500, say: rig.says[2] }]
            : []),
        { at: tick("rig-change"), x: 0.1, say: rig.says[3] },
      ],
    },
    {
      ...way,
      before: choose,
      target: one("make-way"),
      demo: [{ at: one("make-way"), hold: 0, say: way.says[0], then: wayDemo(show) }],
    },
    {
      ...app,
      before: choose,
      // (no ⓘ with no app chosen)
      target: () => (named("eq-app-about") ? [named("eq-app"), named("eq-app-about")] : null),
      alt: one("eq-app"),
      altText: plain(stepOf(app.title).alt_text!),
      altDemo: [{ click: one("eq-app"), say: app.says[0], then: appDemo(show) }],
      demo: [{ click: one("eq-app"), say: app.says[0], then: appDemo(show) }],
    },
    {
      ...values,
      before: settings(),
      // (no "default" shows while the automatic settings are off, which only a file changed by hand can do)
      target: () => (eq.setting("auto.enabled") === false ? null : title("eq-settings")()),
      alt: title("eq-settings"),
      altText: plain(stepOf(values.title).alt_text!),
      demo: [
        { at: title("eq-settings"), x: 0.1, say: values.says[0] },
        { at: one("box-tag:scoring.band_hz.1"), say: values.says[1] },
        { at: box("scoring.band_hz.0"), say: values.says[2] },
        { at: one("box-tag:scoring.band_hz.1"), say: values.says[3] },
      ],
      altDemo: [
        { at: title("eq-settings"), x: 0.1, say: values.says[4] },
        { at: box("scoring.band_hz.0"), say: values.says[5] },
      ],
    },
    {
      ...tries,
      before: auto,
      target: one("settings-to-try"),
      demo: [
        { at: one("settings-to-try"), x: 0.2, say: tries.says[0] },
        { at: one("settings-to-try"), x: 0.6, say: tries.says[1] },
      ],
    },
    {
      ...custom,
      before: settings({ revert: true }),
      target: one("eq-settings"),
      demo: [
        { run: valueDemo(show), say: custom.says[0] },
        { at: one("eq-settings-revert"), say: custom.says[1] },
      ],
    },
    {
      ...run,
      before: auto,
      target: all(one("calculate"), one("settings-to-try")),
      demo: [{ click: one("calculate"), say: run.says[0], then: runDemo(show) }],
    },
    {
      ...manual,
      before: stage({ pane: "choose", way: "hand" }),
      target: all(tab("make-way", 1), one("hand-source"), one("hand-start"), one("hand-add")),
      demo: [{ click: tab("make-way", 1), say: manual.says[0], then: manualDemo(show) }],
    },
    {
      ...check,
      target: one("graph"),
      ready: curves,
      demo: () =>
        eq.curves
          ? [
              { run: graphDemo(show), say: check.says[0] },
              { at: one("graph"), x: 0.3, y: 0.35, then: pointAt(show, 0.3), say: check.says[1] },
              { at: one("graph"), x: 0.72, y: 0.4, then: pointAt(show, 0.72), say: check.says[2] },
            ]
          : [],
    },
    {
      ...views,
      target: all(one("graph-view"), one("graph-y-range"), one("curve-names"), tick("graph-channels")),
      ready: curves,
      avoid: all(one("graph"), one("graph-y-range")),
      demo: () => [
        { click: one("graph-view"), say: views.says[0], then: viewDemo(show, "graph-view", { view: "rel" }, VIEWS, 0) },
        { click: one("graph-y-range"), say: views.says[1], then: viewDemo(show, "graph-y-range", { y: "30" }, Y_RANGES, 1) },
        ...(eq.curves
          ? [{ click: one("curve-names"), x: 0.12, say: views.says[2], then: (d: Staging) => show.views(d, { hidden: ["meas"] }) }]
          : []),
        ...(named("graph-channels")
          ? [{ click: tick("graph-channels"), x: 0.1, say: views.says[3], then: (d: Staging) => show.views(d, { channels: true }) }]
          : []),
      ],
    },
    {
      ...result,
      text: () => withExample(resultText(Number(eq.setting("scoring.ear_db")) || 0.25))(),
      before: show.result(),
      ready: curves,
      target: all(
        one("result-title"), one("result-line"), one("result-error"), one("result-note"), one("result-preamp"),
        one("result-gain"), one("result-q"), one("filter-count"),
      ),
      demo: () => [
        { at: one("result-error"), say: result.says[0] },
        { at: () => named("result-note") ?? named("result-title"), x: 0.2, say: result.says[1] },
        { at: one("result-preamp"), say: result.says[2] },
        { run: countDemo(show), say: result.says[3] },
      ],
    },
    {
      ...edit,
      text: withExample(edit.text),
      before: show.result({ filtersOpen: true }),
      ready: curves,
      target: all(one("filters-editor"), tick("live-graph-on")),
      demo: [
        { at: one("filter-gain:1"), hold: 0, say: edit.says[0], then: editDemo(show) },
        { at: () => named("filter-remove:1") ?? named("filters-editor"), say: edit.says[1] },
      ],
    },
    {
      ...drag,
      text: withExample(drag.text),
      before: show.result({ filtersOpen: true }),
      ready: curves,
      target: one("eq-graph"),
      demo: () => dragActions(show),
    },
    {
      ...save,
      text: withExample(save.text),
      before: show.result(),
      ready: curves,
      target: all(one("file-name"), one("save-filters"), one("use-on-device")),
      demo: [{ at: one("file-name"), hold: 0, say: save.says[0], then: saveDemo(show) }],
    },
    {
      ...listen,
      target: one("listen"),
      ready: listens,
      demo: [{ at: one("listen-sound"), hold: 0, say: listen.says[0], then: listenDemo(show) }],
    },
    {
      ...compare,
      text: compareText(eq.shows("compare"), eq.shows("history")),
      before: stage({ pane: "result" }),
      target: () => named("compare-add-selected")?.closest("section"),
      ready: listens,
      demo: at(["compare-add-selected", "compare-add-file", "compare-add-paste"], compare.says),
    },
    {
      ...ear,
      target: one("listen"),
      ready: listens,
      demo: [{ at: one("listen-same-level"), hold: 0, say: ear.says[0], then: earDemo(show) }],
    },
    {
      ...history,
      before: choose,
      target: one("history"),
      demo: () => [
        { click: one("history"), say: history.says[0], then: historyWindow(show) },
        ...(named("show-in-history") ? [{ at: one("show-in-history"), say: history.says[1] }] : []),
      ],
    },
    { ...image, before: choose, target: one("measurement-add"), demo: at(["measurement-add"], image.says) },
    topBar() && {
      ...devices,
      target: screen("devices"),
      demo: ["devices", "profiles", "settings"].map((value, i) => ({ at: screen(value), say: devices.says[i] })),
    },
    {
      ...setting,
      before: settings({ revert: true }),
      target: title("eq-settings"),
      demo: () => [
        { at: () => named("box:best_fit.gain_min") ?? named("box:best_fit.bands.gain_min"), say: setting.says[0] },
        { at: () => named("box:export.apo")?.closest("label"), x: 0.1, say: setting.says[1] },
        ...at(["box:site.sample_rate", "box:performance.cores"], linesOf(setting.title, "computer_demo")).filter(
          (_, i) => named(["box:site.sample_rate", "box:performance.cores"][i]),
        ),
        { at: one("eq-settings-revert"), say: setting.says[2] },
        ...(topBar() ? [{ at: screen("settings"), say: setting.says[3] }] : []),
      ],
    },
    topBar() && {
      ...help,
      before: auto,
      target: one("help"),
      demo: at(["help", "settings-to-try"], help.says),
      buttons: [
        {
          text: plain(stepOf(help.title).buttons![0]),
          act: () => void call("help_open", {}).catch((e: unknown) => fault("Couldn't open Help", e)),
        },
      ],
    },
  ];
  return steps.filter((s) => s !== false).filter((s) => (FEATURES[s.title] ?? []).every((f) => eq.shows(f)));
}
