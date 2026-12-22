// Rust's side of History stood in for (rust\store\src\history.rs, rust\studio's listening.rs), for the tests and the
// pictures: made-up EQs. What the real one keeps is tested in Rust, and with the page in tests\e2e\history.test.mts.

import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import { cmdError, type Handlers } from "../../src/lib/api/mock";
import { FEATURES } from "../eq/fixture";
import { appState } from "../main/fixture";

export type Entry = Record<string, unknown>;

const filter = (freq: number, gain: number): EqFilter => ({ type: "PK", freq, gain, q: 1, enabled: true });
/** `n` filters, others for each `seed`. */
export const filters = (n: number, seed = 0): EqFilter[] =>
  Array.from({ length: n }, (_, i) => filter(100 * (i + 1), 1 + seed + i / 10));

/** The time of a day before today (seconds), at that time of the day. */
export function at(daysAgo: number, time: string): number {
  const [hours, minutes] = time.split(":").map(Number);
  const now = new Date();
  return new Date(now.getFullYear(), now.getMonth(), now.getDate() - daysAgo, hours, minutes).getTime() / 1000;
}

/** An entry as Rust gives it, the newest the highest `n`. */
export function entry(n: number, more: Entry = {}): Entry {
  const own = (more.filters as EqFilter[] | undefined) ?? filters(1, n);
  return {
    key: `look${n}`, base: `look${n}`, when: at(0, "00:00") + n * 60, device: "Look IEM", target: "Look target",
    target_file: "Look target.txt", meas_files: [], mode: "best_fit", label: "Best fit", saved: true, filters: own,
    n_filters: own.length, rms: 0.5, ear: null, preamp: -1, adjust: null, rig_convert: null, band: null, result: null,
    ...more,
  };
}

export class HistoryStand {
  entries: Entry[] = [entry(0), entry(1), entry(2)];
  device: string | null = "Look IEM";
  onlyDevice = false;
  shown = FEATURES;
  settings: Record<string, unknown> = { history: { keep: "saved", eqd_before: true }, eq_app: "apo" };
  /** EQs to compare, each device's. */
  listen: Record<string, Record<string, unknown>[]> = {};
  max = 12;
  told: Message[] = [];
  /** The commands that fail, with their words. */
  fails: Record<string, string> = {};
  /** What a command waits for (its name). */
  held = new Map<string, Promise<unknown>>();

  constructor(change: Partial<HistoryStand> = {}) {
    Object.assign(this, change);
  }

  handlers(): Handlers {
    const answer = async <T>(name: string, value: () => T): Promise<T> => {
      await this.held.get(name);
      if (this.fails[name]) throw cmdError("words", this.fails[name]);
      return value();
    };
    return {
      win_args: () => ({ device: this.device, only_device: this.onlyDevice }),
      app_state: () => appState({ features: { mode: "custom", on: [...this.shown], defaults: true, shown: [...this.shown] } }),
      eq_state: () => ({ settings: this.settings }) as never,
      eq_save_settings: (a) =>
        answer("eq_save_settings", () => {
          this.settings = a.settings as Record<string, unknown>;
          return { inputs: {} } as never;
        }),
      hist_list: () => answer("hist_list", () => ({ entries: this.entries })),
      hist_remove: (a) =>
        answer("hist_remove", () => {
          this.entries = a.all ? [] : this.entries.filter((e) => !a.names?.includes(e.key as string));
          return { entries: this.entries };
        }),
      hist_restore: (a) =>
        answer("hist_restore", () => {
          this.entries = [...this.entries, ...(a.entries ?? [])].sort((x, y) => Number(x.when) - Number(y.when));
          return { entries: this.entries };
        }),
      listen_list: (a) => ({ eqs: this.listen[a.device ?? ""] ?? [], max: this.max }) as never,
      eq_copy: () => answer("eq_copy", () => ({ apo: "", preamp: -1, history: null, history_error: null })) as never,
      win_tell: (a) =>
        answer("win_tell", () => {
          this.told.push(a.message);
          return null;
        }),
      win_close: null,
      help_hover: null,
    };
  }
}
