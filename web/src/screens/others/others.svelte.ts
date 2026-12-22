// Other measurements' state (compare_window.py): the model and the target's rig that are searched for, the answer, the
// ticks of its averages, and Use. Rust searches, downloads and ranks (rust\studio\src\compare.rs), and stops when the
// window closes.
//
// One search at a time: another asked for meanwhile (a rig chosen) runs after it. While the online lists load, Rust
// answers LISTS_NOT_READY, and the search is asked again.

import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import { on } from "../../lib/api/events";
import { fault } from "../../lib/api/faults";
import type { CmpAnswer } from "../../lib/api/types/CmpAnswer.gen";
import type { CmpItem } from "../../lib/api/types/CmpItem.gen";
import type { CmpLink } from "../../lib/api/types/CmpLink.gen";
import type { CmpQuery } from "../../lib/api/types/CmpQuery.gen";
import type { FilesUsed } from "../../lib/api/types/FilesUsed.gen";
import type { JsonValue } from "../../lib/api/types/JsonValue.gen";
import type { ListOnly } from "../../lib/api/types/ListOnly.gen";
import { stem } from "../eq/layout/files";
import { boxes } from "../main/boxes.svelte";
import { traceFromWebsite, type Asker } from "../wait/ask";
import { averagesOf, type Average } from "./ranked";

export const LISTS_NOT_READY = "Online database lists are unavailable. Try again in a few seconds.";
const AGAIN_MS = 800;
/** A refused download's words stay this long in the line, as in Find. */
const REFUSED_MS = 20_000;

const words = (e: unknown): string => studioError(e, "").words;

export class Others {
  typed = $state("");
  /** The target's rig chosen: "" Automatic, "none", or a rig's key. */
  rig = $state("");
  rigs = $state.raw<{ value: string; text: string }[]>([{ value: "", text: "Automatic: not known" }]);
  target = $state("");
  status = $state("");
  searching = $state(false);
  answer = $state.raw<CmpAnswer | null>(null);
  averages = $state.raw<readonly Average[]>([]);
  /** Each average's ticked measurements, by its rig. */
  ticked = $state.raw<Readonly<Record<string, readonly string[]>>>({});
  /** What is on its way into the app: a measurement's hash, or an average's rig. */
  using = $state<string | null>(null);

  /** The model's box needs words. */
  onNoModel: () => void = () => {};
  readonly #say: (words: string, ms?: number) => void;
  readonly #asker: Asker;
  #offline = false;
  #again: boolean | null = null;
  #retry: ReturnType<typeof setTimeout> | undefined;
  #ended = false;
  #offs: (() => void)[] = [];

  constructor(say: (words: string, ms?: number) => void) {
    this.#say = say;
    this.#asker = { from: "others", say };
  }

