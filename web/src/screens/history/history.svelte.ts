// History's state (history_window.py): the EQs that Rust keeps (rust\studio\src\history.rs), the newest first, which of
// them the window lists, and what a row's buttons do.
//
// Make an EQ stands behind this window: what changes here goes to Rust first, then the main window is told (win_tell).
// An EQ to compare it adds itself: it saves its list whole, and would write over one that this window saved.

import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import { fault } from "../../lib/api/faults";
import type { HistEntries } from "../../lib/api/types/HistEntries.gen";
import type { JsonValue } from "../../lib/api/types/JsonValue.gen";
import type { Message } from "../../lib/api/types/Message.gen";
import { tell } from "../../lib/ui";
import type { HistoryEntry } from "../eq/layout/history";
import { heard, twin, type Kept } from "../eq/listen/pins";
import { boxes } from "../main/boxes.svelte";
import { saving } from "../main/settings/saves";
import * as rows from "./rows";

export type Keep = "saved" | "all";
export const KEEPS: readonly { value: Keep; text: string }[] = [
  { value: "saved", text: "Saved or copied EQs" },
  { value: "all", text: "The result of every run, and the EQs that you save" },
];

/** The rows drawn at once, then those added at a time: a full History has 1,000. */
const FIRST_ROWS = 40;
const ROWS_AT_ONCE = 15;
/** How long the words about another IEM's EQ stay (ms). */
const OTHER_MS = 10_000;
/** How long an EQ sent to EQs to compare counts as in the list before it is read there (ms): after that, one that
 * isn't there was removed in the main window. */
const SENT_MS = 5_000;

const words = (e: unknown): string => studioError(e, "").words;

/** A line of the list: a day, or an EQ (`id`: its own, also when a file edited by hand has a key twice). */
export type Line = { id: string; heading: string } | { id: string; entry: HistoryEntry };
type Say = (words: string, ms?: number, undo?: () => void) => void;

export class History {
  /** Oldest first, as Rust keeps them. */
  entries = $state.raw<readonly HistoryEntry[]>([]);
  /** Read, or not to be read (`failed`: why). */
  ready = $state(false);
  failed = $state("");
  /** The measurement on the graph (null: none). */
  device = $state<string | null>(null);
  only = $state(false);
  typed = $state("");
  keep = $state<Keep>("saved");
  before = $state(true);
  /** Clear history asks. */
  asking = $state(false);
  /** The features in sight (Settings › Features). */
  features = $state.raw<readonly string[]>([]);
  #room = $state(FIRST_ROWS);

