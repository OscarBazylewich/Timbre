// Help's words (help-data.json, exported once from python-final: plan 1.5, T10) and the lookups 1.7.17's
// help_window.py and help_texts.py make of them: the keys a control is tagged with, the entry F1 opens for a key, a
// key's tooltip line and screen-reader name, the contents' groups, the search's match. The words are in the JSON file
// only: a change of Help's words is a change there.

import text from "./help-data.json?raw";

/** A body: paragraphs (a string) and bullets (a list of strings). */
export type Body = readonly (string | readonly string[])[];

/** A Help entry: a term, a question (its question as its title) or a setting. */
export interface Entry {
  id: string;
  title: string;
  body: Body;
  /** what people type for it that its page doesn't say: for the search only, never shown */
  words?: string;
  /** the ids of its Related links, as the data gives them (Related shows those that are entries) */
  see: readonly string[];
}

/** A group of the contents: Frequent problems, a group of terms, or a group of All settings. */
export interface Section {
  title: string;
  id: string;
  entries: readonly Entry[];
}

/** A word of the Guide's: plain words, a part the page fills in (format: how Python wrote its number, ".2f"; is: the
 * words of the name it gives; each: the words a loop's name takes in turn), or a choice of words. */
export type GuidePiece =
  | string
  | { code: string; format?: string; is?: GuidePiece[]; each?: GuideWords[] }
  | { if: string; then: GuidePiece[]; else: GuidePiece[] };
export type GuideWords = string | { pieces: GuidePiece[] };

/** What a demo shows, by kind, each in the code's order (rust\tools\export_help.py's KINDS). */
export interface DemoWords {
  /** in the card */
  says?: GuideWords[];
  /** under a control */
  notes?: GuideWords[];
  /** over a field, letter by letter */
  typed?: GuideWords[];
  /** a drag's words while it goes */
  labels?: GuideWords[];
  /** written on a control, or a picture's name */
  lines?: GuideWords[];
  /** a demo curve's name */
  curves?: GuideWords[];
  /** a mock menu's or list's rows, one list each */
  menus?: GuideWords[][];
  /** key caps */
  keys?: GuideWords[];
}

export interface GuideStep extends Omit<DemoWords, "says"> {
  chapter: string;
  title: string;
  text: GuideWords;
  alt_text?: GuideWords;
  /** the words its demo says, in order */
  says: GuideWords[];
  /** the card's own buttons */
  buttons?: GuideWords[];
  /** what the functions it uses show (its demo, its before and after), by name */
  demo_words: Record<string, DemoWords>;
}

/** A table of words as Python wrote it (guide_demos' ADJ: the setting, the value typed, its words). */
export type GuideTable = GuideWords | GuideTable[] | { [key: string]: GuideTable };

export interface HelpData {
  about: string;
  /** each Help key: its tooltip line ("": no tooltip, the key kept) and its Related ids */
  help: Record<string, { line: string; see: string[] }>;
  intro: string;
  steps: string[];
  terms: { title: string; terms: Entry[] }[];
  questions: { id: string; q: string; body: Body; words?: string; see: string[] }[];
  settings: { title: string; items: { key: string; title: string; body: Body; see?: string[] }[] }[];
  settings_intro: string;
  /** the apps of "Load the EQ in your EQ app" by platform: [key, name] as the Your EQ app list has them */
  load_eq: { platform: string; apps: [string, string][] }[];
  guide: {
    eq: GuideStep[];
    tracer: GuideStep[];
    /** what guide_demos.py's helpers and the Guide's start show, by function */
    demo_words: Record<string, DemoWords>;
    /** by file (eq, trace, demos): its tables of words, and what its functions that give words back give, for a
     * piece that only names them ({ code: "model()" }) */
    named: Record<string, Record<string, GuideTable>>;
    step_features: Record<string, string[]>;
    tool_demo: Record<string, string>;
  };
}

export const DATA: HelpData = JSON.parse(text);
export const HELP = DATA.help;

/** The page that is no entry: the start ("How to make an EQ") and All settings; Frequent problems is a group. */
export const START = "start";
export const SETTINGS = "settings";

// (Python's re: [^a-z]+ and [^a-z0-9]+ over str.lower(); ^-|-$ takes one dash off each end)
const pyLower = (s: string) => s.toLowerCase();
const trimDash = (s: string) => s.replace(/^-|-$/g, "");

/** A setting's entry id (AutoEQ Local's wikiSettingId): "set-" and its key as a slug. */
export function settingId(key: string): string {
  return `set-${trimDash(pyLower(key).replace(/[^a-z0-9]+/g, "-"))}`;
}

