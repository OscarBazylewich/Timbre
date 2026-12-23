// Your EQs to compare (EW-L24 to L35): one list for each IEM or headphone, kept by Rust. Each change shows at once and
// is saved in its turn; one that Rust refuses is said, and the list is read back as it is kept.

import { open } from "@tauri-apps/plugin-dialog";
import { call } from "../../../lib/api";
import { fault } from "../../../lib/api/faults";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { ReadArgs } from "../../../lib/api/types/ReadArgs.gen";
import { tell } from "../../../lib/ui";
import { boxes } from "../../main/boxes.svelte";
import { saving } from "../../main/settings/saves";
import { words, type MakeEq } from "../layout/eq.svelte";
import { modeName } from "../method/runs.svelte";
import { whenUp } from "./mouse";
import {
  baseName,
  colourOf,
  countWords,
  fileName,
  graphNames,
  heard,
  newColour,
  newKey,
  recorded,
  skipped,
  twin,
  type Kept,
} from "./pins";

const BOX = "EQs to compare";
export const NO_DEVICE = "Select a measurement first. Comparison lists are stored per IEM or headphone.";
const ALREADY = "Already in EQs to compare";

/** The EQ on the card, as its version's button and its name in the list say it. */
export interface Card {
  /** "#3" (none: not known) */
  n?: number;
  /** its way (runs.svelte.ts, modeName) */
  mode?: string;
  edited: boolean;
  engine?: string;
}

export interface Adding {
  engine?: string;
  /** the button that asked, where a refusal's bubble points */
  at?: HTMLElement | null;
  /** says what the list has already, and that it was added: a window of its own says both itself */
  say?: (words: string) => void;
  /** the measurement in use when it was asked for, if that can have changed since */
  device?: string;
}

type Raw = Record<string, unknown>;
/** The list as Rust has it, each EQ with a key of its own: a file edited by hand may repeat one, or use the bar's.
 * Read again, each has the same key, by which the bar knows the version chosen. */
function asKept(eqs: Raw[]): Kept[] {
  const kept = eqs as unknown as Kept[];
  const theirs = new Set(kept.map((p) => p.key));
  const used = new Set(["off", "sel"]);
  return kept.map((p) => {
    let { key } = p;
    for (let n = 2; used.has(key) || (key !== p.key && theirs.has(key)); n++) key = `${p.key}~${n}`;
    used.add(key);
    return key === p.key ? p : { ...p, key };
  });
}

export class Compared {
  readonly eq: MakeEq;
  readonly #card: () => Card | null;
  /** The list as it shows. */
  list = $state.raw<readonly Kept[]>([]);
  /** The list as it is: with a name typed that shows only when the mouse button is up. */
  #now: readonly Kept[] = [];
  /** The IEM or headphone whose list it is (null: none yet). */
  device = $state<string | null>(null);
  /** The most EQs a list holds, as Rust gave it. */
  max = 12;
  readonly names = $derived(graphNames(this.list));

