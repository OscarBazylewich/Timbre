// Help's contents and page, as 1.7.17's HelpWindow keeps them (help_window.py: render, show_page, show_entry): the
// rows (How to make an EQ, Frequent problems, the groups of terms, All settings with its groups, each group's
// entries), which are hidden by the search, which groups are open, the current row and the page shown. The window
// draws what view() gives after each step.
//
// One rule from 1.7.17 runs through it: a row opens its page when it becomes the current one, but rows chosen here (a
// search's result, an entry asked for) are chosen without opening their page again.

import { BY_ID, SECTIONS, SETTINGS, SETTINGS_FROM, START, matches, searchWords } from "./data";

export type RowKind = "page" | "group" | "entry";

/** A row of the contents as it shows. */
export interface Row {
  id: string;
  title: string;
  kind: RowKind;
  /** 0 for the top rows, 1 inside a group, 2 inside a group of All settings */
  depth: number;
  open: boolean;
  parent: string | null;
}

export interface View {
  rows: Row[];
  current: string | null;
  /** the page shown: "start", "settings", a group's id or an entry's id */
  page: string;
  /** the search has words and no entry has all of them: the page says so */
  noResults: boolean;
  /** each page shown counts one up; keep: the page was drawn again where it was scrolled to */
  shown: number;
  keep: boolean;
  found: number;
  /** counts one up each time a row is made the current one here or by a key: the contents scroll to it then (Qt's
   * _select and its tree's own scroll on a key), never when a group opens or closes */
  picked: number;
}

interface Node {
  id: string;
  title: string;
  kind: RowKind;
  parent: string | null;
  children: string[];
}

/** The rows in their order, as help_window._make_contents makes them. */
function tree(): Map<string, Node> {
  const nodes = new Map<string, Node>();
  const add = (id: string, title: string, kind: RowKind, parent: string | null) => {
    nodes.set(id, { id, title, kind, parent, children: [] });
    if (parent) nodes.get(parent)?.children.push(id);
  };
  add(START, "How to make an EQ", "page", null);
  let settings: string | null = null;
  SECTIONS.forEach((s, i) => {
    if (i === SETTINGS_FROM) {
      add(SETTINGS, "All settings", "group", null);
      settings = SETTINGS;
    }
    add(s.id, s.title, "group", settings);
    for (const e of s.entries) add(e.id, e.title, "entry", s.id);
  });
  return nodes;
}

const NODES = tree();
const ORDER = [...NODES.keys()];

/** Whether a page can show: the start, All settings, a group or an entry. */
export function isPage(id: string): boolean {
  return NODES.has(id);
}

export class Contents {
  private hidden = new Set<string>();
  private opened = new Set<string>();
  private text = "";
  current: string | null = null;
  page = START;
  noResults = false;
  found = 0;
  shown = 0;
  keep = false;
  picked = 0;

  constructor() {
    this.render();
    this.showPage(START);
  }

  /** The search box's words: the contents and the page follow at each change (Qt's textChanged). */
  get search(): string {
    return this.text;
  }

  setSearch(typed: string): void {
    if (typed === this.text) return;
    this.text = typed;
    this.render();
  }

  /** The contents with only the entries that have every word typed, each group with one open (the start row hidden,
   * All settings hidden when none of its groups has one), or all of them (the groups closed, but those holding the
   * page shown). A search with results shows one: the entry that was open if it is one, else the first, chosen in the
   * contents; a search with none says so on the page. */
  private render(keep = false): void {
    const words = searchWords(this.text);
    const now = this.page;
    let found = 0;
    let first: string | null = null;
    for (const s of SECTIONS) {
      let shown = 0;
      for (const e of s.entries) {
        const on = words.length ? matches(e, words) : true;
        this.setHidden(e.id, !on);
        if (on) shown++;
        if (words.length && on && first === null) first = e.id;
      }
      if (words.length) found += shown;
      this.setHidden(s.id, words.length > 0 && shown === 0);
      this.setOpen(s.id, words.length > 0 && shown > 0);
    }
    this.setHidden(START, words.length > 0);
    this.setHidden(SETTINGS, words.length > 0 && SECTIONS.slice(SETTINGS_FROM).every((s) => this.hidden.has(s.id)));
    this.setOpen(SETTINGS, words.length > 0);
    if (!words.length && NODES.has(now)) this.openAround(now);
    this.found = found;
    if (words.length && !found) {
      this.noResults = true;
      this.shown++;
      this.keep = false;
    } else if (words.length) {
      const show = BY_ID.has(now) && !this.hidden.has(now) ? now : (first as string);
      this.showPage(show, keep || show === now);
      this.select(show);
    } else if (!keep) {
      this.showPage(now, true);
    }
  }

