// The other windows in the demos: the real ones in the Guide's frame, with a state of the Guide's own. None of them asks
// Rust for anything: Other measurements doesn't search, so nothing is downloaded, and History shows what the page has.

import { flushSync } from "svelte";
import { call } from "../../../api";
import type { Range, Values } from "../../../graph/scales";
import { EMPTY_DB } from "../../../graph/scales";
import Adjust from "../../../../screens/adjust/Window.svelte";
import { stem } from "../../../../screens/eq/layout/files";
import { valueAt } from "../../../../screens/eq/layout/settings";
import { numberText } from "../../../../screens/eq/method/words";
import { History } from "../../../../screens/history/history.svelte";
import HistoryWindow from "../../../../screens/history/Window.svelte";
import { Others } from "../../../../screens/others/others.svelte";
import OthersWindow from "../../../../screens/others/Window.svelte";
import { DATA } from "../../../help";
import { named, type Action, type Demo, type GraphPlace, type ShownWindow } from "../../index";
import { modelOf } from "./find";
import type { Show } from "./show";
import { demoOf, linesOf, plain } from "./words";

const height = (most: number, part: number) => Math.min(most, Math.round(window.innerHeight * part));

// ---------------------------------------------------------------- Adjust

/** What is typed: the setting, and its shelf ("": the tilt). */
const TYPED = [
  ["tilt", "-0.5", ""],
  ["bass_gain", "4", "LSQ"],
  ["treble_gain", "-1.5", "HSQ"],
] as const;
const hertz = (v: unknown): string => (Number(v) >= 1000 ? `${numberText(Number(v) / 1000)} kHz` : `${numberText(v)} Hz`);

/** What an adjustment adds to the target (dB). Rust works out a shelf, as for an EQ's filter. */
async function shapeOf(show: Show, key: string, by: number, type: string): Promise<readonly number[] | null> {
  const { eq } = show;
  const f = eq.curves!.f;
  if (!type) return f.map((hz) => by * Math.log2(hz / 1000));
  const at = (what: string) => Number(eq.setting(`target_adjust.${key.replace("gain", what)}`));
  const shelf = { type, freq: at("freq"), gain: by, q: at("q"), enabled: true };
  const { f: grid, eq: gain } = await call("eq_numbers", { filters: [shelf], settings: eq.settings });
  return grid.length === f.length ? gain : null;
}

/** "Adjust the target": a value typed into some of its boxes, each on the target of the graph, which then goes back. */
export function adjustActions(show: Show): Action[] {
  const { eq } = show;
  const words = DATA.guide.demo_words.adjust_demo;
  const values = {
    "_hz(a['bass_freq'])": hertz(eq.setting("target_adjust.bass_freq")),
    "_hz(a['treble_freq'])": hertz(eq.setting("target_adjust.treble_freq")),
  };
  const say = (i: number) => plain(words.says![1], { ...values, 'say(page.S["target_adjust"])': i });
  let win: ShownWindow | null = null;
  const box = (key: string) => () => win?.named(`box:target_adjust.${key}`) ?? named("target-adjust");

  async function bend(demo: Demo, key: string, by: number, type: string): Promise<void> {
    const target = eq.curves?.target;
    const drawn = target && !eq.view.hidden.includes("target") && !eq.drawing.rel;
    const shape = drawn ? await shapeOf(show, key, by, type) : null;
    if (!target || !shape) {
      await demo.wait(600);
      return demo.untype(box(key));
    }
    show.stage(demo, { target });
    const bent = (part: number) => show.now({ target: target.map((v, i) => v + shape[i] * part) });
    await demo.tween(900, bent);
    await demo.wait(1300);
    await demo.tween(450, (part) => bent(1 - part));
    demo.untype(box(key));
  }

  return [
    {
      click: () => named("target-adjust"),
      say: plain(words.says![0]),
      then: async (demo) => {
        const values = valueAt(eq.settings, "target_adjust") as Record<string, number>;
        win = demo.window(Adjust, { shown: { app: eq.state, values } }, {
          title: "Adjust the target",
          width: 410,
          height: height(365, 0.85),
          near: () => named("target-adjust"),
        });
        demo.undo(() => {
          win = null;
        });
        await demo.wait(300);
      },
    },
    ...TYPED.flatMap(([key, text, type], i): Action[] => [
      { type: box(key), text, keep: true, hold: 250, say: say(i) },
      { run: (demo) => bend(demo, key, Number(text), type) },
    ]),
    { at: () => win?.named("adjust-clear") ?? named("target-adjust"), say: plain(words.says![2]) },
  ];
}

