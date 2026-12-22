// Sources' state (sources_window.py): Rust's table of the saved settings (sources_view: it makes a change itself, words
// it and gives its Undo). One thing at a time, in order: each change is made to the settings as they are saved then
// (never to a copy kept here, which would undo what Make an EQ saved meanwhile), and is saved before the next.
//
// Every change is saved and told to the main window at once, so its title bar's X loses nothing; the lists load half a
// second after the last one.

import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import { fault } from "../../lib/api/faults";
import type { DatabaseGroup } from "../../lib/api/types/DatabaseGroup.gen";
import type { DatabaseRow } from "../../lib/api/types/DatabaseRow.gen";
import type { DirectoryItem } from "../../lib/api/types/DirectoryItem.gen";
import type { SourcesChange } from "../../lib/api/types/SourcesChange.gen";
import type { SourcesView } from "../../lib/api/types/SourcesView.gen";
import { tell } from "../../lib/ui";

export type Show = "all" | "on" | "off";

/** How long after the last change the lists load (ms). */
export const LOAD_AFTER_MS = 500;

const words = (e: unknown): string => studioError(e, "").words;

/** An address as Rust compares two (find.rs's url_key). */
export const urlKey = (url: string): string => url.trim().replace(/\/+$/, "").toLowerCase();

/** What Undo of a change does, and its words, where Rust gives none (it does for a ✕). */
interface Undoable {
  said?: string;
  undo: SourcesChange;
}

export class Sources {
  view = $state.raw<SourcesView | null>(null);
  failed = $state("");
  search = $state("");
  show = $state<Show>("all");
  /** The table is of a search, or of those on or off. */
  narrowed = $state(false);
  /** The groups folded away: in the plain list only, so a search never hides what it finds. */
  #folded = $state.raw<ReadonlySet<string>>(new Set());
  /** The row the keys are on: a database's address, or a group's key. */
  at = $state<string | null>(null);

  /** squig.link's list (null: not here yet) and why there is none. */
  directory = $state.raw<readonly DirectoryItem[] | null>(null);
  directoryFailed = $state(false);
  offline = $state(false);
  /** The addresses the table has, whatever its search shows. */
  added = $state.raw<ReadonlySet<string>>(new Set());

  readonly #say: (words: string, ms?: number, undo?: () => void) => void;
  #queue: Promise<unknown> = Promise.resolve();
  #stale = false;
  /** Whether each database is on once the switches pressed so far are done: a second press comes before the table is
   * drawn again. */
  readonly #turning = new Map<string, { on: boolean }>();
  #load: { timer: ReturnType<typeof setTimeout>; folders: boolean } | null = null;
  #ended = false;

  constructor(say: (words: string, ms?: number, undo?: () => void) => void) {
    this.#say = say;
  }

  start(): void {
    call("app_state", {}).then(
      ({ offline }) => (this.offline = offline),
      (e: unknown) => fault("Couldn't read whether the app is offline", e),
    );
    void this.draw();
  }

  end(): void {
    this.#ended = true;
    clearTimeout(this.#load?.timer);
  }

  #next<T>(work: () => Promise<T>): Promise<T> {
    const done = this.#queue.then(work);
    this.#queue = done.catch(() => {});
    return done;
  }

  /** The table as it is now (another search, a list that loaded). Asked many times while one waits: once. */
  draw(): Promise<void> {
    if (this.#stale) return this.#queue as Promise<void>;
    this.#stale = true;
    return this.#next(async () => {
      this.#stale = false;
      if (this.#ended) return;
      try {
        this.#put(await this.#ask());
        this.failed = "";
      } catch (e) {
        this.failed = words(e);
      }
    });
  }