  async start(): Promise<void> {
    this.#offs.push(on("offline", ({ offline }) => void (this.#offline = offline)));
    this.#loadLists().catch((e: unknown) => fault("Couldn't load the online lists", e));
    let asked: CmpQuery;
    try {
      const [query, app] = await Promise.all([call("cmp_query", {}), call("app_state", {})]);
      asked = query;
      this.#offline = app.offline;
    } catch (e) {
      this.status = words(e);
      return;
    }
    if (this.#ended) return;
    const { target_rig, rigs, how, target, query } = asked;
    const automatic = target_rig ? `${rigs[target_rig] ?? target_rig} (${how})` : "not known";
    this.rigs = [
      { value: "", text: `Automatic: ${automatic}` },
      { value: "none", text: "Not known / ignore the rig" },
      ...Object.entries(rigs).map(([value, text]) => ({ value, text })),
    ];
    this.target = target ? stem(target) : "No target selected";
    // (what was typed while it opened stays)
    this.typed ||= query;
    if (this.typed.trim()) await this.search(true);
  }

  end(): void {
    this.#ended = true;
    clearTimeout(this.#retry);
    for (const off of this.#offs) off();
  }

  /** The online lists, from this PC's copy, when nothing has loaded them yet. */
  async #loadLists(): Promise<void> {
    const { count, loading } = await call("db_status");
    if (!count && !loading) await call("db_refresh", {});
  }

  setRig(rig: string): void {
    this.rig = rig;
    if (this.answer || this.searching) void this.search();
  }

  /** `auto`: the window's own first search, which may go on with a fuller name of the model. */
  async search(auto = false): Promise<void> {
    if (this.searching) {
      this.#again = auto;
      return;
    }
    clearTimeout(this.#retry);
    const query = this.typed.trim();
    if (!query) {
      this.onNoModel();
      return;
    }
    this.searching = true;
    this.status = `Searching for “${query}”${this.#offline ? " locally (offline)" : " and downloading measurements"}…`;
    let failed = "";
    try {
      const answer = await call("cmp_search", { query, rig: this.rig, auto });
      if (this.#ended) return;
      this.status = "";
      if (answer) this.#take(answer, query);
    } catch (e) {
      if (this.#ended) return;
      failed = words(e);
    }
    this.searching = false;
    const again = this.#again;
    this.#again = null;
    if (failed === LISTS_NOT_READY) {
      this.status = "Loading online database index…";
      this.#retry = setTimeout(() => void this.search(again ?? auto), AGAIN_MS);
      return;
    }
    if (failed) this.status = failed;
    if (again !== null) await this.search(again);
  }

  #take(answer: CmpAnswer, asked: string): void {
    this.answer = answer;
    this.averages = averagesOf(answer);
    this.ticked = Object.fromEntries(this.averages.map((a) => [a.rig, a.ticked]));
    // (words typed while it searched stay)
    if (this.typed.trim() === asked) this.typed = answer.query || asked;
  }

  /** An average's measurements that are ticked, in their order. */
  tickedOf({ rig, items }: Average): CmpItem[] {
    const ticked = this.ticked[rig] ?? [];
    return items.filter((c) => ticked.includes(c.hash));
  }

  tick(rig: string, hash: string, on: boolean): void {
    const now = (this.ticked[rig] ?? []).filter((h) => h !== hash);
    this.ticked = { ...this.ticked, [rig]: on ? [...now, hash] : now };
  }

  // ---------------------------------------------------------------- into the app, and in use

  async use(c: CmpItem, at: HTMLElement | null): Promise<void> {
    await this.#using(c.hash, "Use", async () => {
      const used = await call("files_use", { src: c.src, id: c.id, kind: "measurement" });
      if (!("list_only" in used)) return used;
      await this.#refused(used.list_only, at);
      return null;
    });
  }

  async useAverage(a: Average): Promise<void> {
    const keys = this.tickedOf(a).map((c) => c.hash);
    await this.#using(a.rig, "Use the average", () =>
      call("cmp_average", { keys, name: this.answer?.query ?? "" }),
    );
  }

  /** One Use at a time; done, Make an EQ shows it and the window closes. */
  async #using(what: string, title: string, use: () => Promise<FilesUsed | null>): Promise<void> {
    if (this.using !== null) return;
    this.using = what;
    try {
      const used = await use();
      if (used) {
        const answer = used as unknown as JsonValue;
        await call("win_tell", { to: "main", message: { type: "FileUsed", answer, say: "" } });
        this.close();
        return;
      }
    } catch (e) {
      boxes.say(words(e), title);
    }
    this.using = null;
  }

  /** The website refused the download: said, and the same Use goes on with the trace from the website. */
  async #refused({ id, message }: ListOnly, at: HTMLElement | null): Promise<void> {
    this.#say(message, REFUSED_MS);
    await traceFromWebsite(this.#asker, id, "measurement", at);
  }

  /** An entry that the app can't download: its page in your browser, and the wait for a picture of its graph. */
  async openLink({ id, link }: CmpLink, at: HTMLElement | null): Promise<void> {
    if (id) {
      await traceFromWebsite(this.#asker, id, undefined, at);
      return;
    }
    if (link) await call("open_url", { url: link }).catch((e: unknown) => this.#say(words(e)));
  }

  close(): void {
    call("win_close", {}).catch(() => {});
  }
}
