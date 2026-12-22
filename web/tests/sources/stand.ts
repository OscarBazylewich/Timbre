// Rust's side of Sources stood in for (rust\studio's find.rs: sources_view and its changes, words as there), for the
// tests and the pictures. What the real one does is tested in Rust, and with the page in tests\e2e\find.test.mts.

import { emit } from "@tauri-apps/api/event";
import { cmdError, type Handlers } from "../../src/lib/api/mock";
import type { DatabaseGroup } from "../../src/lib/api/types/DatabaseGroup.gen";
import type { DirectoryItem } from "../../src/lib/api/types/DirectoryItem.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import type { SourcesArgs } from "../../src/lib/api/types/SourcesArgs.gen";
import type { SourcesChange } from "../../src/lib/api/types/SourcesChange.gen";
import type { SourcesView } from "../../src/lib/api/types/SourcesView.gen";
import { appState } from "../main/fixture";
import { FindStand } from "../find/stand";

/** One known database: its group, name, address, type, rig, how many curves (none: its list failed to load), and
 * whether the app traces them from a picture. */
type Known = [group: string, name: string, url: string, type: string, rig: string, curves: number | null, traced?: boolean];

const KNOWN: Known[] = [
  ["all", "AutoEq (GitHub)", "https://github.com/jaakkopasanen/AutoEq", "", "", 8884],
  ["iem", "Hangout.Audio IEMs (Crinacle, 711)", "https://graph.hangout.audio/iem/711/", "IEM", "711", 1930, true],
  ["iem", "Super* Review IEMs", "https://squig.link/", "IEM", "711", 2416],
  ["iem", "Precogvision", "https://precog.squig.link/", "IEM", "711", null],
  ["5128", "Hangout.Audio IEMs (Crinacle, 5128)", "https://graph.hangout.audio/iem/5128/", "IEM", "5128", 1204, true],
  ["5128", "listener800 5128 headphones", "https://listener800.github.io/", "Headphone", "5128", 310],
  ["hp", "Super* Review headphones", "https://squig.link/hp.html", "Headphone", "", 512],
];
/** (window.test.ts holds them to Rust's) */
export const TITLES = [
  ["all", "Groups (many measurement sources)"],
  ["iem", "IEMs · 711-type coupler"],
  ["5128", "IEMs and headphones · B&K 5128"],
  ["hp", "Headphones"],
  ["earbuds", "Earbuds"],
  ["added", "Added by you"],
];
export const DIRECTORY: DirectoryItem[] = [
  { name: "Example", type: "IEMs", group: "iem", url: "https://example.squig.link/" },
  { name: "Sample", type: "5128", group: "5128", url: "https://sample.squig.link/" },
  { name: "Super* Review IEMs", type: "IEMs", group: "iem", url: "https://squig.link/" },
];
export const NOTHING_FOUND = "No matches. Try a different search or select All.";
export const NO_FOLDERS = "No folders added, so Downloads, Documents, Desktop and Music are searched";

interface Databases {
  off: string[];
  extra: string[];
  extra_off: string[];
}
type Settings = { databases: Databases; library: { folders: string[] } };

