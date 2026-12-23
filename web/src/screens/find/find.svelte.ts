// Find's state (picker.py): what is asked of find_rows (the kind, the tab, the words, the filters, what the window
// shows of its own) and what a row's buttons do. Rust searches, filters, counts and words every row
// (rust\studio\src\find.rs); the page draws the answer and says what was done.
//
// One find_rows at a time, the newest ask last: a key pressed while Rust answers waits for no timer, and an answer
// that a newer search overtook is dropped.
//
// Make an EQ stands behind this window with its own copy of the settings: every change here goes to Rust first, then
// the main window is told (win_tell), and it reads the files in use again.

import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import { fault } from "../../lib/api/faults";
import type { FileRow } from "../../lib/api/types/FileRow.gen";
import type { Filters } from "../../lib/api/types/Filters.gen";
import type { FindAnswer } from "../../lib/api/types/FindAnswer.gen";
import type { FoundRow } from "../../lib/api/types/FoundRow.gen";
import type { InputsRigs } from "../../lib/api/types/InputsRigs.gen";
import type { JsonValue } from "../../lib/api/types/JsonValue.gen";
import type { Line } from "../../lib/api/types/Line.gen";
import type { ListOnly } from "../../lib/api/types/ListOnly.gen";
import type { Message } from "../../lib/api/types/Message.gen";
import type { SourceArgs } from "../../lib/api/types/SourceArgs.gen";
import type { Tab } from "../../lib/api/types/Tab.gen";
import { openWindow } from "../../lib/api/windows";
import { PREVIEWS } from "../../lib/graph/drawing";
import { tell } from "../../lib/ui";
import { deviceOf, excludedFor, stem } from "../eq/layout/files";
import { boxes } from "../main/boxes.svelte";
import { newestLast } from "../main/newest";
import { traceFromWebsite, type Asker } from "../wait/ask";

export type Kind = "target" | "measurement";
type FileChoice = Record<string, unknown>;

export const NO_FILTERS: Filters = { rig: "", form: "", site: "", sure: false, dl: false };
/** A refused download's words stay this long in the line (picker.py's website_refused). */
const REFUSED_MS = 20_000;

export const words = (e: unknown): string => studioError(e, "").words;
const excludedOf = (files: FileChoice): string[] => (files.excluded as string[] | undefined) ?? [];
const other = (kind: Kind): Kind => (kind === "target" ? "measurement" : "target");

/** What Delete asks about: these files, by the name the question says. */
export interface Doomed {
  kind: Kind;
  names: string[];
  label: string;
}

/** The row's source as files_use and eq_preview take it. */
export function bodyOf(row: FoundRow): SourceArgs {
  if (row.src !== "app") return { src: row.src, id: row.id ?? undefined };
  // (files_shown: a measurement in the app, a set of files; a target has none to show)
  return row.files_shown === null
    ? { src: "app", kind: "target", names: row.names }
    : { src: "app", kind: "measurement", names: row.names, name: row.name };
}

export class Finder {
  kind = $state<Kind>("measurement");
  words = $state("");
  tab = $state<Tab>("all");
  filters = $state.raw<Filters>(NO_FILTERS);
  anyKind = $state(false);
  answer = $state.raw<FindAnswer | null>(null);
  /** Why there is no list. */
  failed = $state("");
  /** The row chosen (a click, ↑ ↓), by its key. */
  chosen = $state<string | null>(null);
  /** The row whose Use is on its way, by its key. */
  busy = $state<string | null>(null);
  doomed = $state.raw<Doomed | null>(null);
  /** The features in sight (Settings › Features). */
  features = $state.raw<readonly string[]>([]);

  readonly lines = $derived<readonly Line[]>(this.answer?.lines ?? []);
  readonly rows = $derived(this.lines.flatMap((l) => (l.line === "row" ? [l.row] : [])));
  readonly chosenRow = $derived(this.rows.find((r) => r.key === this.chosen));
  /** The row whose Use Enter presses: the only one with the accent. */
  readonly main = $derived(this.chosenRow ?? this.rows[0]);

  /** The list was drawn for another search: it starts at its top. */
  onNewView: () => void = () => {};
  readonly #line: (words: string, ms?: number, undo?: () => void) => void;
  /** The line offers an Undo that puts the choice of files back as it was. */
  #undoShows = false;
  /** How many ticks there were: an Undo made before the last one would take that one back too. */
  #ticks = 0;
  readonly #asker: Asker;

