// Rust's side of Find stood in for (rust\studio's find.rs and files.rs, rust\find), for the tests, the pictures and the
// speed checks: a few files in the app, on this PC and in the online lists, searched and worded as Rust does. What the
// real one does is tested in Rust, and with the page in tests\e2e\find.test.mts.

import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { cmdError, type Handlers } from "../../src/lib/api/mock";
import type { Choices } from "../../src/lib/api/types/Choices.gen";
import type { EqState } from "../../src/lib/api/types/EqState.gen";
import type { Filters } from "../../src/lib/api/types/Filters.gen";
import type { FindAnswer } from "../../src/lib/api/types/FindAnswer.gen";
import type { FindRowsArgs } from "../../src/lib/api/types/FindRowsArgs.gen";
import type { FilesUsed } from "../../src/lib/api/types/FilesUsed.gen";
import type { FoundRow } from "../../src/lib/api/types/FoundRow.gen";
import type { InputsRigs } from "../../src/lib/api/types/InputsRigs.gen";
import type { LibraryStatus } from "../../src/lib/api/types/LibraryStatus.gen";
import type { Line } from "../../src/lib/api/types/Line.gen";
import type { ListsStatus } from "../../src/lib/api/types/ListsStatus.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import type { SourceArgs } from "../../src/lib/api/types/SourceArgs.gen";
import { appState } from "../main/fixture";
import { WORDS } from "../wait/words";

export type Kind = "target" | "measurement";

/** An entry of This PC or of the online lists. */
export interface Entry {
  id: string;
  kind: Kind;
  name: string;
  sub: string;
  site: string;
  rig: string;
  files?: string[];
  /** the app can't download it */
  link?: boolean;
}

const NAMES: Record<string, string> = { "5128": "B&K 5128", "711": "711-type coupler (IEC 60318-4)", "43AG": "GRAS 43AG" };
export const SUPER = "Super* Review IEMs";
export const HANGOUT = "Hangout.Audio IEMs (Crinacle, 5128)";
const AUTOEQ = "AutoEq (GitHub)";
export const GATE = "Truthear GATe (Wide Bore Tips) (L800 IEM)";
// (Rust's words, letter for letter: window.test.ts holds them to its source)
/** Preview of a database that refuses a download. */
export const BROWSE = (site: string) => `${site} blocks direct downloads. Click Trace to open the page and trace the graph.`;
/** Its Use, which goes on with the trace. */
export const REFUSED = (site: string) => `${site} blocks direct downloads. Opening the page to trace the graph instead.`;
export const TRACE_TIP = "This site blocks direct downloads. Click Trace to open it and trace a graph screenshot.";
/** What the website's trace and the wait say in Find's line. */
export const FLOW = [
  "Offline: untick Offline in Settings to open this entry",
  "Couldn't open the website for this entry",
  "No website link found for this entry",
  "Timed out after 10 minutes without a screenshot. Select the entry again.",
];
export const NEEDS_INTERNET =
  "This entry isn't downloaded, and the app is offline. Untick Offline in Settings to download it.";
export const NOTHING_NEW = "No new files on this PC";
export const LOADING = "Loading online lists…";
export const OFFLINE = "Offline: downloaded online entries are still available";

const online = (id: string, name: string, sub: string, site: string, rig: string, more: Partial<Entry> = {}): Entry => ({
  id, kind: "measurement", name, sub, site, rig, ...more,
});

const DB: Entry[] = [
  online("s1", "Tangzu XuanWu Gate", "Tangzu", HANGOUT, "5128", { link: true }),
  online("s2", "Truthear Gate", "Fahryst · in-ear", AUTOEQ, "711"),
  online("s3", "Truthear Gate", "Filk · in-ear", AUTOEQ, "711"),
  online("s4", "Truthear Gate", "Jaytiss · in-ear", AUTOEQ, "711"),
  online("s5", "Truthear Gate", "Truthear", HANGOUT, "5128", { link: true }),
  online("s6", "Truthear Gate", "Truthear", SUPER, "711"),
  online("s7", "Truthear Gate SE", "Truthear", SUPER, "711"),
  online("s8", "Truthear Gate", "Truthear", "Precogvision", "711?"),
  online("s9", "Sennheiser HD 600", "Sennheiser", "listener800 5128 headphones", "5128"),
  online("t1", "JM-1 with a 10 dB bass shelf", "Target", HANGOUT, "5128", { kind: "target", link: true }),
  online("t2", "Harman in-ear 2019", "in-ear", AUTOEQ, "711", { kind: "target" }),
];

