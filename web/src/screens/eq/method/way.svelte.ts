// EQ method (EQ-WAY, EQ-RUN, EQ-MAN): Automatic or Manual, a calculation from Calculate to its result, and an EQ made
// by hand from each source. The components draw it and move the focus.

import { open } from "@tauri-apps/plugin-dialog";
import { tick, untrack } from "svelte";
import { call } from "../../../lib/api";
import { fault } from "../../../lib/api/faults";
import { settled } from "../../../lib/forms";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { EqText } from "../../../lib/api/types/EqText.gen";
import type { JsonValue } from "../../../lib/api/types/JsonValue.gen";
import type { ProfileRow } from "../../../lib/api/types/ProfileRow.gen";
import { inView, tell } from "../../../lib/ui";
import { boxes } from "../../main/boxes.svelte";
import { editingOf } from "../filters/editing.svelte";
import { words, type MakeEq } from "../layout/eq.svelte";
import { deviceInUse } from "../layout/files";
import { listenOf } from "../listen/listen.svelte";
import { madeForOther } from "../result/words";
import { Auto } from "./auto.svelte";
import { Job, type End } from "./job.svelte";
import { modeName, runsOf, type Begun, type Runs } from "./runs.svelte";
import * as sources from "./sources";

export type Way = "auto" | "hand";

export const NO_FILES = "Add a target and at least one measurement first";
export const NOT_TICKED = "Select a measurement first";
export const NO_CURVES = "Couldn't calculate curves for these files. See the line below the EQ graph.";

/** Add filter's: a peak that changes nothing until you move it. */
const NEW_FILTER: EqFilter = { type: "PK", freq: 1000, gain: 0, q: 1, enabled: true };

interface Kept {
  seen: number;
  source: string;
  name: string;
  text: string;
  open: boolean;
}

const methods = new WeakMap<MakeEq, Method>();
/** The page's EQ method (none until its part is made). */
export const methodOf = (eq: MakeEq): Method | undefined => methods.get(eq);

export class Method {
  readonly eq: MakeEq;
  readonly runs: Runs;
  readonly auto: Auto;
  readonly job: Job;