  #expanded = new Set<string>();
  #previews: string[] = [];
  #loading = new Set<string>();
  #inputs: InputsRigs | null = null;
  #inputsRead: Promise<void> = Promise.resolve();
  #saveFilters: (filters: Filters) => void = () => {};
  #wanted = 0;
  #answered = 0;
  #asking: Promise<void> | null = null;
  #drawnFor = "";
  #changing: Promise<void> = Promise.resolve();
  #sourcesOpened = false;
  #ended = false;

  constructor(say: (words: string, ms?: number, undo?: () => void) => void) {
    this.#line = say;
    this.#asker = { from: "find", say: this.say };
  }

  /** The window's own line. */
  readonly say = (words: string, ms?: number, undo?: () => void): void => {
    this.#undoShows = !!undo;
    this.#line(words, ms, undo);
  };

  async start(): Promise<void> {
    try {
      const [args, app] = await Promise.all([call("win_args"), call("app_state", {})]);
      const asked = args as { kind?: Kind; previews?: string[] } | null;
      if (asked?.kind === "target") this.kind = "target";
      this.#previews = asked?.previews ?? [];
      this.features = app.features.shown;
      this.filters = { ...NO_FILTERS, ...(app.ui.picker as Partial<Record<Kind, Filters>>)[this.kind] };
    } catch (e) {
      this.failed = words(e);
      return;
    }
    const kind = this.kind;
    this.#saveFilters = newestLast(
      (filters) =>
        call("app_set_ui", { key: "picker", value: { [kind]: filters } as JsonValue }).catch((e: unknown) =>
          this.say(words(e)),
        ),
      this.filters,
    );
    this.#inputsRead = call("eq_state").then(
      ({ inputs }) => void (this.#inputs = inputs),
      (e: unknown) => fault("Couldn't read the files in use", e),
    );
    void this.ask();
    this.look();
  }

  end(): void {
    this.#ended = true;
  }

  /** The online lists and This PC's files looked at again (Rust skips what it did a moment ago); each says by an event
   * when its list moved. */
  look(): void {
    call("db_refresh", {}).catch((e: unknown) => fault("Couldn't load the online lists", e));
    call("lib_scan", {}).catch((e: unknown) => fault("Couldn't search This PC", e));
  }

  // ---------------------------------------------------------------- the list

  #view(): string {
    return JSON.stringify([this.kind, this.tab, this.words, this.filters, this.anyKind]);
  }

  /** The list for what the window asks now. Answers once that is drawn. */
  ask(): Promise<void> {
    this.#wanted++;
    return (this.#asking ??= this.#askAll());
  }

  async #askAll(): Promise<void> {
    while (this.#answered !== this.#wanted && !this.#ended) {
      const [mine, view] = [this.#wanted, this.#view()];
      let [answer, failed]: [FindAnswer | null, string] = [null, ""];
      try {
        answer = await call("find_rows", {
          kind: this.kind,
          tab: this.tab,
          words: this.words,
          filters: this.filters,
          any_kind: this.anyKind,
          expanded: [...this.#expanded],
          previews: this.#previews,
          busy: this.busy,
        });
      } catch (e) {
        failed = words(e);
      }
      if (this.#ended) return;
      if (view !== this.#view()) continue;
      this.#answered = mine;
      this.answer = answer;
      this.failed = failed;
      if (view === this.#drawnFor) continue;
      this.#drawnFor = view;
      this.chosen = null;
      this.onNewView();
    }
    // (here, not in a finally of the promise: an ask between the two would wait for nothing)
    this.#asking = null;
  }

  choose(key: string): void {
    this.chosen = key;
  }

  /** The focus went from the row `key` to the list: ↑ ↓ and Enter go on from that row. When it is gone, from the one
   * chosen, else from the row that stands in its place now (the `place`th). */
  goOnFrom(key: string, place: number): void {
    const { rows } = this;
    if (rows.some((r) => r.key === key)) this.chosen = key;
    else if (!this.chosenRow) this.chosen = rows[Math.max(0, Math.min(rows.length - 1, place))]?.key ?? null;
  }

  /** ↑ ↓: the next row, or the one before (headings, files and notes are passed by). */
  step(by: 1 | -1): void {
    const { rows } = this;
    if (!rows.length) return;
    const now = rows.findIndex((r) => r.key === this.chosen);
    this.chosen = rows[now < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, now + by))].key;
  }

  /** Enter in the search box or in the list: the row chosen, else the first, of the list for the words typed. */
  async useChosen(): Promise<void> {
    await this.#asking;
    if (this.main) await this.use(this.main);
  }

  setTab(tab: Tab): void {
    this.tab = tab;
    void this.ask();
  }

  setFilters(change: Partial<Filters>): void {
    this.filters = { ...this.filters, ...change };
    this.#saveFilters(this.filters);
    void this.ask();
  }

  toggleFiles(name: string): void {
    if (!this.#expanded.delete(name)) this.#expanded.add(name);
    void this.ask();
  }

  // ---------------------------------------------------------------- a row's buttons

  #tellMain(message: Message): Promise<unknown> {
    return call("win_tell", { to: "main", message });
  }

  /** The saved settings' files part changed, and saved. One change at a time: each starts from the one before. */
  #files(change: (files: FileChoice, inputs: InputsRigs) => FileChoice): Promise<void> {
    const done = this.#changing.then(async () => {
      const { settings, inputs } = await call("eq_state");
      const files = change((settings.files ?? {}) as FileChoice, inputs);
      this.#inputs = (await call("eq_save_settings", { settings: { ...settings, files } })).inputs;
    });
    this.#changing = done.catch(() => {});
    return done;
  }

  /** Is there a curve of your own on the graph (a target and a measurement in use)? */
  get #hasCurves(): boolean {
    const i = this.#inputs;
    return !!i && i.targets.includes(i.active_target) && i.measurements.some((m) => m.included);
  }

  async preview(row: FoundRow, at?: HTMLElement | null): Promise<void> {
    const { key } = row;
    if (this.#previews.includes(key)) {
      this.#previews = this.#previews.filter((k) => k !== key);
      this.#tellMain({ type: "PreviewRemove", key }).catch((e: unknown) => boxes.say(words(e), "Preview"));
      void this.ask();
      return;
    }
    await this.#inputsRead;
    if (!this.#hasCurves) {
      tell(at ?? null, "Select a target and measurement first to preview");
      return;
    }
    if (this.#loading.has(key)) return;
    this.#loading.add(key);
    try {
      const body = bodyOf(row);
      const answer = await call("eq_preview", body);
      if (this.#ended) return;
      if ("list_only" in answer) {
        // (its database refused the download: the lists' rows then have Trace, no Preview)
        this.say(answer.list_only.message, REFUSED_MS);
        void this.ask();
        return;
      }
      const { name, kind, vals } = answer;
      await this.#tellMain({ type: "PreviewAdd", key, name, kind, vals, body: body as JsonValue });
      // (Make an EQ keeps the newest ones: the oldest goes)
      this.#previews = [...this.#previews, key].slice(-PREVIEWS);
      this.say("Shown on the graph. Move this window to see it.");
      void this.ask();
    } catch (e) {
      boxes.say(words(e), "Preview");
    } finally {
      this.#loading.delete(key);
    }
  }

  async use(row: FoundRow, at?: HTMLElement | null): Promise<void> {
    if (this.busy !== null) return;
    if (row.mark?.mark === "trace") {
      await traceFromWebsite(this.#asker, row.id ?? "", this.kind, at);
      return;
    }
    this.busy = row.key;
    try {
      if (row.src === "app") await this.#useOwn(row);
      else {
        void this.ask(); // (its row says "Downloading…")
        const body: SourceArgs = { ...bodyOf(row), kind: this.kind };
        if (row.other) body.as = this.kind;
        const answer = await call("files_use", body);
        if ("list_only" in answer) {
          this.busy = null;
          await this.#refused(answer.list_only, at);
          return;
        }
        // (Rust tells the main window)
      }
      this.close();
    } catch (e) {
      this.busy = null;
      boxes.say(words(e), "Use");
      void this.ask();
    }
  }

  async #useOwn(row: FoundRow): Promise<void> {
    if (row.files_shown === null) {
      await this.#files((files) => ({ ...files, active_target: row.names[0] }));
      await this.#tellMain({ type: "UseTarget", answer: row.names[0] });
    } else {
      await this.#files((files, inputs) => ({ ...files, excluded: excludedFor(inputs, row.name) }));
      await this.#tellMain({ type: "UseDevice", answer: row.name });
    }
  }

  /** The website refused the download: said, and the same Use goes on with the trace from the website. */
  async #refused({ id, message }: ListOnly, at?: HTMLElement | null): Promise<void> {
    this.say(message, REFUSED_MS);
    void this.ask();
    await traceFromWebsite(this.#asker, id, this.kind, at);
  }

  /** A file of a measurement in or out of its average. One of another measurement ticked puts that one in use, as Use
   * does: two headphones are never averaged by a tick (the owner, 2026-12-22). */
  async tick(file: FileRow, on: boolean): Promise<void> {
    this.#ticked(file.name, on);
    const mine = ++this.#ticks;
    if (this.#undoShows) this.say("");
    const device = deviceOf(file.name);
    let [before, made, switched]: [string[], string[], boolean] = [[], [], false];
    try {
      await this.#files((files, inputs) => {
        before = excludedOf(files);
        const excluded = new Set(before);
        if (on) {
          switched = inputs.measurements.some((m) => m.included && deviceOf(m.name) !== device);
          for (const name of excludedFor(inputs, device)) excluded.add(name);
          excluded.delete(file.name);
        } else excluded.add(file.name);
        made = [...excluded].sort();
        return { ...files, excluded: made };
      });
      await this.#tellMain({ type: "FilesTicked", answer: null });
      const undo = mine === this.#ticks ? () => void this.#untick(made, before) : undefined;
      if (switched) this.say(`Measurement set to “${device}”`, undefined, undo);
    } catch (e) {
      this.#ticked(file.name, !on);
      this.say(`Couldn't apply selection: ${words(e)}`);
    }
    void this.ask();
  }

  /** Undo of a tick that put another measurement in use: only while its choice is still the one in use. */
  async #untick(made: string[], before: string[]): Promise<void> {
    try {
      let undone = false;
      await this.#files((files) => {
        undone = JSON.stringify(excludedOf(files)) === JSON.stringify(made);
        return undone ? { ...files, excluded: before } : files;
      });
      if (undone) await this.#tellMain({ type: "FilesTicked", answer: null });
    } catch (e) {
      this.say(`Couldn't apply selection: ${words(e)}`);
    }
    void this.ask();
  }

  /** (the box keeps what was pressed until Rust answers, and goes back when it refuses) */
  #ticked(name: string, included: boolean): void {
    if (!this.answer) return;
    const lines = this.answer.lines.map((l) =>
      l.line === "file" && l.file.name === name ? { ...l, file: { ...l.file, included } } : l,
    );
    this.answer = { ...this.answer, lines };
  }

  /** What a message adds when the target in use went (moved or deleted): Rust uses the first one left. */
  #targetNow(was: string | undefined, now: string): string {
    return was && now && now !== was ? `. The target is now “${stem(now)}”.` : "";
  }

  async move(kind: Kind, name: string): Promise<void> {
    const ticks = this.#ticks;
    try {
      const { settings, inputs } = await call("eq_state");
      const before = (settings.files ?? {}) as FileChoice;
      const moved = await call("files_move", { kind, name });
      this.#inputs = moved.inputs;
      await this.#tellMain({ type: "FileMoved", kind, name: moved.name, before: before as JsonValue, say: "" });
      const undo = ticks === this.#ticks ? () => void this.#moveBack(other(kind), moved.name, before) : undefined;
      // (a target by its name as the list shows it, a measurement's file by its file name)
      const said =
        kind === "target"
          ? `Moved “${stem(name)}” to Measurement${this.#targetNow(inputs.active_target, moved.inputs.active_target)}`
          : `Moved “${name}” to Target`;
      this.say(said, undefined, undo);
    } catch (e) {
      boxes.say(words(e), "Move");
    }
    void this.ask();
  }

  async #moveBack(kind: Kind, name: string, before: FileChoice): Promise<void> {
    try {
      const moved = await call("files_move", { kind, name });
      await this.#files((files) => ({ ...files, ...before }));
      await this.#tellMain({ type: "FileMoved", kind, name: moved.name, before: before as JsonValue, say: "" });
    } catch (e) {
      boxes.say(words(e), "Undo");
    }
    void this.ask();
  }

  async remove({ kind, names, label }: Doomed): Promise<void> {
    this.doomed = null;
    try {
      await this.#inputsRead;
      const was = this.#inputs?.active_target;
      const { inputs } = await call("files_remove", { kind, names });
      this.#inputs = inputs;
      await this.#tellMain({ type: "InputsChanged" });
      this.say(`Deleted “${label}”${this.#targetNow(was, inputs.active_target)}`);
    } catch (e) {
      boxes.say(words(e), "Delete");
    }
    void this.ask();
  }

  // ---------------------------------------------------------------- the window

  shows(feature: string): boolean {
    return this.features.includes(feature);
  }

  async openSources(): Promise<void> {
    try {
      this.#sourcesOpened = true;
      await openWindow("sources");
    } catch (e) {
      this.#sourcesOpened = false;
      this.say(words(e));
    }
  }

  /** The window takes input again: after Sources, the lists it changed are looked at again. */
  back(): void {
    if (!this.#sourcesOpened) return;
    this.#sourcesOpened = false;
    this.look();
    void this.ask();
  }

  async traceImage(): Promise<void> {
    try {
      await openWindow("tracer");
      this.close();
    } catch (e) {
      this.say(words(e));
    }
  }

  close(): void {
    call("win_close", {}).catch(() => {});
  }
}