const PC: Entry[] = [
  { id: "p1", kind: "measurement", name: "Truthear Gate (oratory1990)", sub: "measurement · ~\\Downloads", site: "pc", rig: "" },
  { id: "p2", kind: "measurement", name: GATE, sub: "10 files · D:\\Music\\Measurements", site: "pc", rig: "5128" },
  { id: "p3", kind: "target", name: "Diffuse field (5128)", sub: "target · ~\\Documents\\Targets", site: "pc", rig: "5128" },
];

/** The stand-in's answers are in and drawn: turns of the event loop, as many as the longest chain of calls takes. */
export async function settled(): Promise<void> {
  const { port1, port2 } = new MessageChannel();
  for (let i = 0; i < 12; i++) {
    await new Promise((r) => {
      port1.onmessage = r;
      port2.postMessage(0);
    });
  }
  port1.close();
  await tick();
}

const commas = (n: number) => n.toLocaleString("en-US");
const plural = (n: number) => `${n} file${n === 1 ? "" : "s"}`;

export class FindStand {
  targets = ["Diffuse field (5128, -1 dB per octave tilt).txt", "Harman 2018.txt"];
  target = "Harman 2018.txt";
  /** Your measurements: each its files. */
  devices: Record<string, string[]> = {
    [GATE]: ["L", "R"].map((side) => `${GATE} ${side}.txt`),
    "HD 600": ["HD 600 L.txt", "HD 600 R.txt"],
  };
  excluded: string[] = ["HD 600 L.txt", "HD 600 R.txt"];
  pc = PC;
  db = DB;
  saved: Partial<Record<Kind, Filters>> = {};
  shown = ["sources", "trace"];
  loading = false;
  scanning = false;
  offline = false;
  /** The databases that refuse a download when it is tried. */
  refuses = new Set<string>();
  told: Message[] = [];
  /** The windows opened. */
  opened: string[] = [];
  counts = { changes: 1, app: 1 };
  /** After each rig's tag: "⇄" (its curves are converted to your target's rig). */
  tagEnd = "";
  /** The number that each tab shows, in place of its own. */
  tabCount: string | null = null;
  /** What a command waits for (its name), to look at the window meanwhile. */
  held = new Map<string, Promise<void>>();

  constructor(change: Partial<FindStand> = {}) {
    Object.assign(this, change);
  }

  get inputs(): InputsRigs {
    const files = Object.values(this.devices).flat();
    return {
      rigs: {},
      targets: this.targets,
      active_target: this.targets.includes(this.target) ? this.target : (this.targets[0] ?? ""),
      measurements: files.map((name) => ({ name, included: !this.excluded.includes(name) })),
      device: "",
    };
  }

  get settings(): Record<string, unknown> {
    return { files: { active_target: this.target, excluded: this.excluded }, scoring: { band_hz: [20, 20000] } };
  }

