// The steps of the tracer's Guide, in 1.7.17's order (ui\guide_trace.py's trace_steps). A step of a tab's chapter shows
// that tab first. Tabs and "The graph shows" are staged on the page (Tracer.staged): Rust, and so your work, hears
// nothing of them. Only the sample graph's curves are traced for real, from the first step of 2 Trace or 3 Save on.

import { flushSync } from "svelte";
import type { Staged, Tracer } from "../../../../screens/tracer/tracer.svelte";
import { named, type Action, type Demo, type Found, type Staging, type Step } from "../../index";
import { addSays, SAMPLE_CLOSES, SHOWS_SAYS, TOOL_SAYS, wordsOf } from "./words";

const on = (...names: string[]) => () => names.map((name) => named(name));
const one = (name: string) => () => named(name);
/** A tick box with its words. */
const ticks = (...names: string[]) => () => names.map((name) => named(name)?.closest("label"));
/** The name of a setting, beside its control. */
const labelOf = (name: string) => named(name)?.previousElementSibling;

const tools = () => [...(named("trace-tools")?.querySelectorAll("button") ?? [])];
const swatch = () => named("trace-colour")?.querySelector(".swatch");
const EDITS = ["trace-smooth", "trace-undo", "trace-redo", "trace-clear"];
/** A button's tooltip, as the page gives it to a screen reader. */
const tipOf = (el: Found) => el?.getAttribute("aria-description") ?? el?.getAttribute("aria-label") ?? "";

/** `sample`: the Guide goes over the sample graph, not a picture of yours. */
export function traceSteps(tracer: Tracer, sample: boolean): Step[] {
  const stage = (staging: Staging, more: Partial<Staged>) =>
    staging.stage(
      () => tracer.staged,
      (v) => (tracer.staged = v),
      { ...tracer.staged!, ...more },
    );
  const tab = (i: number) => (staging: Staging) => stage(staging, { tab: i });
  const traced = (i: number) => async (staging: Staging) => {
    stage(staging, { tab: i });
    // (Rust traces the sample graph only: a picture of yours that came meanwhile stays as it is)
    if (sample && !tracer.state?.curves.some((c) => c.traced)) await tracer.go("trace_sample", {});
  };

  /** The list opens and another type is chosen (shown, not chosen): a measurement as the difference from a target, with
   * Target of the graph under the list; with that type chosen already, a target line. */
  async function showsDemo(demo: Demo): Promise<void> {
    const { choices, shows } = tracer.state!.save;
    const difference = shows !== "difference";
    const at = (key: string) => choices.findIndex((c) => c.key === key);
    const to = difference ? "difference" : "target";
    const [types, target, button] = SHOWS_SAYS;
    demo.say(types);
    await demo.choose(one("trace-shows"), choices.map((c) => c.words), at(shows), at(to));
    // (no gray line under the add button: Rust writes it, for the type that is chosen)
    const save = { shows: to, from_target: difference, add: difference ? "Add as measurement" : "Add as target", what: "" };
    stage(demo, { save });
    flushSync();
    const next = difference ? "trace-comp" : "trace-add";
    demo.light(...(difference ? [labelOf(next), named(next)] : [named(next)]));
    await demo.at(one(next), { hold: 1500, say: difference ? target : button });
  }

  const first = wordsOf("How to trace a graph");
  const image = wordsOf("The image");
  const axes = wordsOf("Check the axes");
  const auto = wordsOf("Trace automatically");
  const curves = wordsOf("More than one curve");
  const line = wordsOf("Line settings");
  const type = wordsOf("The graph shows");
  const save = wordsOf("Save");
  const points = (names: string[], says: readonly string[]): Action[] =>
    names.map((name, i) => ({ at: one(name), say: says[i] }));

  return [
    { ...first, text: sample ? first.text + SAMPLE_CLOSES : first.text, target: one("trace-picture"), avoid: on("trace-tabs") },
    {
      ...image,
      target: one("trace-picture"),
      demo: [
        { at: one("trace-picture"), say: image.says[0] },
        { drag: one("trace-picture"), from: [0.35, 0.6], to: [0.55, 0.45], say: image.says[1] },
      ],
    },
    { ...wordsOf("Default values"), target: one("trace-defaults") },
    {
      ...axes,
      target: one("trace-values"),
      before: tab(0),
      demo: points(["trace-d1", "trace-d2", "trace-f1", "trace-f2"], axes.says),
    },
    { ...wordsOf("Align with grid lines and follow them"), target: ticks("trace-snap", "trace-every"), before: tab(0) },
    { ...wordsOf("Read labels / Find axes again"), target: on("trace-read-labels", "trace-detect"), before: tab(0) },
    {
      ...auto,
      target: on("trace-auto", "trace-colour"),
      before: traced(1),
      demo: () => [
        { click: one("trace-auto"), say: auto.says[0] },
        // (Traced color shows once the selected curve is traced: with a picture of yours it may not be)
        ...(swatch() ? [{ at: swatch, say: auto.says[1] }] : []),
      ],
    },
    {
      ...curves,
      target: on("trace-curves", "trace-add-curve"),
      before: traced(1),
      demo: points(["trace-curves", "trace-add-curve"], curves.says),
    },
    {
      ...wordsOf("Trace manually"),
      target: tools,
      before: traced(1),
      demo: TOOL_SAYS.map((say, i) => ({ at: () => tools()[i], say })),
    },
    {
      ...wordsOf("Correct the curve"),
      target: on(...EDITS),
      before: traced(1),
      demo: () => points(EDITS, EDITS.map((name) => tipOf(named(name)))),
    },
    {
      ...line,
      target: () => [labelOf("trace-tol"), named("trace-tol"), ...ticks("trace-dashed")()],
      before: traced(1),
      demo: [
        { at: one("trace-tol"), say: line.says[0] },
        { at: ticks("trace-dashed"), say: line.says[1] },
      ],
    },
    {
      ...type,
      target: () => [labelOf("trace-shows"), named("trace-shows"), named("trace-comp")],
      before: traced(2),
      // (the card keeps off the row that the demo shows under the list, and off the add button)
      avoid: () => [labelOf("trace-comp"), named("trace-comp"), named("trace-add")],
      demo: [{ click: one("trace-shows"), say: type.says[0], then: showsDemo }],
    },
    {
      ...save,
      target: on("trace-add", "trace-save-txt"),
      before: traced(2),
      // (what the words name under the buttons)
      avoid: on("trace-what", "trace-note", "trace-target-line"),
      demo: () => [
        { click: one("trace-add"), say: addSays(tracer.state!.save.shows.startsWith("target")) },
        ...points(["trace-what", "trace-save-txt"], save.says.slice(1)),
      ],
    },
    // (the engine puts a step's tab back as the step is left, so this one asks for 3 Save too)
    { ...wordsOf("The end"), target: one("trace-guide"), before: traced(2) },
  ];
}