  private setHidden(id: string, on: boolean): void {
    if (on) this.hidden.add(id);
    else this.hidden.delete(id);
  }

  private setOpen(id: string, on: boolean): void {
    if (on) this.opened.add(id);
    else this.opened.delete(id);
  }

  /** The groups around a row opened, so it shows. */
  private openAround(id: string): void {
    for (let p = NODES.get(id)?.parent; p; p = NODES.get(p)?.parent) this.opened.add(p);
  }

  /** One page: the start, All settings, a group or an entry; from its top unless kept where it was. */
  showPage(id: string, keep = false): void {
    if (!NODES.has(id)) return;
    this.page = id;
    this.noResults = false;
    this.keep = keep;
    this.shown++;
  }

  /** A row made the current one without opening its page (the page is done already). */
  private select(id: string): void {
    this.current = id;
    this.picked++;
  }

  /** An entry or a group shown on the page, chosen in the contents with its groups open; the search is cleared first
   * when it hid the row. An id that is no page changes nothing. */
  showEntry(id: string): void {
    if (!NODES.has(id)) return;
    if (this.hidden.has(id) && this.text) {
      this.text = "";
      this.render();
    }
    this.openAround(id);
    this.showPage(id);
    this.select(id);
  }

  /** A row became the current one, or was clicked or pressed Enter on: its page opens, once. */
  choose(id: string | null): void {
    if (id && id !== this.page) this.showEntry(id);
  }

  /** A group opened or closed (its chevron, the arrow keys, a double-click): no page opens. */
  setGroupOpen(id: string, on: boolean): void {
    if (NODES.get(id)?.kind === "group") this.setOpen(id, on);
  }

  isOpen(id: string): boolean {
    return this.opened.has(id);
  }

  /** The rows in sight in their order: not hidden, each group around them open. */
  rows(): Row[] {
    const out: Row[] = [];
    for (const id of ORDER) {
      const n = NODES.get(id) as Node;
      let seen = !this.hidden.has(id);
      let depth = 0;
      for (let p = n.parent; p; p = NODES.get(p)?.parent ?? null) {
        depth++;
        if (seen && (this.hidden.has(p) || !this.opened.has(p))) seen = false;
      }
      if (seen) out.push({ id, title: n.title, kind: n.kind, depth, open: this.opened.has(id), parent: n.parent });
    }
    return out;
  }

  /** The groups open (shown or not), in the rows' order. */
  openGroups(): string[] {
    return ORDER.filter((id) => this.opened.has(id) && !this.hidden.has(id));
  }

  /** A key in the contents, as Qt's tree takes it: Up, Down, Home and End move the current row (its page opens);
   * Right opens a closed group, then goes to its first row; Left closes an open group, else goes to the group around;
   * Enter opens the current row's page. Whether the key was the contents'. */
  key(k: string): boolean {
    const rows = this.rows();
    const at = rows.findIndex((r) => r.id === this.current);
    const row = at >= 0 ? rows[at] : undefined;
    const go = (i: number) => {
      const r = rows[Math.max(0, Math.min(rows.length - 1, i))];
      if (!r) return;
      const was = this.current;
      this.current = r.id;
      if (r.id !== was) {
        this.picked++;
        this.choose(r.id);
      }
    };
    switch (k) {
      case "ArrowDown":
        go(at < 0 ? 0 : at + 1);
        return true;
      case "ArrowUp":
        go(at < 0 ? 0 : at - 1);
        return true;
      case "Home":
        go(0);
        return true;
      case "End":
        go(rows.length - 1);
        return true;
      case "ArrowRight":
        if (row?.kind === "group") {
          if (!row.open) this.setOpen(row.id, true);
          else if (rows[at + 1]?.parent === row.id) go(at + 1);
        }
        return true;
      case "ArrowLeft":
        if (row?.kind === "group" && row.open) this.setOpen(row.id, false);
        else if (row?.parent) go(rows.findIndex((r) => r.id === row.parent));
        return true;
      case "Enter":
        this.choose(this.current);
        return true;
      default:
        return false;
    }
  }

  view(): View {
    return {
      rows: this.rows(),
      current: this.current,
      page: this.page,
      noResults: this.noResults,
      shown: this.shown,
      keep: this.keep,
      found: this.found,
      picked: this.picked,
    };
  }
}