  #take(settings: Record<string, unknown>): void {
    const files = settings.files as { active_target: string; excluded: string[] };
    [this.target, this.excluded] = [files.active_target, files.excluded];
  }

  // ---------------------------------------------------------------- find_rows

  #tag(rig: string) {
    const key = rig.replace("?", "");
    if (!NAMES[key]) return { words: "rig ?", tip: "Measurement rig unknown" };
    return { words: rig + this.tagEnd, tip: `Measured on: ${NAMES[key]}${rig.endsWith("?") ? ", likely\nFrom its name" : ""}` };
  }

  #row(e: Entry, src: "pc" | "db", ask: FindRowsArgs): FoundRow {
    const key = `${src}:${e.id}`;
    const shown = !!ask.previews?.includes(key);
    const sub = src === "db" ? `${e.sub} · ${e.site}` : e.sub;
    const what = e.kind;
    return {
      key, src, id: e.id, names: [], name: e.name, title: e.name,
      sub: ask.busy === key ? "Downloading…" : sub, sub_tip: sub,
      tag: this.#tag(e.rig),
      other: e.kind === ask.kind ? null : { words: `${what}?`, tip: `Listed as a ${what} in the database` },
      mark: e.link
        ? { mark: "trace", words: "trace from website ↗", tip: TRACE_TIP }
        : src === "db" ? { mark: "download", tip: "Downloads when you click Use or Preview" } : null,
      preview: e.link ? null : { words: shown ? "Hide" : "Preview", tip: shown ? "" : "Show as a dotted line on the graph without selecting it" },
      use_on: !ask.busy, more: null, files_shown: null,
    };
  }

  #own(ask: FindRowsArgs): Line[] {
    const line = (name: string, names: string[], current: boolean, sub: string, files_shown: boolean | null): Line => {
      const key = `app:${name}`;
      const shown = !!ask.previews?.includes(key);
      return {
        line: "row",
        row: {
          key, src: "app", id: null, names, name, title: `${current ? "✓ " : ""}${name}`, sub, sub_tip: sub,
          tag: this.#tag(name.includes("5128") || name === GATE ? "5128" : ""), other: null, mark: null,
          preview: { words: shown ? "Hide" : "Preview", tip: shown ? "" : "Show as a dotted line on the graph without selecting it" },
          use_on: !ask.busy, more: `More actions for ${name}`, files_shown,
        },
      };
    };
    if (ask.kind === "target") {
      return this.targets.map((n) => line(n.replace(/\.txt$/, ""), [n], n === this.target, n === this.target ? "your target" : "saved", null));
    }
    return Object.entries(this.devices).flatMap(([name, files]) => {
      const open = !!ask.expanded?.includes(name);
      const on = files.filter((f) => !this.excluded.includes(f)).length;
      const selected = on === files.length ? " · all selected" : on ? ` · ${on} selected` : "";
      const row = line(name, files, on > 0, plural(files.length) + selected, open);
      const under = files.map((f): Line => ({
        line: "file",
        file: { name: f, included: !this.excluded.includes(f), tip: "Include in average", more: `More actions for ${f}` },
      }));
      return open ? [row, ...under] : [row];
    });
  }

  rows(ask: FindRowsArgs): FindAnswer {
    const ws = (ask.words ?? "").toLowerCase().split(/\s+/).filter(Boolean);
    const f = ask.filters!;
    const has = (text: string) => ws.every((w) => text.toLowerCase().includes(w));
    const wanted = (e: Entry) => (ask.any_kind || e.kind === ask.kind) && has(`${e.name} ${e.sub} ${e.site}`);
    const passes = (e: Entry) =>
      (!f.rig || e.rig === f.rig) && (!f.site || e.site === f.site) && !(f.dl && e.link) &&
      !(f.sure && (!e.rig || e.rig.endsWith("?")));
    const rowOf = (l: Line) => (l.line === "row" ? l.row.name : l.line === "file" ? l.file.name : "");
    let own = this.#own(ask);
    let of = "";
    own = own.filter((l) => {
      if (l.line === "row") of = rowOf(l);
      return has(of) && (!f.rig || of.includes(f.rig) || (f.rig === "5128" && of === GATE));
    });
    const dbAll = this.db.filter(wanted);
    const found = { app: own, pc: this.pc.filter(wanted).filter((e) => (!f.rig || e.rig === f.rig) && !(f.sure && !e.rig)), db: dbAll.filter(passes) };
    const n = { app: own.filter((l) => l.line === "row").length, pc: found.pc.length, db: found.db.length };
    const lines: Line[] = [];
    const part = (tab: "app" | "pc" | "db", title: string, rows: Line[], limit: number) => {
      if ((ask.tab !== "all" && ask.tab !== tab) || !rows.length) return;
      if (ask.tab === "all") lines.push({ line: "heading", words: `${title}  ·  ${commas(n[tab])}` });
      for (const r of rows.slice(0, limit)) lines.push(r);
      if (rows.length > limit) {
        lines.push({ line: "note", words: `${commas(rows.length - limit)} more: refine your search${ask.tab === "all" ? `, or switch to ${title} above` : ""}` });
      }
    };
    const most = (all: number) => (ask.tab === "all" ? all : 400) * this.more;
    part("app", "In the app", own, Infinity);
    part("pc", "This PC", found.pc.map((e) => ({ line: "row", row: this.#row(e, "pc", ask) })), most(40));
    part("db", "Online databases", found.db.map((e) => ({ line: "row", row: this.#row(e, "db", ask) })), most(120));
    if (!lines.length) {
      const pc = this.scanning ? "Searching this PC…" : NOTHING_NEW;
      const none = this.loading ? "No results · Still loading online lists…" : "No results";
      lines.push({ line: "note", words: ask.tab === "pc" && !ws.length ? pc : none });
    }
    const list = (any: string, value: string, all: string[]): Choices => {
      const by = new Map<string, number>();
      for (const v of all) by.set(v, (by.get(v) ?? 0) + 1);
      if (value && !by.has(value)) by.set(value, 0);
      const choices = [{ value: "", words: any }, ...[...by].sort().map(([v, k]) => ({ value: v, words: `${v || "Rig not known"} (${commas(k)})` }))];
      return { choices, chosen: Math.max(0, choices.findIndex((c) => c.value === value)) };
    };
    const [listing, searching] = [this.loading ? "…" : "", this.scanning ? "…" : ""];
    const tabs: FindAnswer["tabs"] = [
        { tab: "all", count: `${commas(n.app + n.pc + n.db)}${listing}`, words: "All" },
        { tab: "app", count: `${n.app}`, words: "In the app" },
        { tab: "pc", count: `${commas(n.pc)}${searching}`, words: "This PC" },
        { tab: "db", count: `${commas(n.db)}${listing}`, words: "Online databases" },
      ];
    return {
      lines,
      tabs: this.tabCount === null ? tabs : tabs.map((t) => ({ ...t, count: `${this.tabCount}${t.tab === "pc" ? searching : ""}` })),
      rig: list("All rigs", f.rig, dbAll.map((e) => e.rig)),
      form: { choices: [{ value: "", words: ask.kind === "target" ? "Made for all types" : "All types" }, { value: "iem", words: "IEM (7)" }, { value: "hp", words: "Headphone (1)" }], chosen: 0 },
      site: list("All sources", f.site, dbAll.map((e) => e.site)),
      sure: f.sure, dl: f.dl,
      clear: !!(f.rig || f.form || f.site || f.sure || f.dl),
      status: this.offline ? OFFLINE : this.loading ? LOADING : "",
    };
  }
  /** Rust's limits times this (the speed checks draw more rows than Rust ever sends). */
  more = 1;

  // ---------------------------------------------------------------- the other commands

  #entry(a: SourceArgs): Entry | undefined {
    return [...this.pc, ...this.db].find((e) => e.id === a.id);
  }

  #refused(e: Entry | undefined, words: (site: string) => string) {
    if (!e || !this.refuses.has(e.site)) return null;
    // (the database is list only from now on)
    this.db = this.db.map((x) => (x.site === e.site ? { ...x, link: true } : x));
    this.counts.changes++;
    return { list_only: { id: e.id, message: words(e.site) } };
  }

  #use(a: SourceArgs): FilesUsed | { list_only: { id: string; message: string } } {
    const e = this.#entry(a)!;
    const refused = this.#refused(e, REFUSED);
    if (refused) return refused;
    if (a.src === "db" && this.offline) throw cmdError("words", NEEDS_INTERNET);
    const before = this.settings.files as Record<string, unknown>;
    const names = [`${e.name}.txt`];
    if (a.kind === "target") {
      this.targets = [...this.targets, ...names];
      this.target = names[0];
    } else {
      this.excluded = Object.values(this.devices).flat();
      this.devices = { ...this.devices, [e.name]: names };
    }
    return { kind: a.kind ?? "measurement", name: e.name, names, created: names, before, settings: this.settings, inputs: this.inputs };
  }

  #move(kind: Kind, name: string) {
    if (kind === "target") {
      this.targets = this.targets.filter((n) => n !== name);
      this.devices = { ...this.devices, [name.replace(/\.txt$/, "")]: [name] };
      if (this.target === name) this.target = this.targets[0] ?? "";
    } else {
      this.devices = Object.fromEntries(
        Object.entries(this.devices).map(([d, fs]) => [d, fs.filter((f) => f !== name)]).filter(([, fs]) => fs.length),
      ) as Record<string, string[]>;
      this.targets = [...this.targets, name].sort();
    }
    return { name, settings: this.settings, inputs: this.inputs };
  }

  #remove(kind: Kind, names: string[]) {
    if (kind === "target") this.targets = this.targets.filter((n) => !names.includes(n));
    else {
      this.devices = Object.fromEntries(
        Object.entries(this.devices).map(([d, fs]) => [d, fs.filter((f) => !names.includes(f))]).filter(([, fs]) => fs.length),
      ) as Record<string, string[]>;
    }
    return { settings: this.settings, inputs: this.inputs };
  }

  get lists(): ListsStatus {
    return { loading: this.loading, sites: [], count: this.db.length, updated: null, changes: this.counts.changes };
  }

  get library(): LibraryStatus {
    return {
      scanning: this.scanning, seen: 0, found: this.pc.length, cloud: 0, folders: [], finished: null, error: "",
      count: this.pc.length, app_changes: this.counts.app, changes: 1,
    };
  }

  handlers(args: { kind?: Kind; previews?: string[] } = {}): Handlers {
    const wait = async (name: string) => void (await this.held.get(name));
    return {
      win_args: { kind: "measurement", previews: [], ...args } as never,
      app_state: () =>
        appState({
          offline: this.offline,
          features: { mode: "custom", on: this.shown, defaults: true, shown: this.shown },
          ui: { picker: this.saved } as never,
        }),
      eq_state: () => ({ settings: this.settings, inputs: this.inputs }) as unknown as EqState,
      eq_save_settings: ({ settings }) => {
        this.#take(settings as Record<string, unknown>);
        return { inputs: this.inputs };
      },
      find_rows: async (a) => {
        const answer = this.rows(a);
        await wait("find_rows");
        return answer;
      },
      db_refresh: () => this.lists,
      lib_scan: () => this.library,
      app_set_ui: ({ value }) => {
        Object.assign(this.saved, value);
        return null;
      },
      eq_preview: async (a) => {
        await wait("eq_preview");
        const name = a.names?.length ? (a.name ?? a.names[0]) : (this.#entry(a)?.name ?? "");
        return this.#refused(this.#entry(a), BROWSE) ?? { name, kind: a.kind ?? "measurement", vals: [0, 1, 2] };
      },
      files_use: async (a) => {
        await wait("files_use");
        return this.#use(a);
      },
      files_move: ({ kind, name }) => this.#move(kind as Kind, name as string),
      files_remove: ({ kind, names }) => this.#remove(kind as Kind, names as string[]) as never,
      wait_start: { then: "started", window: WORDS },
      win_tell: ({ message }) => {
        this.told.push(message);
        return null as never;
      },
      win_open: ({ label }) => {
        this.opened.push(label);
        return "made" as never;
      },
      win_close: null as never,
      help_hover: null as never,
    };
  }

  /** What Rust tells as the lists move. */
  async listsMoved(change: Partial<FindStand> = {}): Promise<void> {
    Object.assign(this, change);
    this.counts.changes++;
    await emit("lists", { loading: this.loading, count: this.db.length, changes: this.counts.changes });
  }
}

/** `n` made-up online entries. */
export const madeUp = (n: number): Entry[] =>
  Array.from({ length: n }, (_, i) => online(`fake${i}`, `Fakeone ${i}`, `Maker ${i % 90}`, `Site ${i % 150}`, i % 3 ? "711" : "5128"));
