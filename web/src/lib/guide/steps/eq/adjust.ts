// The demo of Adjust: its rows open under the Target row, on the page, and your values stay as they are.

import { call } from "../../../api";
import { numberText } from "../../../../screens/eq/method/words";
import { DATA } from "../../../help";
import { eqGraph, named, type Action, type Demo } from "../../index";
import type { Show } from "./show";
import { plain } from "./words";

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

/** A value typed into some of its boxes, each on the target of the graph, which then goes back. */
export function adjustActions(show: Show): Action[] {
  const { eq } = show;
  const words = DATA.guide.demo_words.adjust_demo;
  const values = {
    "_hz(a['bass_freq'])": hertz(eq.setting("target_adjust.bass_freq")),
    "_hz(a['treble_freq'])": hertz(eq.setting("target_adjust.treble_freq")),
  };
  const say = (i: number) => plain(words.says![1], { ...values, 'say(page.S["target_adjust"])': i });
  // (the button until its rows are open)
  const part = (name: string) => () => named(name) ?? named("target-adjust");
  const box = (key: string) => part(`box:target_adjust.${key}`);

  async function bend(demo: Demo, key: string, by: number, type: string): Promise<void> {
    const target = eq.curves?.target;
    const drawn = target && !eq.view.hidden.includes("target") && !eq.drawing.rel;
    const shape = drawn ? await shapeOf(show, key, by, type) : null;
    if (!target || !shape) {
      await demo.wait(600);
      return demo.untype(box(key));
    }
    await demo.keepGraph(eqGraph(eq), box(key));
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
      then: (demo) => {
        show.stage(demo, { adjustOpen: true });
        demo.light(() => named("target-adjustments"));
      },
    },
    ...TYPED.flatMap(([key, text, type], i): Action[] => [
      { type: box(key), text, keep: true, hold: 250, say: say(i) },
      { run: (demo) => bend(demo, key, Number(text), type) },
    ]),
    { at: part("adjust-clear"), say: plain(words.says![2]) },
  ];
}