  #way = $state<Way>("auto");
  /** Only Automatic while Manual is hidden (Settings › Features): your choice comes back with it. */
  readonly way = $derived.by<Way>(() => (this.eq.shows("manual") ? this.#way : "auto"));

  source = $state("empty");

  /** The way, Start from and the calculation as the page draws them: a step of the Guide's in place of yours. */
  readonly seen = $derived.by(() => {
    const { guided } = this.eq;
    const source = guided?.source ?? this.source;
    return { way: guided?.way ?? this.way, source, pasting: guided?.pasting ?? source === "paste", job: guided?.job ?? this.job };
  });
  profiles = $state.raw<readonly ProfileRow[]>([]);
  readonly sources = $derived(sources.sourceChoices(this.profiles));
  /** Pasted filters' two boxes. */
  name = $state("");
  text = $state("");
  settingsOpen = $state(false);
  /** The first box of Settings with a wrong text (Settings' own answer; none while Settings is hidden). */
  wrongBox: (() => Promise<{ box: HTMLElement; words: string } | null>) | null = null;

  /** The panel's tab changed since Calculate: the result doesn't bring its own to the front. */
  #moved = false;
  #starting = false;
  #profilesAsked = 0;
  /** The profile being read: the next one waits for it, so the last one chosen is the one shown. */
  #reading: Promise<void> = Promise.resolve();
  #off: () => void;

  constructor(eq: MakeEq) {
    this.eq = eq;
    methods.set(eq, this);
    this.runs = runsOf(eq);
    this.auto = new Auto(eq);
    const kept = untrack(() => eq.shell.kept("eq-method")) as Partial<Kept> | undefined;
    this.job = new Job(kept?.seen ?? 0, (end) => this.#ended(end));
    this.source = kept?.source ?? "empty";
    this.name = kept?.name ?? "";
    this.text = kept?.text ?? "";
    this.settingsOpen = kept?.open ?? false;
    this.#way = untrack(() => eq.shell.app.ui.make_way) === "hand" ? "hand" : "auto";
    const offs = [
      eq.shell.keep("eq-method", () => {
        const { source, name, text, settingsOpen } = this;
        return { seen: this.job.seen, source, name, text, open: settingsOpen } satisfies Kept as unknown as JsonValue;
      }),
      eq.shell.keep("eq-runs", () => this.runs.kept()),
    ];
    this.#off = () => offs.forEach((off) => off());
    editingOf(eq).beginManual = (source) => this.#begin({ filters: [], source });
    untrack(() => listenOf(eq)).card = () => {
      const { run, result, edited } = this.runs;
      return run && { n: run.n, mode: run.mode, edited, engine: result?.engine as string | undefined };
    };
    void this.job.resume().catch((e: unknown) => fault("Couldn't read the calculation", e));
  }

  end(): void {
    editingOf(this.eq).beginManual = null;
    listenOf(this.eq).card = null;
    this.#off();
    this.auto.end();
    this.job.end();
  }

  // ---------------------------------------------------------------- Automatic or Manual

  /** remember: a tab you click is the one shown at the next start; one that the app shows with what you did isn't. */
  setWay(way: Way, { remember = false } = {}): void {
    this.#way = way;
    if (way === "hand") {
      // (the time of the last calculation is about Calculate, which isn't here)
      this.notDone();
      void this.readProfiles();
    }
    if (!remember) return;
    call("app_set_ui", { key: "make_way", value: way }).catch((e: unknown) => this.eq.say(words(e)));
  }

  // ---------------------------------------------------------------- Calculate

  /** "Done in …" goes: what is chosen now isn't what was calculated. */
  notDone(): void {
    if (!this.job.running && this.job.line.startsWith("Done in ")) this.job.line = "";
  }

  /** Why there is nothing to calculate with, or "". */
  get missing(): string {
    const { curves, devices, inputs, note } = this.eq;
    if (curves) return "";
    if (!devices.length || !inputs.targets.length) return NO_FILES;
    if (!deviceInUse(devices)) return NOT_TICKED;
    return note ? NO_CURVES : NO_FILES;
  }

  /** Begins a calculation with exactly the settings now. With a wrong text in Settings, which isn't used, it shows you
   * that box instead: the EQ would be made with a value that you don't see. */
  async calculate(): Promise<void> {
    if (this.#starting || this.job.running) return;
    this.#starting = true;
    const { eq, auto } = this;
    try {
      // (what you typed just before is a setting once Rust has answered)
      await settled();
      const wrong = await this.wrongBox?.();
      if (wrong) return await this.#toBox(wrong.box, wrong.words);
      if (eq.setting("auto.enabled") === true) await auto.now();
      this.setWay("auto");
      // (Rust saves the settings of a calculation: an older save must not come after it)
      await eq.saved();
      this.#moved = false;
      await this.job.start({ mode: "best_fit", settings: eq.settings, analysis: auto.analysis });
    } catch (e) {
      boxes.say(words(e), "Calculate");
    } finally {
      this.#starting = false;
    }
  }

  async #toBox(box: HTMLElement, words: string): Promise<void> {
    this.settingsOpen = true;
    await tick();
    box.scrollIntoView?.({ block: "center" });
    box.focus({ preventScroll: true });
    this.eq.say(words, { anchor: box });
  }

  cancel(): void {
    this.job.cancel().catch((e: unknown) => this.eq.say(words(e)));
  }

  paneChanged(): void {
    this.#moved = true;
  }

  #ended(end: End): void {
    const { eq } = this;
    if (end.status === "error") {
      const log = eq.shell.log || "app.log";
      boxes.say(end.message || `Couldn't generate an EQ. Check ${log} for details.`, "Calculate");
    }
    if (end.status !== "done") return;
    const { run, shown } = this.runs.finished(end.result, this.way === "hand");
    // (another target or measurement chosen meanwhile)
    if (madeForOther(run, eq.curves?.name, eq.inputs.active_target)) this.notDone();
    if (!shown) {
      const words = `EQ #${run.n} is ready. Your manual EQ stays here: select #${run.n} in “EQs that you made”.`;
      eq.say(words, { ms: 10000 });
      return;
    }
    if (!this.#moved) eq.pane = "result";
    // (you are looking elsewhere: on another screen, or on Choose, to which you went back meanwhile)
    if (eq.shell.screen !== "eq" || eq.pane !== "result") eq.say(`EQ #${run.n} is ready in Your result.`, { ms: 10000 });
  }

  // ---------------------------------------------------------------- Manual

  async readProfiles(): Promise<void> {
    const mine = ++this.#profilesAsked;
    try {
      const profiles = await call("sw_profiles");
      if (mine !== this.#profilesAsked) return;
      this.profiles = profiles;
      if (!this.sources.some((s) => s.key === this.source)) this.source = "empty";
    } catch (e) {
      fault("Couldn't read the profiles", e);
    }
  }

  /** A source chosen in Start from. One that needs nothing more begins at once: a copy of the EQ shown, and a
   * profile. */
  choose(source: string, start: HTMLElement | undefined): void {
    this.source = source;
    const profile = sources.profileOf(source);
    if (source === "copy" && this.runs.result) this.#beginCopy();
    if (profile) void this.beginProfile(profile, start);
  }

  /** Start. False: the text of Pasted filters has to be put right first. */
  async start(start: HTMLElement | undefined): Promise<boolean> {
    const profile = sources.profileOf(this.source);
    if (profile) await this.beginProfile(profile, start);
    else if (this.source === sources.NO_PROFILE) tell(start ?? null, sources.NO_PROFILES);
    else if (this.source === "file") await this.#beginFile(start);
    else if (this.source === "paste") return this.#beginPasted(start);
    else if (this.source === "empty") this.#begin({ filters: [], source: "from scratch" });
    else if (this.runs.result) this.#beginCopy();
    else tell(start ?? null, sources.NO_EQ);
    return true;
  }

  /** Add filter: into the EQ made by hand that is shown, else into a new one. The panel stays where it is, for the
   * next one. */
  addFilter(): void {
    if (this.runs.run?.mode !== "manual") this.#begin({ filters: [], source: "from scratch" }, { stay: true });
    this.eq.edit([...(this.eq.shown?.filters ?? []), NEW_FILTER]);
  }

  /** A device's profile as an EQ made by hand (Profiles' Edit in Make an EQ too, which has no button here). */
  beginProfile(id: string, start?: HTMLElement): Promise<void> {
    this.#reading = this.#reading.then(() => this.#readProfile(id, start));
    return this.#reading;
  }

  async #readProfile(id: string, start?: HTMLElement): Promise<void> {
    try {
      await this.eq.saved();
      const profile = await call("eq_read_profile", { id, settings: this.eq.settings });
      if (profile) this.#beginRead(profile, { source: `from “${profile.name}”`, name: profile.name, profile: id }, start);
    } catch (e) {
      boxes.say(words(e), "Manual");
    }
  }

  #begin(begun: Begun, { stay = false } = {}): void {
    this.setWay("hand");
    this.runs.begin(begun);
    if (!stay) this.eq.pane = "result";
  }

  #beginCopy(): void {
    const { run } = this.runs;
    if (!run) return;
    const what = run.mode === "manual" ? "manual EQ" : `#${run.n} (${modeName(run.mode)})`;
    const filters = this.eq.shown?.filters ?? [];
    this.#begin({ filters, source: `copy of ${what}`, name: this.runs.ownName || run.source_name });
  }

  async #beginFile(start: HTMLElement | undefined): Promise<void> {
    const { home, output_dir } = this.eq.state;
    // (Saved EQs, once there is that folder: Windows' window takes a folder that isn't there for a file's name)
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
      const read = await call("eq_read_filters", { path, settings: this.eq.settings });
      const name = sources.fileName(path);
      this.#beginRead(read, { source: `from ${name}`, name: sources.baseName(name) }, start);
    } catch (e) {
      boxes.say(words(e), "Manual");
    }
  }

  async #beginPasted(start: HTMLElement | undefined): Promise<boolean> {
    if (!this.text.trim()) {
      tell(start ?? null, sources.PASTE_FIRST);
      return false;
    }
    try {
      const read = await call("eq_read_filters", { text: this.text, settings: this.eq.settings });
      const name = this.name.trim() || "Pasted EQ";
      if (!this.#beginRead(read, { source: "from pasted filters", name }, start)) return false;
    } catch (e) {
      boxes.say(words(e), "Manual");
      return false;
    }
    this.name = "";
    this.text = "";
    return true;
  }

  /** An EQ read from a file, a text or a profile. What it has that an EQ here can't is always said. */
  #beginRead(read: EqText, begun: Omit<Begun, "filters" | "leftOut"> & { name: string }, start?: HTMLElement): boolean {
    const left = read.left_out;
    if (!read.filters.length) {
      const why = sources.noFilters(read);
      if (start && inView(start)) tell(start, why);
      else this.eq.say(why);
      return false;
    }
    this.#begin({ ...begun, filters: read.filters, leftOut: left });
    if (left.length) boxes.say(sources.skipped(begun.name, left), "Manual");
    else this.eq.say(sources.loaded(begun.name, read.filters.length), { ms: 8000 });
    return true;
  }
}
