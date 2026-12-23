// The words of Make an EQ's Guide: 1.7.17's (help-data.json). A text or a line is this app's where its control has
// another place, or where the text took more than five lines of the card.

import { DATA, type GuideStep } from "../../../help";
import type { DemoWords, GuideWords } from "../../../help/data";
import { fill } from "../../index";

const TEXTS: Readonly<Record<string, string>> = {
  "How to make an EQ":
    "Choose has the target, your IEM or headphone, and the EQ method. Your result has the EQ to save. The graph is " +
    "beside them. The demos don't change your work. The list of steps (top of this box) can play all steps and has " +
    "the demos' speed.",
  "Select a target":
    "The target is the sound that you want (e.g., Harman). Use one made for your type: IEM or headphone. Find searches " +
    "the app, this PC and the online databases. Add adds a file. If a download is blocked, Trace uses its graph.",
  "Adjust the target (optional)":
    "Adjust on the Target row opens a window with a tilt, bass, half-tilt, ear gain, treble and air. Most have a " +
    "frequency (Hz) and a width (Q). The graph shows each change. Save as a target keeps the adjusted target.",
  "Select your IEM or headphone":
    "Click Find and search by brand or model: Use downloads a measurement and averages its files. Add adds your own " +
    "files. If a database blocks downloads, Trace opens its website, and the tracer makes the measurement from its " +
    "graph.",
  "Many results?":
    "The tag of each result shows the rig of the measurement; ⇄ means a rig change by its database. The lists above " +
    "the results show one rig, type or source. Sources sets where Find looks: folders on this PC and the online " +
    "databases.",
  "Automatic or manual":
    "EQ method has two tabs below Your EQ app: Automatic calculates the filters, Manual lets you set them. It opens " +
    "on the tab you used last. Settings is for both tabs.",
  "Default values":
    "Settings (above Calculate) has four parts: Fit, Limits, Saved files and Computer. The app sets default values " +
    "for your files: point at “default” after a value to see how. In a number box that you clicked, ↑ ↓ or the " +
    "mouse wheel change the value.",
  "Or make it manually":
    "Click Manual and choose in Start from what your EQ starts from. Add filter starts an empty EQ, Import an EQ " +
    "file reads a file, and Start begins pasted filters. A profile or a copy starts when you select it. Close shows " +
    "the previous EQ again.",
  "Graph views":
    "View › “Difference from target” shows only what the EQ must correct (0 dB = on the target). Y range zooms in, " +
    "and Channels shows the curve of each file. Click a curve's name to hide or show it. The ✕ after a preview or " +
    "an EQ to compare removes it.",
  "Edit the filters":
    "Drag the sliders and knobs in Filters, or enter values. On, under its slider, disables a filter. “Show the graph " +
    "while you edit” keeps the graph in sight. Undo all shows the calculated filters again.",
  "Edit on the EQ graph":
    "Drag a numbered handle for the frequency and gain of its filter. The mouse wheel on it changes the Q, and a " +
    "right-click gives its type and Remove. Double-click an empty spot to add a filter.",
  "Save it, or use it on a device":
    "Save filters saves the file for your EQ app. Copy puts its text on the clipboard, and Open the Saved EQs folder " +
    "opens the folder. Use on device makes it a profile that plays each change.",
  "Your devices":
    "Devices gives each playback device its EQ through Equalizer APO. The first time, click Add AutoEQ Studio to APO " +
    "there. Profiles shows the EQs. Two hotkeys work in all apps: “Next EQ of the active device” and “EQ off and on, " +
    "to compare”.",
  Settings:
    "Below Fit, Settings has Limits, Saved files and Computer. Revert to defaults sets every setting here back to " +
    "its default. The Settings screen (top bar) has your files' location, backups, Offline and Start with Windows.",
};

