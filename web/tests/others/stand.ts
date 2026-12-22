// Rust's side of Other measurements stood in for (rust\compare, rust\studio's compare.rs), for the tests and the
// pictures: made-up measurements of one model. What the real one ranks is tested in Rust, and with the page in
// tests\e2e\compare.test.mts.

import type { CmpAnswer } from "../../src/lib/api/types/CmpAnswer.gen";
import type { CmpItem } from "../../src/lib/api/types/CmpItem.gen";
import type { CmpQuery } from "../../src/lib/api/types/CmpQuery.gen";
import type { FilesUsed } from "../../src/lib/api/types/FilesUsed.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import type { SearchArgs } from "../../src/lib/api/types/SearchArgs.gen";
import type { SourceArgs } from "../../src/lib/api/types/SourceArgs.gen";
import { cmdError, type Handlers } from "../../src/lib/api/mock";
import { appState } from "../main/fixture";

export const NOTE =
  "None of these was measured on the B&K 5128, the rig your target is made for, so every one will be off above about " +
  "2 kHz. A target made for the 711-type coupler would suit them better.";
export const RIGS = { "711": "711-type coupler (IEC 60318-4)", "5128": "B&K 5128", "43AG": "GRAS 43AG", "4128": "B&K 4128" };

const F = Array.from({ length: 240 }, (_, i) => Math.round(20 * 1000 ** (i / 239) * 100) / 100);
const curve = (up: number) =>
  F.map((hz) => Math.round((3 * Math.sin(Math.log(hz)) + 9 * Math.exp(-((Math.log2(hz / 2900) / 0.8) ** 2)) + up) * 100) / 100);

/** The `k`th measurement of a model: each 1.5 dB from the one before, on the B&K 5128. */
export function item(k: number, more: Partial<CmpItem> = {}): CmpItem {
  return {
    src: "db", id: `x${k}`, name: `Model ${k + 1}`, source: `Site ${k + 1}`, site: `Site ${k + 1}`, rig: "5128", sure: true,
    n_files: 2, channels: "LR", points: 480, dev: 0.5, bass: 0, score: 80 - 9 * k,
    reasons: [
      { sign: "+", words: "Same rig as your target" },
      { sign: "−", words: "Stops at 16 kHz" },
    ],
    also: [], peers: 1, variant: "", hash: `h${k}`, rig_name: "B&K 5128", vals: curve(1.5 * k), ...more,
  };
}
export const on711 = (k: number): CmpItem => item(k, { rig: "711", rig_name: RIGS["711"], sure: false, name: "Model on 711" });

export function answer(items: CmpItem[], more: Partial<CmpAnswer> = {}): CmpAnswer {
  return {
    query: "Model", target: "Diffuse field 5128.txt", target_rig: "5128", target_rig_name: "B&K 5128", how: "from its name",
    items, errors: [], note: "", f: F, links: [], ...more,
  };
}

export class OthersStand {
  query: CmpQuery = { query: "Model", target: "Diffuse field 5128.txt", target_rig: "5128", how: "from its name", rigs: RIGS };
  /** What a search answers. */
  found: (asked: SearchArgs) => CmpAnswer | null = () => answer([item(0), item(1)]);
  /** What a Use answers (words: a refusal). */
  refuses = "";
  listOnly: { id: string; message: string } | null = null;
  offline = false;
  lists = { loading: false, count: 1200 };
  told: Message[] = [];
  /** What a command waits for (its name). */
  held = new Map<string, Promise<unknown>>();

  constructor(change: Partial<OthersStand> = {}) {
    Object.assign(this, change);
  }

  #used(name: string, names: string[]): FilesUsed {
    if (this.refuses) throw cmdError("words", this.refuses);
    return { kind: "measurement", name, names, created: [], before: {}, settings: {}, inputs: {} as FilesUsed["inputs"] };
  }

  handlers(): Handlers {
    return {
      app_state: () => appState({ offline: this.offline }),
      cmp_query: () => this.query,
      cmp_search: async (a) => {
        await this.held.get("cmp_search");
        return this.found(a);
      },
      files_use: async (a: SourceArgs) => {
        await this.held.get("files_use");
        return this.listOnly ? { list_only: this.listOnly } : this.#used(a.id ?? "", ["a.txt", "b.txt"]);
      },
      cmp_average: async () => {
        await this.held.get("cmp_average");
        return this.#used("Model average", []);
      },
      db_status: () => ({ ...this.lists, sites: [], updated: null, changes: 1 }),
      db_refresh: () => ({ ...this.lists, sites: [], updated: null, changes: 1 }),
      wait_start: () => ({ then: "waits" }) as never,
      open_url: null,
      win_tell: (a) => {
        this.told.push(a.message);
        return null;
      },
      win_close: null,
      help_hover: null,
    };
  }
}
