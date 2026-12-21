// What 1.7.17's Help window made of its words (web\tests\help\fixtures\python-help.json, recorded once from
// python-final by rust\tools\export_help.py on a copy of the app), for the checks that the new Help gives the same.

import text from "./fixtures/python-help.json?raw";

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

export const PY: PythonHelp = JSON.parse(text);