// ---------------------------------------------------------------- Other measurements

const level = (f: readonly number[], vals: readonly number[]): Values => {
  const inside = vals.filter((_, i) => f[i] >= 300 && f[i] <= 3000);
  const by = inside.length ? inside.reduce((a, b) => a + b, 0) / inside.length : 0;
  return vals.map((v) => v - by);
};

export function otherMeasurements(show: Show) {
  const title = "More than one measurement of the same model?";
  const [sorted, reasons, search] = linesOf(title, "compare_window_demo");
  const [status] = demoOf(title, "compare_window_demo").lines ?? [];
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const others = new Others(() => {});
    others.typed = modelOf(eq);
    others.target = eq.inputs.active_target ? stem(eq.inputs.active_target) : "No target selected";
    const rig = eq.curves?.rig;
    if (rig?.target_rig) {
      const words = `Automatic: ${rig.names[rig.target_rig] ?? rig.target_rig} (${rig.target_how})`;
      others.rigs = [{ value: "", text: words }];
    }
    others.status = plain(status, { "w.q.text() or model()": others.typed });
    const win = demo.window(OthersWindow, { shown: others }, {
      title: "Other measurements of this model",
      width: 860,
      height: height(710, 0.7),
    });
    flushSync();
    if (eq.curves) {
      const { f, target, meas } = eq.curves;
      const chart: GraphPlace = {
        el: () => win.named("others-chart"),
        names: () => win.named("others-names"),
        f: () => f,
        range: (): Range => EMPTY_DB,
        less: () => null,
      };
      demo.curve(chart, { vals: level(f, target), name: "Target", colour: "var(--g-tgt)", width: 1.6, dash: "5 3" });
      demo.curve(chart, { vals: level(f, meas), name: "Measurement", colour: "var(--g-with)", width: 2 });
    }
    demo.say(sorted);
    await demo.moveTo(() => win.named("others-model"), { x: 0.3 });
    await demo.wait(900);
    demo.say(reasons);
    await demo.moveTo(() => win.named("others-chart"), { x: 0.4 });
    await demo.wait(1100);
    demo.say(search);
    await demo.click(() => win.named("others-search"), { hold: 900 });
  };
}

// ---------------------------------------------------------------- History

/** As many as fill the window: the newest ones. */
const ROWS = 20;

export function historyWindow(show: Show) {
  const [list, search, keeps, before] = linesOf("History", "history_demo");
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const history = new History(() => {});
    history.entries = eq.history.slice(-ROWS);
    history.device = eq.curves?.name ?? null;
    history.keep = eq.setting("history.keep") === "all" ? "all" : "saved";
    history.before = eq.setting("history.eqd_before") !== false;
    history.features = eq.shell.app.features.shown;
    history.ready = true;
    const win = demo.window(HistoryWindow, { shown: history }, {
      title: "History",
      width: 700,
      height: height(520, 0.7),
      near: () => named("history"),
    });
    const at = (name: string) => () => win.named(name);
    await demo.wait(300);
    await demo.at(at("history-list"), { x: 0.4, y: 0.25, hold: 1500, say: list });
    await demo.at(at("history-search"), { x: 0.2, hold: 900, say: search });
    await demo.at(at("history-keeps"), { x: 0.3, hold: 1100, say: keeps });
    await demo.at(at("history-before"), { hold: 1100, say: before });
  };
}