/** The key Help knows a setting by, or null: a "to" box shares its "from" box's (".1" to ".0", "_high" to "_low",
 * "_max" to "_min"), a list's item its list's (".N"). */
export function helpKey(key: string): string | null {
  for (const k of [
    key,
    key.replace(/\.1$/, ".0"),
    key.replace(/\.\p{Nd}+$/u, ""),
    key.replace(/_high$/, "_low"),
    key.replace(/_max$/, "_min"),
  ]) {
    if (Object.hasOwn(HELP, k)) return k;
  }
  return null;
}

/** The contents' groups in order: Frequent problems, the groups of terms, then the groups of All settings. A setting's
 * entry is "set-<key>", its Related links its key's (the data's own, if any, are replaced: help_window._entries). */
export const SECTIONS: readonly Section[] = [
  { title: "Frequent problems", id: "questions", entries: DATA.questions.map((q) => ({ ...q, title: q.q })) },
  ...DATA.terms.map((g) => ({ title: g.title, id: `g-${pyLower(g.title).replace(/[^a-z]+/g, "-")}`, entries: g.terms })),
  ...DATA.settings.map((g) => ({
    title: g.title,
    id: `sg-${trimDash(pyLower(g.title).replace(/[^a-z]+/g, "-"))}`,
    entries: g.items.map((e) => ({ id: settingId(e.key), title: e.title, body: e.body, see: HELP[helpKey(e.key) ?? ""]?.see ?? [] })),
  })),
];

/** Where the groups of All settings start in SECTIONS. */
export const SETTINGS_FROM = 1 + DATA.terms.length;

export const BY_ID: ReadonlyMap<string, Entry> = new Map(SECTIONS.flatMap((s) => s.entries.map((e) => [e.id, e] as const)));

/** The entry F1 opens for a key: the setting's own, else the first Related entry of its Help line; null without one. */
export function entryFor(key: string): string | null {
  const k = helpKey(key);
  if (!k) return null;
  if (BY_ID.has(settingId(k))) return settingId(k);
  return HELP[k].see.find((s) => BY_ID.has(s)) ?? null;
}

/** What Help gives a control tagged with `key` (help_window.tag): its tooltip line ("" for none) when the control
 * has none of its own, its name for a screen reader when it has none (the entry's title, else the line's first
 * sentence), and the entry F1 opens. A screen reader reads the tooltip after the name: no description of its own. */
export function helpOf(key: string): { line: string; name: string; entry: string | null } {
  const line = HELP[helpKey(key) ?? ""]?.line ?? "";
  const entry = entryFor(key);
  const title = entry ? (BY_ID.get(entry)?.title ?? "") : "";
  return { line, name: title || (line ? line.split(".")[0] : ""), entry };
}

/** A part tagged with a Help key (an empty key is no tag: help_window.entry_of_widget passes over it). */
export const TAGGED = "[data-help]:not([data-help=''])";

/** The Help entry for the control `el` belongs to (its own data-help, or the nearest part around it with one), or
 * null, also when that key has no entry (help_window.entry_of_widget). */
export function entryOfElement(el: Element | null): string | null {
  const key = el?.closest(TAGGED)?.getAttribute("data-help");
  return key ? entryFor(key) : null;
}

// (str.split()'s whitespace: what Python's str.isspace() calls space, unlike JavaScript's \s)
const PY_SPACE = /[\t\n\v\f\r\x1c-\x1f \x85\xa0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]+/;

/** The words typed in the search, as Python's q.text().lower().split(). */
export function searchWords(typed: string): string[] {
  return pyLower(typed)
    .split(PY_SPACE)
    .filter((w) => w !== "");
}

/** An entry's words, lowered, for the search: its title, every paragraph and bullet, and its words for the search only. */
const searchText = new Map<string, string>();
function wordsOf(e: Entry): string {
  let t = searchText.get(e.id);
  if (t === undefined) {
    t = pyLower([e.title, ...e.body.flatMap((b) => (typeof b === "string" ? [b] : b)), e.words ?? ""].join(" "));
    searchText.set(e.id, t);
  }
  return t;
}

/** Whether an entry has every word typed (in its title, its page or its words for the search, any case). */
export function matches(e: Entry, words: readonly string[]): boolean {
  const t = wordsOf(e);
  return words.every((w) => t.includes(w));
}

/** Every page Help can show: the start, All settings, each group and each entry. */
export function anchors(): string[] {
  return [START, SETTINGS, ...SECTIONS.map((s) => s.id), ...BY_ID.keys()];
}