  get #full(): string {
    return `EQs to compare is full (max ${this.max}). Remove one first.`;
  }

  #wanted: string | null = null;
  #last: Promise<unknown> = Promise.resolve();
  #changes = 0;

  constructor(eq: MakeEq, card: () => Card | null) {
    this.eq = eq;
    this.#card = card;
  }

  // ---------------------------------------------------------------- the list, read and kept

  /** One question to Rust at a time, in the order they were asked. */
  #inTurn<T>(job: () => Promise<T>): Promise<T> {
    const next = this.#last.then(job);
    this.#last = next.catch(() => {});
    return next;
  }

  /** When every list asked for and every save is over. */
  async idle(): Promise<void> {
    for (let last; last !== this.#last; ) await (last = this.#last);
  }

  /** The list of the measurement shown. */
  load(device: string): void {
    if (device === this.#wanted) return;
    this.#wanted = device;
    this.#again(device);
  }

  /** A device's list was saved: read again when it is the one wanted now. */
  changed(device: string): void {
    if (device === this.#wanted) this.#again(device);
  }

  #again(device: string): void {
    // (counted now: a change made while this read waits for its turn is newer than what it reads)
    const changes = this.#changes;
    void this.#inTurn(() => this.#read(device, false, changes)).catch((e: unknown) => fault("Couldn't read the EQs to compare", e));
  }

  async #read(device: string, refused = false, changes = this.#changes): Promise<void> {
    let answer: { eqs: Raw[]; max: number } | null = null;
    try {
      answer = await call("listen_list", { device });
    } finally {
      // (a change made meanwhile waits for its save, which gives the list as it then is)
      const newer = changes !== this.#changes && device === this.device && !refused;
      if (device === this.#wanted && !newer) {
        this.device = device;
        this.list = this.#now = asKept(answer?.eqs ?? []);
        this.max = answer?.max ?? this.max;
      }
    }
  }

  #showWhenUp(): void {
    whenUp(() => (this.list = this.#now));
  }

  /** The list as it now is, shown at once (`later`: when the mouse button is up). Whether it was saved. */
  #keep(next: readonly Kept[], later = false): Promise<boolean> {
    const { device } = this;
    if (device === null) return Promise.resolve(false);
    this.#now = next;
    if (later) this.#showWhenUp();
    else this.list = next;
    const change = ++this.#changes;
    const saved = this.#inTurn(async () => {
      try {
        const { eqs } = await call("listen_save", { device, eqs: next as unknown as Raw[] });
        if (change === this.#changes && device === this.device) {
          this.#now = asKept(eqs);
          this.#showWhenUp();
        }
        return true;
      } catch (e) {
        boxes.say(words(e), BOX);
        await this.#read(device, true);
        return false;
      }
    });
    saving(saved);
    return saved;
  }

  /** The list of another measurement than the one shown, read and saved in one turn, so that no other change comes
   * between. Whether it was saved. */
  #keepOther(device: string, change: (list: Kept[]) => Kept[] | null): Promise<boolean> {
    const saved = this.#inTurn(async () => {
      try {
        const next = change(asKept((await call("listen_list", { device })).eqs));
        if (next) await call("listen_save", { device, eqs: next as unknown as Raw[] });
        return next !== null;
      } catch (e) {
        boxes.say(words(e), BOX);
        return false;
      }
    });
    saving(saved);
    // (shown again meanwhile: read as it then is)
    return saved.finally(() => this.changed(device));
  }

  #change(key: string, part: Partial<Kept>, later = false): Promise<boolean> {
    return this.#keep(
      this.#now.map((p) => (p.key === key ? { ...p, ...part } : p)),
      later,
    );
  }

  show(key: string, shown: boolean): void {
    void this.#change(key, { shown });
  }

  /** A name typed, recorded at once: the EQ's name then (an empty one: its name stays). */
  rename(key: string, text: string): string {
    const was = this.#now.find((p) => p.key === key)?.name ?? "";
    const name = recorded(text) || was;
    if (name !== was) void this.#change(key, { name }, true);
    return name;
  }

  // ---------------------------------------------------------------- off the list, and back

  async remove(key: string): Promise<void> {
    const { device } = this;
    const place = this.#now.findIndex((p) => p.key === key);
    const gone = this.#now[place];
    if (!gone || device === null) return;
    if (!(await this.#keep(this.#now.filter((p) => p !== gone)))) return;
    this.eq.say(`Removed “${gone.name}” from EQs to compare`, { undo: () => void this.#putBack(device, gone, place) });
  }

  /** The ✕ of a name over the graph. */
  removeNamed(name: string): void {
    const p = this.list[this.names.indexOf(name)];
    if (p) void this.remove(p.key);
  }

  /** Undo of ✕: back as it was (its key, its colour, its Graph) and in its place in the list it came from, also after
   * another IEM was chosen. */
  async #putBack(device: string, gone: Kept, place: number): Promise<void> {
    await this.#last;
    /** The list with it again; null: refused, and said why (in the place of Undo's message: it has no button). */
    const back = (list: readonly Kept[]): Kept[] | null => {
      const why = twin(list, gone.filters) ? ALREADY : list.length >= this.max ? this.#full : "";
      if (why) this.eq.say(why);
      return why ? null : list.toSpliced(place, 0, gone);
    };
    const here = device === this.device;
    const next = here ? back(this.#now) : null;
    if (!(await (here ? next && this.#keep(next) : this.#keepOther(device, back)))) return;
    this.eq.say(`Restored “${gone.name}” to EQs to compare for ${device}`, { ms: 6000 });
  }

  // ---------------------------------------------------------------- an EQ into the list

  /** An EQ into this IEM's list. Whether it was added: no filter on, there already or a full list is refused. */
  async add(
    name: string,
    filters: readonly Partial<EqFilter>[],
    note = "",
    { engine, at = null, say, device: asked }: Adding = {},
  ): Promise<boolean> {
    await this.#last; // (the list of the measurement shown is in by then)
    const refused = (why: string) => {
      tell(at, why);
      return false;
    };
    if (this.device === null) return refused(NO_DEVICE);
    const device = asked ?? this.device;
    const own = heard(filters);
    if (!own.length) return refused("This EQ has no filters to compare");
    /** The list with the EQ in it; null: refused, and said why. */
    const joined = (list: readonly Kept[]): Kept[] | null => {
      if (twin(list, own)) {
        (say ?? ((said: string) => this.eq.say(said)))(ALREADY);
        return null;
      }
      if (list.length >= this.max) {
        refused(this.#full);
        return null;
      }
      const added: Kept = {
        key: newKey(),
        name: recorded(name),
        filters: own,
        note,
        shown: true,
        color: newColour(list),
        ...(engine === "graphic" && { engine }),
      };
      return [...list, added];
    };
    const here = device === this.device;
    const next = here ? joined(this.#now) : null;
    if (!(await (here ? next && this.#keep(next) : this.#keepOther(device, joined)))) return false;
    if (!say) this.eq.say(`Added “${name}” to EQs to compare for ${device}`);
    return true;
  }

  /** The EQ shown, as it is edited now (Your result's Keep to compare too). */
  async addSelected(at?: HTMLElement | null): Promise<void> {
    const { shown, curves, settings } = this.eq;
    const card = this.#card();
    if (!shown || !card) {
      const first = this.eq.shows("manual") ? "Calculate an EQ or create a manual EQ first." : "Calculate an EQ first.";
      tell(at ?? null, `No EQ to add. ${first}`);
      return;
    }
    if (!curves) {
      tell(at ?? null, NO_DEVICE);
      return;
    }
    const own = shown.filters.filter((f) => f.enabled !== false);
    const what = `${card.n === undefined ? "" : `#${card.n}: `}${card.mode ? modeName(card.mode) : "EQ"}`;
    const name = `${what}, ${countWords(own.length, card.engine)}${card.edited ? " (edited)" : ""}`;
    // (worked out for these filters: the card's own error can still be the one before the last edit)
    const rms = await call("eq_numbers", { filters: own, preamp: shown.preamp, settings }).then(
      (n) => n.rms,
      (e: unknown) => {
        fault("Couldn't work out the EQ's error", e);
        return null;
      },
    );
    const note = rms === null ? "" : `error ${rms.toFixed(2)} dB`;
    await this.add(name, own, note, { engine: card.engine, at, device: curves.name });
  }

  async addFile(at?: HTMLElement): Promise<void> {
    const { home, output_dir } = this.eq.state;
    // (Saved EQs once there is that folder: Windows' window takes one that isn't there for a file's name)
    const folder = this.eq.shell.app.import_folder === output_dir ? output_dir : home;
    try {
      const path = await open({
        title: "An EQ file",
        defaultPath: folder || undefined,
        filters: [
          { name: "EQ files", extensions: ["txt", "peace", "cfg", "csv"] },
          { name: "All files", extensions: ["*"] },
        ],
      });
      if (!path) return;
      const file = fileName(path);
      await this.#addRead({ path, listen: true }, baseName(file), `from ${file}`, at);
    } catch (e) {
      boxes.say(words(e), BOX);
    }
  }

  addPasted(name: string, text: string, at?: HTMLElement): Promise<void> {
    return this.#addRead({ text }, name.trim() || "Pasted EQ", "pasted", at);
  }

  async #addRead(from: ReadArgs, name: string, note: string, at?: HTMLElement): Promise<void> {
    try {
      const { filters, left_out } = await call("eq_read_filters", { ...from, settings: this.eq.settings });
      if (!filters.length) {
        tell(at ?? null, left_out.length ? `Unsupported items: ${left_out.join(" · ")}` : "No filters found in this text");
        return;
      }
      const added = await this.add(name, filters, note, { at });
      if (added && left_out.length) boxes.say(skipped(name, left_out), BOX);
    } catch (e) {
      boxes.say(words(e), BOX);
    }
  }

  // ---------------------------------------------------------------- their curves on the graph

  /** What each EQ's filters do, by its filters, for the frequencies and the sample rate of `#for`. */
  #gains = new Map<string, readonly number[]>();
  #for = "";
  #drawing = 0;

  /** The ticked EQs on the graph: at once when their curves are known, else when Rust has worked them out. */
  async draw(): Promise<void> {
    const mine = ++this.#drawing;
    const { eq, list, names } = this;
    const { curves } = eq;
    if (!curves || curves.name !== this.device) {
      if (eq.pins.length) eq.pins = [];
      return;
    }
    const { f } = curves;
    const now = [f.length, f[0], f.at(-1), eq.setting("site.sample_rate")].join(" ");
    if (now !== this.#for) this.#gains.clear();
    this.#for = now;
    const keyOf = (p: Kept) => JSON.stringify(p.filters);
    const missing = list.filter((p) => p.shown && !this.#gains.has(keyOf(p)));
    if (missing.length) {
      try {
        const settings = eq.settings;
        const found = await Promise.all(
          missing.map((p) => call("eq_numbers", { filters: [...p.filters], settings }).then((n) => [keyOf(p), n.eq] as const)),
        );
        if (now !== this.#for) return;
        for (const [key, gain] of found) this.#gains.set(key, gain);
      } catch (e) {
        fault("Couldn't draw the EQs to compare", e);
      }
      if (mine !== this.#drawing) return;
    }
    eq.pins = list.map((p, i) => ({
      name: names[i],
      gain: this.#gains.get(keyOf(p)) ?? [],
      colour: colourOf(p),
      shown: p.shown,
    }));
  }
}
