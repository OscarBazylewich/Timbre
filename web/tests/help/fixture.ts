// What 1.7.17's Help window made of its words (web\tests\help\fixtures\python-help.json, recorded once from
// python-final by rust\tools\export_help.py on a copy of the app), for the checks that the new Help gives the same.

import recorded from "./fixtures/python-help.json?raw";

/** 1.7.17's words with the app's name as it is now. */
const text = recorded.replaceAll("an AutoEQ Studio", "a Timbre").replaceAll("AutoEQ Studio", "Timbre");

/** The contents as they showed: the rows in sight in their order, the groups open, the current row. */
export interface Shown {
  rows: string[];
  open: string[];
  current: string | null;
  page: string;
}

export interface Search extends Shown {
  q: string;
  start?: string;
  cleared?: boolean;
  found?: number;
  no_results?: boolean;
  page_first_line?: string;
}

export interface Go extends Shown {
  q: string;
  entry: string;
  search: string;
}

/** A step on the contents (export_help.py's KEY_STEPS): ["entry", id], ["search", words], ["chevron", id], ["click",
 * id], ["tab"], ["click_empty"] or ["key", name]. */
export type Step = [string, string?];

/** Steps on a fresh Help's contents, and what showed after each (the search box's words too). */
export interface KeySteps {
  name: string;
  steps: Step[];
  after: (Shown & { search: string })[];
}

export interface PythonHelp {
  sections: [string, string, string[]][];
  by_id: Record<string, { title: string; see: string[] }>;
  help_key: Record<string, string | null>;
  entry_for: Record<string, string | null>;
  /** tag()'s [tooltip, screen-reader name] for each key */
  tags: Record<string, [string, string]>;
  /** the keys 1.7.17's screens tagged their controls with */
  tagged: string[];
  /** each page as QTextBrowser's plain text, line by line (empty lines left out) */
  pages: Record<string, string[]>;
  ui: Record<"placeholder" | "contents" | "page" | "start" | "settings" | "questions" | "title" | "no_results", string>;
  first: Shown;
  searches: Search[];
  goes: Go[];
  /** the contents' keys while the current row is out of sight, and the contents given the focus with none */
  keys: KeySteps[];
}

/** The controls that 1.7.17 named with "…" after them. This app's words name a control without it. */
const NAMES = [
  "Add", "Add a folder", "Add Timbre to APO", "Add the target line as target", "Adjust", "Change", "Find", "History",
  "Import an EQ file", "Load a backup", "Open image", "Other measurements of this model", "Rename", "Save .txt",
  "Save a backup", "Save as a target", "Search Help", "Select features", "Show in History", "Sources", "Trace a graph image",
  "Your audio file",
];
const NAMED = new RegExp(`(?<![A-Za-z])(${NAMES.toSorted((a, b) => b.length - a.length).join("|").replaceAll(".", "\\.")})…`, "g");
/** What has another place or colour in this app: 1.7.17's words, and this app's. */
const MOVED: readonly (readonly [string, string])[] = [
  ["Rig change (below the Target row)", "Rig change (below Measurement)"],
  ["Rig change, below the Target row", "Rig change, below Measurement"],
  ["and, in blue, your measurement with the EQ", "and, in purple, your measurement with the EQ"],
  [
    "It is at the top of the window, or at the bottom if the control is at the top.",
    "It is in a corner of the page.",
  ],
  ["Each EQ is a version above the list (keys 1–9).", "Each EQ is a version in Listen (keys 1–9)."],
];
/** 1.7.17's words, as this app names its controls and says where they are. */
export const named = (words: string) =>
  MOVED.reduce((text, [was, now]) => text.replaceAll(was, now), words.replace(NAMED, "$1"));

/** This app's own entries, which 1.7.17's Help doesn't have: left out where Help is compared with it. */
export const OURS: ReadonlySet<string> = new Set(["q-target"]);

// (`ui`: the texts in the window's own boxes, which keep it: "Search Help…")
export const PY: PythonHelp = { ...JSON.parse(named(text)), ui: JSON.parse(text).ui };