/** The lines of the demos that name a control by its place in 1.7.17. */
const LINES: Readonly<Record<string, string>> = {
  "The line: the rig of each curve": "The target's name: the rig that it is changed for",
  "Rig change: on or off, below the Target row": "Rig change: on or off, below Measurement",
  "On (Rig change, below the Target row): the target for the rig of your measurement":
    "On (Rig change, below Measurement): the target for the rig of your measurement",
  "The new filter (1 kHz, 0 dB) is in Your result": "The new filter (1 kHz, 0 dB) is in Filters, below the graphs",
  "The files that it saves: for your EQ app": "Its tooltip lists the files that it saves: for your EQ app",
  "Revert to defaults: every setting of this row": "Revert to defaults: every setting here",
};

/** The words of help-data.json, with the lines of it that this app says in another way. */
export function plain(words: GuideWords, values: Record<string, unknown> = {}): string {
  const text = fill(words, values);
  return LINES[text] ?? text;
}

export function stepOf(title: string): GuideStep {
  const step = DATA.guide.eq.find((s) => s.title === title);
  if (!step) throw new Error(`Make an EQ's Guide has no step "${title}"`);
  return step;
}

/** The words after a step's text while it shows the example. */
export const EXAMPLE = " (Before you calculate, this is an example from your files.)";

/** A step's chapter, title and text, and the lines of its demo's actions ("": it is made on the page). */
export function wordsOf(title: string) {
  const { chapter, text, says } = stepOf(title);
  return {
    chapter,
    title,
    text: TEXTS[title] ?? (typeof text === "string" ? plain(text) : ""),
    says: says.map((s) => (typeof s === "string" ? plain(s) : "")),
  };
}

/** What a demo of a step says, types and shows, by its function's name in 1.7.17. */
export function demoOf(title: string, demo: string): Required<Pick<DemoWords, "says">> & DemoWords {
  const words = stepOf(title).demo_words[demo];
  if (!words) throw new Error(`The step "${title}" has no words for ${demo}`);
  return { says: [], ...words };
}

/** The lines of a demo that are the same each time. */
export const linesOf = (title: string, demo: string): string[] =>
  demoOf(title, demo).says.map((s) => (typeof s === "string" ? plain(s) : ""));

/** A step's words without the part that names a hidden control. */
function without(text: string, part: string, instead = ""): string {
  if (!text.includes(part)) throw new Error(`A step of Make an EQ's Guide doesn't say "${part}"`);
  return text.replace(part, instead);
}

/** The words of "Many results?". `sources`: Find has its button Sources (a feature: Simple hides it). */
export function manyText(sources: boolean): string {
  const { text } = wordsOf("Many results?");
  return sources ? text : without(text, " Sources sets where Find looks: folders on this PC and the online databases.");
}

/** The words of "Your EQs to compare". `keep`: Keep to compare shows, `history`: History (features: Simple hides both). */
export function compareText(keep: boolean, history: boolean): string {
  const { text } = wordsOf("Your EQs to compare");
  if (!keep) return without(text, " (Keep to compare), History,", ",");
  return history ? text : without(text, " History,");
}

/** The words of "Your result". `ear`: how near sounds the same (dB). */
export const resultText = (ear: number): string =>
  "Your result shows the error, the pre-amp and the filters. Its title's tooltip or a line below tells if it sounds like " +
  `the target (within ${Number(ear.toPrecision(6))} dB). “Number of filters” has the best result of each count.`;

/** The words of "Measured on a different rig?": with the target changed for the measurement's rig (their names), or not. */
export const rigText = (changed: { target: string; measured: string } | null): string =>
  changed
    ? `Your measurement is from the ${changed.measured}, and the target is for the ${changed.target}. Rig change (below ` +
      "Measurement) changes the target for the rig of your measurement. The band around it shows how large the error can be."
    : "The line below Measurement shows its rig (B&K 5128, 711 coupler…). If the target is for another rig, Rig change " +
      "changes the target for the rig of your measurement. A band around the target then shows how large the error can be.";