  /** Rust's table for the search as it is now (it can be another one by the time Rust answers). */
  async #ask(change?: SourcesChange): Promise<{ view: SourcesView; narrowed: boolean }> {
    const { search, show } = this;
    const view = await call("sources_view", { search, show, change });
    return { view, narrowed: !!search.trim() || show !== "all" };
  }

  #put({ view, narrowed }: { view: SourcesView; narrowed: boolean }): void {
    [this.view, this.narrowed] = [view, narrowed];
  }

  /** A change made and saved; `near`: where Rust's "Database already added" shows. Was it made? */
  change(change: SourcesChange, near?: HTMLElement | null, undoable?: (view: SourcesView) => Undoable | null) {
    const turned = change.do === "turn" ? { on: change.on } : null;
    const urls = change.do === "turn" ? change.urls : [];
    if (turned) for (const url of urls) this.#turning.set(url, turned);
    return this.#next(async (): Promise<boolean> => {
      try {
        const answer = await this.#ask(change);
        const { view } = answer;
        if (view.refused) {
          tell(near ?? null, view.refused);
          return false;
        }
        await call("eq_save_settings", { settings: view.settings });
        this.#put(answer);
        const own = undoable?.(view);
        const undo = view.undo ?? own?.undo;
        const said = view.said ?? own?.said;
        if (said) this.#say(said, undefined, undo ? () => void this.change(undo) : undefined);
        this.#loadSoon(change.do.endsWith("folder"));
        await call("win_tell", { to: "main", message: { type: "SettingsChanged" } });
        return true;
      } catch (e) {
        this.#say(`Couldn't save settings: ${words(e)}`);
        return false;
      } finally {
        for (const url of urls) if (this.#turning.get(url) === turned) this.#turning.delete(url);
      }
    });
  }

  // ---------------------------------------------------------------- the databases

  readonly #isOn = (row: DatabaseRow): boolean => this.#turning.get(row.url)?.on ?? row.on;

  turn(row: DatabaseRow): void {
    const on = !this.#isOn(row);
    void this.change({ do: "turn", urls: [row.url], on }, null, () => ({
      said: `Switched ${on ? "on" : "off"} “${row.name}”`,
      undo: { do: "turn", urls: [row.url], on: !on },
    }));
  }

  /** A group's switch: every database of it that shows. Undo switches back only those it switched. */
  turnGroup(group: DatabaseGroup): void {
    const on = !group.rows.every(this.#isOn);
    const urls = group.rows.filter((r) => this.#isOn(r) !== on).map((r) => r.url);
    void this.change({ do: "turn", urls, on }, null, () => ({
      said: `Switched ${on ? "on" : "off"} ${urls.length} database${urls.length === 1 ? "" : "s"}`,
      undo: { do: "turn", urls, on: !on },
    }));
  }

  remove(row: DatabaseRow): void {
    void this.change({ do: "remove", url: row.url });
  }

  async add(url: string, near?: HTMLElement | null): Promise<boolean> {
    const added = await this.change({ do: "add", url }, near, () => ({ undo: { do: "remove", url } }));
    if (added) await this.readAdded();
    return added;
  }

  isFolded(key: string): boolean {
    return !this.narrowed && this.#folded.has(key);
  }

  fold(key: string): void {
    if (this.narrowed) return;
    const folded = new Set(this.#folded);
    if (!folded.delete(key)) folded.add(key);
    this.#folded = folded;
  }

  async website(url: string): Promise<void> {
    try {
      await call("open_url", { url });
    } catch (e) {
      this.#say(words(e));
    }
  }

  /** The addresses the table has, for the "✓ Added" of squig.link's list. */
  readAdded(): Promise<void> {
    return this.#next(async () => {
      const view = await call("sources_view", { search: "", show: "all" });
      this.added = new Set(view.groups.flatMap((g) => g.rows.map((r) => urlKey(r.url))));
    }).catch((e: unknown) => fault("Couldn't read the databases", e));
  }

  async readDirectory(): Promise<void> {
    void this.readAdded();
    if (this.offline || this.directory) return;
    this.directoryFailed = false;
    try {
      const { items } = await call("db_directory", {});
      if (items.length) this.directory = items;
      else this.directoryFailed = true;
    } catch {
      this.directoryFailed = true;
    }
  }

  // ---------------------------------------------------------------- the folders

  addFolder(folder: string, near?: HTMLElement | null): Promise<boolean> {
    return this.change({ do: "add_folder", folder }, near, (view) => {
      const path = view.folders.at(-1)?.path;
      return path ? { said: `Added “${lastName(path)}”`, undo: { do: "remove_folder", folder: path } } : null;
    });
  }

  removeFolder(folder: string): void {
    void this.change({ do: "remove_folder", folder });
  }

  // ---------------------------------------------------------------- the lists

  #loadSoon(folders: boolean): void {
    clearTimeout(this.#load?.timer);
    this.#load = {
      timer: setTimeout(() => this.#loadNow(), LOAD_AFTER_MS),
      folders: folders || !!this.#load?.folders,
    };
  }

  #loadNow(): void {
    if (!this.#load) return;
    clearTimeout(this.#load.timer);
    const { folders } = this.#load;
    this.#load = null;
    if (folders) this.scan(false);
    else this.refresh(false);
  }

  /** Update the lists (force), or the lists of the databases that are on now. */
  refresh(force: boolean): void {
    call("db_refresh", { force }).catch((e: unknown) => this.#say(words(e)));
  }

  scan(force: boolean): void {
    call("lib_scan", { force }).catch((e: unknown) => this.#say(words(e)));
  }

  async openDownloads(): Promise<void> {
    try {
      await call("eq_open_folder", { what: "downloads" });
    } catch (e) {
      this.#say(words(e));
    }
  }

  /** Closes the window; lists that a change waits to load start loading first. */
  async close(): Promise<void> {
    await this.#queue;
    this.#loadNow();
    call("win_close", {}).catch(() => {});
  }
}

export function lastName(folder: string): string {
  return folder.replace(/[\\/]+$/, "").split(/[\\/]/).at(-1) || folder;
}
