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
}

export const PY: PythonHelp = JSON.parse(text);
