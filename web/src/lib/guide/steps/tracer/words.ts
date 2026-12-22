// The words of the tracer's Guide: 1.7.17's (help-data.json). A step's text is this app's where 1.7.17's took more than
// five lines of the card (it repeated the lines of its own demo, or the page), or named a control with "…" after it.

import { DATA } from "../../../help";
import { fill } from "../../index";

const TEXTS: Readonly<Record<string, string>> = {
  "How to trace a graph":
    "In 4 steps, open an image, check the axes that the app found, trace the curve (Trace automatically) and save it as a " +
    "measurement or a target. The tabs 1 Axes, 2 Trace and 3 Save show one step each.",
  "The image":
    "Click Open image, drag an image of a graph here, or paste it (Ctrl+V). Remove image removes it. F shows the whole " +
    "image. The box at the top left shows the frequency and dB at the mouse.",
  "Default values":
    "The app sets color tolerance, points per octave, the range to save and dashed lines for each image. A setting that " +
    "you change shows “custom” until you click ↺ or open a new image. Revert to defaults resets them all. " +
    "Point at “default” to see how a value was set.",
  "Line settings":
    "Color tolerance is how different a color can be and stay part of the curve. With Dashed or dotted line, the traced " +
    "line continues across the spaces in the curve. If a traced line stops at spaces, the app selects this tick box.",
  Save:
    "The add button has the name of the selected type: Add as measurement or Add as target. The gray text below tells how " +
    "the curve is saved. Add the target line as target saves the target line found next to a measurement from a website.",
};

/** The last words of the first step, on the sample graph. */
export const SAMPLE_CLOSES = " This sample graph closes with the Guide.";

const stepOf = (title: string) => {
  const step = DATA.guide.tracer.find((s) => s.title === title);
  if (!step) throw new Error(`The tracer's Guide has no step "${title}"`);
  return step;
};

/** A step's chapter, title and text, and the lines of its demo that are the same each time (`says`; "": it varies). */
export function wordsOf(title: string) {
  const { chapter, text, says } = stepOf(title);
  return { chapter, title, text: TEXTS[title] ?? fill(text), says: says.map((s) => (typeof s === "string" ? s : "")) };
}

/** What the demo of "The graph shows" says, by itself. */
export const SHOWS_SAYS = (stepOf("The graph shows").demo_words.shows_demo.says ?? []).map((s) => fill(s));

/** The first line of the demo of "Save", for a type of graph that is a target or not. */
export const addSays = (target: boolean) => fill(stepOf("Save").says[0], { 'tw.add_kind() == "target"': target });

/** What each tool of Trace manually does, with its key, in the tools' order on the page. */
export const TOOL_SAYS = ["trace", "draw", "erase", "pan"].map((tool) => (DATA.guide.tool_demo as Record<string, string>)[tool]);