const hostOf = (url: string) => url.replace(/^https?:\/\//, "").replace(/\/$/, "");
const urlKey = (url: string) => url.trim().replace(/\/+$/, "").toLowerCase();
const normal = (folder: string) => {
  const p = folder.replaceAll("/", "\\").replace(/\\+$/, "");
  return p[0].toUpperCase() + p.slice(1);
};
const commas = (n: number) => n.toLocaleString("en-US");
const lastName = (folder: string) => folder.split("\\").at(-1) ?? folder;

export class SourcesStand {
  settings: Settings = {
    databases: { off: [], extra: [], extra_off: [] },
    library: { folders: [] },
  };
  offline = false;
  loading = false;
  directory: DirectoryItem[] | null = DIRECTORY;
  curves: Record<string, number> = {};
  told: Message[] = [];
  /** What Rust saved last. */
  saved: Settings | null = null;

  constructor(change: Partial<SourcesStand> = {}) {
    Object.assign(this, change);
  }

  get all(): Known[] {
    const { extra } = this.settings.databases;
    return [...KNOWN, ...extra.map((u): Known => ["added", hostOf(u), u, "", "", 27])];
  }

  #change(s: Settings, change: SourcesChange): Partial<SourcesView> {
    const db = s.databases;
    const mine = (url: string) => db.extra.includes(url);
    switch (change.do) {
      case "turn":
        for (const url of change.urls) {
          const key = mine(url) ? "extra_off" : "off";
          db[key] = db[key].filter((u) => u !== url);
          if (!change.on) db[key].push(url);
        }
        return {};
      case "add": {
        if (!/^https?:\/\//.test(change.url.trim())) return { refused: "Enter a database URL starting with https:// or http://" };
        if ([...KNOWN.map((k) => k[2]), ...db.extra].some((u) => urlKey(u) === urlKey(change.url))) return { refused: "Database already added" };
        db.extra.push(change.url.trim());
        return { said: this.offline ? "Database added" : "Database added. Loading list…" };
      }
      case "remove": {
        const [at, off] = [db.extra.indexOf(change.url), db.extra_off.includes(change.url)];
        db.extra = db.extra.filter((u) => u !== change.url);
        db.extra_off = db.extra_off.filter((u) => u !== change.url);
        return { said: `Removed “${hostOf(change.url)}”`, undo: { do: "put_back", url: change.url, at, off } };
      }
      case "put_back":
        db.extra.splice(change.at, 0, change.url);
        if (change.off) db.extra_off.push(change.url);
        return {};
      case "add_folder": {
        const folder = normal(change.folder);
        if (s.library.folders.some((f) => f.toLowerCase() === folder.toLowerCase())) return { refused: "Folder already added" };
        s.library.folders.push(folder);
        return {};
      }
      case "remove_folder": {
        const at = s.library.folders.indexOf(change.folder);
        s.library.folders.splice(at, 1);
        return { said: `Removed “${lastName(change.folder)}”`, undo: { do: "put_back_folder", folder: change.folder, at, copies: 1 } };
      }
      case "put_back_folder":
        s.library.folders.splice(change.at, 0, change.folder);
        return {};
    }
  }

  view(ask: SourcesArgs): SourcesView {
    const s = structuredClone((ask.settings ?? this.settings) as Settings);
    const done = ask.change ? this.#change(s, ask.change) : {};
    const [db, was] = [s.databases, this.settings];
    this.settings = s;
    const { all } = this;
    this.settings = was;
    const isOff = (u: string) => db.off.includes(u) || db.extra_off.includes(u);
    const search = (ask.search ?? "").trim().toLowerCase();
    const curvesOf = (of: Known[]) => of.reduce((sum, k) => sum + (isOff(k[2]) ? 0 : (k[5] ?? 0)), 0);
    const groups: DatabaseGroup[] = TITLES.flatMap(([key, title]) => {
      const members = all.filter(([g]) => g === key);
      const rows = members
        .filter(([, name]) => name.toLowerCase().includes(search))
        .map(([, name, url, type, rig, count, traced]) => {
          const on = !isOff(url);
          const curves = !on ? "off" : count === null ? "failed to load" : commas(count) + (traced ? " · from image" : "");
          const error = on && count === null ? "The website didn't answer in time" : null;
          return { name, url, on, type, rig, curves, error, extra: key === "added" };
        })
        .filter((r) => !ask.show || ask.show === "all" || r.on === (ask.show === "on"));
      if (!rows.length) return [];
      const [on, curves] = [rows.filter((r) => r.on).length, curvesOf(members)];
      const tick = on === rows.length ? "on" : on ? "mixed" : "off";
      const line = `${members.filter((k) => !isOff(k[2])).length} of ${members.length} on${curves ? ` · ${commas(curves)}` : ""}`;
      return [{ key, title, line, tick, rows } as DatabaseGroup];
    });
    return {
      settings: s as unknown as Record<string, unknown>,
      refused: null, said: null, undo: null,
      folders: s.library.folders.map((path) => ({ path, curves: this.curves[path] ?? 0 })),
      folder_start: s.library.folders.at(-1) ?? "C:\\Users\\you",
      folders_empty: NO_FOLDERS,
      search_line: "212 curve files in Downloads, Documents, Desktop and Music",
      groups,
      nothing: groups.length ? null : NOTHING_FOUND,
      db_line: this.loading ? "In progress…" : `${all.filter((k) => !isOff(k[2])).length} on · ${commas(curvesOf(all))} curves`,
      ...done,
    };
  }

  handlers(): Handlers {
    const { lists, library } = new FindStand();
    return {
      app_state: () => appState({ offline: this.offline }),
      sources_view: (a) => this.view(a),
      eq_save_settings: ({ settings }) => {
        this.saved = structuredClone(settings) as Settings;
        this.settings = structuredClone(settings) as Settings;
        return { inputs: new FindStand().inputs };
      },
      db_refresh: () => lists,
      lib_scan: () => library,
      db_directory: () => {
        if (!this.directory) throw cmdError("words", "No answer");
        return { items: [...this.directory] };
      },
      open_url: null as never,
      eq_open_folder: null as never,
      win_tell: ({ message }) => {
        this.told.push(message);
        return null as never;
      },
      win_close: null as never,
      help_hover: null as never,
    };
  }

  async listsMoved(change: Partial<SourcesStand> = {}): Promise<void> {
    Object.assign(this, change);
    await emit("lists", { loading: this.loading, count: 1, changes: 2 });
  }
}