  readonly shown = $derived.by(() => {
    const mine = this.only && this.device !== null ? this.entries.filter((e) => e.device === this.device) : this.entries;
    return mine.filter((e) => rows.matches(e, this.typed)).reverse();
  });
  readonly lines = $derived.by((): Line[] => {
    let day = "";
    const ids = new Set<string>();
    return this.shown.slice(0, this.#room).flatMap((entry) => {
      let id = rows.keyOf(entry);
      while (ids.has(id)) id += "~";
      ids.add(id);
      const heading = rows.dayOfEntry(entry);
      if (heading === day) return [{ id, entry }];
      day = heading;
      return [{ id: `day:${id}`, heading }, { id, entry }];
    });
  });
  readonly empty = $derived.by((): string => {
    if (this.failed || !this.ready) return this.failed;
    if (!this.entries.length) return "No EQs yet. Saved or copied EQs appear here.";
    if (!this.only || this.device === null) return "No matching EQs. Try a different search.";
    return this.typed.trim()
      ? "No matching EQs. Try a different search or untick This measurement only."
      : "No EQs for this measurement. Untick This measurement only to see the others.";
  });

  readonly #say: Say;
  #last: Promise<unknown> = Promise.resolve();
  /** The filters sent to EQs to compare a moment ago: the main window may still be saving them. */
  #sent: { filters: Kept["filters"]; at: number }[] = [];
  #ended = false;
  #more: ReturnType<typeof setTimeout> | undefined;

  constructor(say: Say) {
    this.#say = say;
  }

  async start(): Promise<void> {
    try {
      const args = (await call("win_args")) as { device?: string | null; only_device?: boolean } | null;
      this.device = args?.device ?? null;
      this.only = this.device !== null && args?.only_device === true;
      const [{ entries }, { settings }, app] = await Promise.all([
        call("hist_list"),
        call("eq_state"),
        call("app_state", {}),
      ]);
      const own = settings.history as { keep?: unknown; eqd_before?: unknown } | undefined;
      this.keep = own?.keep === "all" ? "all" : "saved";
      this.before = own?.eqd_before !== false;
      this.features = app.features.shown;
      this.entries = entries;
    } catch (e) {
      this.failed = words(e);
    }
    this.ready = true;
    this.#drawMore();
  }

  end(): void {
    this.#ended = true;
    clearTimeout(this.#more);
  }

  /** The list for another search: from its first rows again. */
  searched(): void {
    this.#room = FIRST_ROWS;
    this.#drawMore();
  }

  #drawMore(): void {
    clearTimeout(this.#more);
    if (this.#ended || this.#room >= this.shown.length) return;
    this.#more = setTimeout(() => {
      this.#room += ROWS_AT_ONCE;
      this.#drawMore();
    });
  }

  /** One change at a time, in the order they were asked: each answer is the whole History. */
  #inTurn<T>(job: () => Promise<T>): Promise<T> {
    const done = this.#last.then(job);
    this.#last = done.catch(() => {});
    saving(this.#last);
    return done;
  }

  #tellMain(message: Message): Promise<unknown> {
    return call("win_tell", { to: "main", message });
  }

  // ---------------------------------------------------------------- what History keeps

  setKeep(keep: Keep): void {
    this.keep = keep;
    this.#set({ keep }, () => (this.keep = keep === "all" ? "saved" : "all"));
  }

  setBefore(before: boolean): void {
    this.before = before;
    this.#set({ eqd_before: before }, () => (this.before = !before));
  }

  #set(change: { keep?: Keep; eqd_before?: boolean }, back: () => void): void {
    this.#inTurn(async () => {
      const { settings } = await call("eq_state");
      const history = { ...(settings.history as object | undefined), ...change };
      await call("eq_save_settings", { settings: { ...settings, history } });
      await this.#tellMain({ type: "SettingsChanged" });
    }).catch((e: unknown) => {
      back();
      this.#say(`Couldn't save settings: ${words(e)}`);
    });
  }

  // ---------------------------------------------------------------- a row's buttons

  async show(entry: HistoryEntry): Promise<void> {
    try {
      await this.#tellMain({ type: "ShowHistoryEntry", entry: entry as JsonValue });
      await this.close();
    } catch (e) {
      boxes.say(words(e), "Show");
    }
  }

  async copy(entry: HistoryEntry): Promise<void> {
    try {
      const { settings } = await call("eq_state");
      const filters = rows.filtersOf(entry).filter((f) => f.enabled !== false);
      await call("eq_copy", { settings, filters, preamp: rows.preampOf(entry) });
      this.#say("Copied filters");
    } catch (e) {
      boxes.say(words(e), "Copy");
    }
  }

  /** Into the EQs to compare of the measurement on the graph; an EQ of another one goes in with a note saying so. */
  async keepToCompare(entry: HistoryEntry, at: HTMLElement | null): Promise<void> {
    const { device } = this;
    if (device === null) {
      tell(at, "Select a measurement first. Comparison lists are stored per IEM or headphone.");
      return;
    }
    const filters = heard(rows.filtersOf(entry));
    if (!filters.length) {
      tell(at, "This EQ has no filters to compare");
      return;
    }
    try {
      const { eqs, max } = await call("listen_list", { device });
      const saved = eqs as unknown as Kept[];
      this.#sent = this.#sent.filter((own) => performance.now() - own.at < SENT_MS && !twin(saved, own.filters));
      const coming = this.#sent.map((own) => ({ filters: own.filters }) as Kept);
      const list = [...saved, ...coming];
      if (twin(list, filters)) {
        this.#say("Already in EQs to compare");
        return;
      }
      if (list.length >= max) {
        tell(at, `EQs to compare is full (max ${max}). Remove one first.`);
        return;
      }
      this.#sent.push({ filters, at: performance.now() });
      await this.#tellMain({
        type: "KeepToCompare",
        device,
        name: rows.keptName(entry, device),
        note: rows.keptNote(entry, device),
        filters: filters as unknown as JsonValue,
        engine: rows.engineOf(entry),
      });
      const own = rows.deviceOf(entry);
      if (own === device) this.#say("Added to EQs to compare");
      else this.#say(`Added to EQs to compare. Built for ${own}, so it won't sound accurate on ${device}.`, OTHER_MS);
    } catch (e) {
      boxes.say(words(e), "EQs to compare");
    }
  }

  // ---------------------------------------------------------------- out of History, and back

  /** Rust's list after `change`, and Make an EQ told. Whether it was made: a refusal is said in a box titled `title`. */
  async #change(title: string, change: () => Promise<HistEntries>): Promise<boolean> {
    try {
      await this.#inTurn(async () => {
        this.entries = (await change()).entries;
        this.#drawMore();
        await this.#tellMain({ type: "HistoryChanged" }).catch((e: unknown) => fault("Couldn't tell Make an EQ", e));
      });
      return true;
    } catch (e) {
      boxes.say(words(e), title);
      return false;
    }
  }

  async remove(entry: HistoryEntry): Promise<void> {
    const removed = await this.#change("Remove from History", () => call("hist_remove", { names: [rows.keyOf(entry)] }));
    if (!removed) return;
    this.#say(`Removed “${rows.nameOf(entry)}” from History`, undefined, () => {
      void this.#change("Undo", () => call("hist_restore", { entries: [entry] }));
    });
  }

  async clear(): Promise<void> {
    this.asking = false;
    await this.#change("Clear history", () => call("hist_remove", { all: true }));
  }

  async close(): Promise<void> {
    await this.#last;
    call("win_close", {}).catch(() => {});
  }
}
