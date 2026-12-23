// Your result (EQ-RES, EQ-SAVE, EQ-USE, EQ-LIVE, EQ-HIST-03 to 08): the EQ shown, its name, and what its buttons do.
// Result.svelte draws it. The EQs made in this session are method\runs.svelte.ts's; the writes into a profile are Rust's
// (rust\studio\src\live.rs): here is only what Undo changes puts back on the page.

import { untrack } from "svelte";
import { call, on } from "../../../lib/api";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { HistAdded } from "../../../lib/api/types/HistAdded.gen";
import type { JsonValue } from "../../../lib/api/types/JsonValue.gen";
import type { LiveWrite } from "../../../lib/api/types/LiveWrite.gen";
import type { Message } from "../../../lib/api/types/Message.gen";
import type { Numbers } from "../../../lib/api/types/Numbers.gen";
import { settled } from "../../../lib/forms";
import { tell, type MenuItem } from "../../../lib/ui";
import { boxes } from "../../main/boxes.svelte";
import { saving } from "../../main/settings/saves";
import { editingOf } from "../filters/editing.svelte";
import { words, type MakeEq } from "../layout/eq.svelte";
import { deviceOf } from "../layout/files";
import type { HistoryEntry } from "../layout/history";
import { filesOf, withValue } from "../layout/settings";
import { listenOf } from "../listen/listen.svelte";
import { filtersKey, runsOf, type Result, type Run, type Runs } from "../method/runs.svelte";
import { FORMAT_NAMES } from "../method/words";
import { entryOf, usable } from "./entry";
import { menuItems, menuWidth } from "./use-menu";
import * as w from "./words";

/** An EQ as it is on the page at a click: what is saved, copied or used is this one, whatever is edited meanwhile. */
interface Shot {
  id: string;
  look: w.Look;
  filters: readonly EqFilter[];
  preamp?: number;
  name: string;
}

/** The changes that Rust wrote into a profile for an EQ shown, and the filters it had before them. */
interface Live {
  id: string;
  pid: string | null;
  start: readonly EqFilter[];
}

interface Kept {
  session: string;
  name: string;
  live: Live | null;
  applied: { id: string; pid: string } | null;
  calm: readonly EqFilter[];
  /** the measurement that the EQ shown followed last */
  device: string | null;
}

const isOn = (f: EqFilter): boolean => f.enabled !== false;
/** An EQ's name without its showing's number (runs.svelte.ts). */
const eqOf = (id: string): string => id.split("#")[0];
/** The profile that an EQ by hand began from ("profile:<its id>:<n>"). */
const profileOf = (id: string): string | null => (id.startsWith("profile:") ? id.split(":")[1] : null);

export class YourResult {
  readonly eq: MakeEq;
  readonly runs: Runs;

  /** What the card is about, or null with no EQ shown. */
  readonly look = $derived.by((): w.Look | null => {
    const { runs, eq } = this;
    const { run, result } = runs;
    if (!run || !result || !eq.shown) return null;
    // (an EQ made by hand has the filters it has now)
    const now = run.mode === "manual" ? { ...result, n_filters: eq.shown.filters.filter(isOn).length } : result;
    return { run, result: now, edited: runs.edited, layouts: eq.state.layouts };
  });
  /** What the calculated EQ shown was made for that isn't what is in use now: "measurement", "target", or "". */
  readonly other = $derived.by(() =>
    this.look && this.look.run.mode !== "manual"
      ? w.madeForOther(this.look.run, this.eq.curves?.name, this.eq.inputs.active_target)
      : "",
  );
  readonly auto = $derived.by(() =>
    this.look ? w.autoName(this.look, this.eq.shown?.filters.filter(isOn).length ?? 0) : "",
  );
  /** What the card draws: an EQ of the Guide's in place of yours. The buttons go on with `look`. */
  readonly seen = $derived.by((): w.Look | null => {
    const { runs, eq } = this;
    if (!eq.guided?.eq) return this.look;
    const { run, result } = eq.guided.run ?? runs;
    if (!run || !result) return null;
    const { filters } = eq.guided.eq.shown;
    const now = run.mode === "manual" ? { ...result, n_filters: filters.filter(isOn).length } : result;
    const orig = eq.guided.run ? result.filters : runs.orig;
    return { run, result: now, edited: filtersKey(filters) !== filtersKey(orig), layouts: eq.state.layouts };
  });
  /** File name emptied: it stays empty while you are in it, then the app's own name is back. */
  #emptied = $state(false);
  readonly name = $derived.by(() => this.runs.ownName || (this.#emptied ? "" : this.auto));
  readonly seenName = $derived.by(() => {
    const { eq, runs, seen } = this;
    if (!eq.guided?.eq || !seen) return this.name;
    const own = eq.guided.run ? "" : runs.ownName;
    return own || w.autoName(seen, eq.guided.eq.shown.filters.filter(isOn).length);
  });

  /** Save filters asks before it writes over files of these names. */
  question = $state.raw<{ names: readonly string[]; answer: (replace: boolean) => void } | null>(null);
  menu = $state.raw<MenuItem[] | null>(null);
  live = $state.raw<Live | null>(null);

  #session: string;
  #applied: Kept["applied"] = null;
  /** The filters the EQ shown had when it was shown or applied: what its next live edit is a change of. */
  #calm: readonly EqFilter[] = [];
  #device: string | null;
  #busy = new Set<string>();
  /** The EQs of History asked to be shown: the newest wins. */
  #shows = 0;
  /** An EQ of History brings its own measurement: the EQ shown doesn't follow that one. */
  #showing = 0;
  #offs: (() => void)[];

  constructor(eq: MakeEq) {
    this.eq = eq;
    this.runs = runsOf(eq);
    const kept = untrack(() => eq.shell.kept("eq-result")) as unknown as Kept | undefined;
    this.#session = kept?.session ?? Math.floor(Date.now() / 1000).toString(16);
    if (kept?.name) this.runs.ownName = kept.name;
    this.live = kept?.live ?? null;
    this.#applied = kept?.applied ?? null;
    this.#calm = kept?.calm ?? [];
    this.#shownId = kept ? untrack(() => eq.shown?.id) : undefined;
    this.#device = kept?.device ?? untrack(() => eq.curves?.name) ?? null;
    this.runs.onHistory = () => void this.#keepRun();
    eq.onLive = (live, id) => this.#wrote(live, id);
    this.#offs = [
      eq.shell.keep("eq-result", () => this.#kept()),
      eq.on("ShowResult", ({ run, id }) => this.#showOf(run, id)),
      eq.on("ShowHistoryEntry", ({ entry }) => void this.showEntry(entry as HistoryEntry)),
      eq.on("KeepToCompare", (kept) => void this.#keepFromHistory(kept)),
      on("live-edit", ({ id, words: say, undo }) => this.#wrote({ say, undo }, id)),
    ];
  }

  end(): void {
    for (const off of this.#offs) off();
    this.runs.onHistory = null;
    this.eq.onLive = null;
    editingOf(this.eq).undoChanges = null;
  }

  #kept(): JsonValue {
    const { live } = this;
    const [session, applied, calm, device] = [this.#session, this.#applied, this.#calm, this.#device];
    return { session, name: this.runs.ownName, live, applied, calm, device } satisfies Kept as unknown as JsonValue;
  }

  // ---------------------------------------------------------------- the File name

  typed(text: string): void {
    this.runs.ownName = text.trim() ? text : "";
    this.#emptied = !text.trim();
  }

  left(): void {
    this.#emptied = false;
  }

  // ---------------------------------------------------------------- the EQs that you made

  /** Another EQ of the session, as you left it. */
  choose(key: string): void {
    const run = this.runs.list.find((r) => r.key === key);
    if (run && key !== this.runs.run?.key) this.runs.show(run);
  }

  remove(): void {
    const { runs } = this;
    const { run, list } = runs;
    if (!run) return;
    const at = list.findIndex((r) => r.key === run.key);
    runs.show(list.filter((r) => r.key !== run.key).at(-1) ?? null);
    // (as it left the page: with its edits)
    const gone = runs.list.find((r) => r.key === run.key) ?? run;
    runs.list = runs.list.filter((r) => r.key !== run.key);
    const undo = () => {
      runs.list = runs.list.toSpliced(at, 0, gone);
      runs.show(gone);
    };
    this.eq.say(`Removed “${w.runName(run)}” from the list`, { undo });
  }

  /** A calculated EQ is for its own measurement: with another one selected the last EQ calculated for that one shows,
   * or none. One made by hand stays. */
  follow(device: string): void {
    const { runs, eq } = this;
    const before = this.#device;
    this.#device = device;
    const { run } = runs;
    if (this.#showing || before === null || before === device) return;
    if (run && (run.mode === "manual" || run.device === device)) return;
    const mine = runs.list.findLast((r) => r.mode !== "manual" && r.device === device);
    if (!run && !mine) return;
    runs.show(mine ?? null);
    if (run && !mine) eq.say(`EQ for “${run.device}” hidden. Select that measurement to show it again.`);
  }

  openResults(): void {
    const { run, result } = this.runs;
    if (!run || !result) return;
    const results = run.results.map(({ filters: _filters, ...about }) => about);
    const { mode, n, best, ear_db } = run;
    // (no result is recommended for another target)
    const pick = this.other ? -1 : run.pick;
    const count = results.length;
    const args = { count, run: n, mode, pick, best, ear_db, results, shown: result.id };
    void this.eq.open("results", args as unknown as JsonValue);
  }

  /** A result clicked in All results: of its own run, also when another one has ended since. */
  #showOf(n: number, id: number): void {
    const run = this.runs.list.find((r) => r.n === n);
    if (!run) return;
    if (run.key !== this.runs.run?.key) this.runs.show(run);
    this.runs.select(id);
  }

  // ---------------------------------------------------------------- the EQ at a click

  /** `job` with the EQ shown once what you typed is in; a second click before it is over does nothing. A failure is
   * said in a box with this title. */
  async #with(title: string, job: (shot: Shot) => Promise<void>): Promise<void> {
    if (this.#busy.has(title)) return;
    this.#busy.add(title);
    try {
      await settled();
      const shot = this.#shot();
      if (shot) await job(shot);
    } catch (e) {
      boxes.say(words(e), title);
    } finally {
      this.#busy.delete(title);
    }
  }

  #shot(): Shot | null {
    const { look, name, auto } = this;
    const { shown } = this.eq;
    return look && shown ? { ...shown, look, name: name.trim() || auto } : null;
  }

  #numbers({ filters, preamp }: Shot): Promise<Numbers> {
    return call("eq_numbers", { filters: [...filters], preamp, settings: this.eq.settings });
  }

  /** Its numbers, and its entry in History as the page is at the call; none without curves (what it was made for is not
   * known). */
  #made(shot: Shot, saved: boolean): Promise<[Numbers, Record<string, unknown> | null]> {
    const numbers = this.#numbers(shot);
    const { eq } = this;
    const entry = eq.curves
      ? entryOf(eq, shot.look, shot.filters, numbers, { session: this.#session, saved })
      : Promise.resolve(null);
    return Promise.all([numbers, entry]);
  }

  // ---------------------------------------------------------------- History

  #inHistory({ entry, keys }: HistAdded): void {
    const all: readonly HistoryEntry[] = [...this.eq.history, entry];
    const by = new Map(all.map((e) => [e.key, e]));
    this.eq.history = keys.map((k) => by.get(k)).filter((e) => e !== undefined);
  }

  /** An entry into History. What to say when it can't be, else "". */
  async #add(entry: Record<string, unknown> | null): Promise<string> {
    if (!entry) return "";
    try {
      const adding = call("hist_add", { entry });
      saving(adding);
      this.#inHistory(await adding);
      return "";
    } catch (e) {
      return `Couldn't add EQ to History: ${words(e)}`;
    }
  }

  /** A calculation's result, when History keeps every run's. */
  async #keepRun(): Promise<void> {
    const shot = this.#shot();
    if (!shot || shot.look.run.history || this.eq.setting("history.keep") !== "all") return;
    const add = async () => {
      const [, entry] = await this.#made(shot, false);
      const failed = await this.#add(entry);
      if (failed) this.eq.say(failed, { ms: 8000 });
    };
    const adding = add().catch((e: unknown) => this.eq.say(`Couldn't add EQ to History: ${words(e)}`, { ms: 8000 }));
    saving(adding);
    await adding;
  }

  /** History's Show: the measurement, target and adjustments of an EQ in use again when they are still here, then the
   * EQ, as one of the session's. */
  async showEntry(e: HistoryEntry): Promise<void> {
    const { eq, runs } = this;
    const mine = ++this.#shows;
    const files = (e.meas_files as string[] | null | undefined) ?? [];
    const target = String(e.target_file ?? "");
    const names = eq.inputs.measurements.map((m) => m.name);
    const hasFiles = files.length > 0 && files.every((f) => names.includes(f));
    const hasTarget = eq.inputs.targets.includes(target);
    const all = hasFiles && hasTarget;
    if (all) {
      this.#showing++;
      try {
        await this.#useFiles(e, target, files);
      } finally {
        this.#showing--;
      }
      if (mine !== this.#shows) return;
      if (eq.curves) this.#device = eq.curves.name;
    }
    if (!eq.curves) {
      const failed = eq.note || `Couldn't calculate curves. Check ${eq.shell.log || "app.log"} for details.`;
      const gone = `${w.missing(hasFiles, hasTarget)} not found. Select a measurement and target, then try Show again.`;
      boxes.say(all ? failed : gone, "Show");
      return;
    }
    const when = w.whenOf(Number(e.when));
    runs.again(this.#runOf(e, when));
    eq.pane = "result";
    const [then, now] = [e.band as number[] | undefined, eq.setting("scoring.band_hz") as number[]];
    const more = [
      all ? "" : `${w.missing(hasFiles, hasTarget)} not found. Showing EQ filters on your current measurement and target.`,
      then && String(then) !== String(now) ? w.fitRangeChanged(then, now) : "",
    ].filter(Boolean);
    eq.say(w.sentences([w.FROM_HISTORY, ...more]), { ms: more.length ? 10000 : undefined });
  }

  async #useFiles(e: HistoryEntry, target: string, files: readonly string[]): Promise<void> {
    const { eq } = this;
    const measurements = eq.inputs.measurements.map(({ name }) => ({ name, included: files.includes(name) }));
    const excluded = measurements.filter((m) => !m.included).map((m) => m.name);
    let settings = withValue(eq.settings, "files", { ...filesOf(eq.settings), active_target: target, excluded });
    const adjust = (e.adjust ?? {}) as Record<string, unknown>;
    for (const key of Object.keys((eq.state.defaults.target_adjust ?? {}) as object)) {
      if (key in adjust) settings = withValue(settings, `target_adjust.${key}`, adjust[key]);
    }
    if (typeof e.rig_convert === "boolean") settings = withValue(settings, "rig_convert.enabled", e.rig_convert);
    eq.replace(settings, false);
    const inputs = { ...eq.inputs, active_target: target, measurements, device: deviceOf(files[0]) };
    await eq.take({ settings, inputs });
  }

  #runOf(e: HistoryEntry, when: string): Omit<Run, "key" | "n"> {
    const filters = e.filters as EqFilter[];
    const manual = e.mode === "manual";
    const about = (e.result ?? {}) as Partial<Result>;
    // (`about` is the result as calculated: the entry's own numbers are of the filters as they were edited)
    const own = {
      n_filters: Number(e.n_filters) || filters.filter(isOn).length,
      rms: !manual && typeof e.rms === "number" ? e.rms : null,
    };
    const start = manual ? { start: filters } : {};
    const result: Result = { max_boost: 0, ...about, ...own, id: 1, filters, ...start };
    return {
      mode: String(e.mode ?? "best_fit"),
      results: [result],
      pick: 1,
      best: 1,
      seconds: 0,
      settings: {},
      when,
      history: String(e.base),
      device: e.device as string,
      target_name: e.target as string,
      target_file: e.target_file as string,
      meas_files: e.meas_files as string[],
    };
  }

  // ---------------------------------------------------------------- Save filters, Copy, Keep to compare

  save(at: HTMLElement | null): Promise<void> {
    return this.#with("Save filters", async (shot) => {
      const { eq } = this;
      if (!shot.filters.some(isOn)) return tell(at, "No filters to save. Enable at least one filter.");
      const formats = (eq.setting("export") ?? {}) as Record<string, unknown>;
      if (!Object.keys(FORMAT_NAMES).some((f) => formats[f])) {
        return tell(at, "No file type selected. Choose an EQ app, or pick formats in Settings › Saved files.");
      }
      const { settings } = eq;
      const made = this.#made(shot, true);
      /** Written, and in History: one save, which a quit waits for. The names of the files there already, if any. */
      const write = async (replace: boolean): Promise<readonly string[] | null> => {
        const [numbers, entry] = await made;
        // (the filters switched off go too: a file of Equalizer APO keeps them as OFF lines)
        const file = { settings, filters: usable(shot.filters), preamp: numbers.preamp_raw, name: shot.name };
        const answer = await call("eq_export", { ...file, ...(replace && { replace }) });
        if ("exists" in answer) return answer.exists;
        const files = Object.values(answer.written);
        if (!files.length) return null;
        const failed = await this.#add(entry);
        const more = [...answer.notes, failed].filter(Boolean);
        eq.say(w.savedLine(more), { ms: more.length ? 10000 : undefined });
        return null;
      };
      const first = write(false);
      saving(first);
      const there = await first;
      if (!there || !(await this.#replace(there))) return;
      const again = write(true);
      saving(again);
      await again;
    });
  }

  #replace(names: readonly string[]): Promise<boolean> {
    return new Promise((answer) => {
      this.question = {
        names,
        answer: (replace) => {
          this.question = null;
          answer(replace);
        },
      };
    });
  }

  copy(): Promise<void> {
    return this.#with("Copy", async (shot) => {
      const { settings } = this.eq;
      const [numbers, entry] = await this.#made(shot, true);
      const copying = call("eq_copy", {
        settings,
        filters: shot.filters.filter(isOn),
        preamp: numbers.preamp_raw,
        ...(entry && { entry }),
      });
      saving(copying);
      const copied = await copying;
      if (copied.history) this.#inHistory(copied.history);
      const failed = copied.history_error;
      if (failed === null) this.eq.say("Copied filters");
      else this.eq.say(`Copied filters. Couldn't add EQ to History: ${failed}`, { ms: 8000 });
    });
  }

  async openFolder(): Promise<void> {
    try {
      await call("eq_open_folder", { what: "output" });
    } catch (e) {
      boxes.say(words(e), "Open the Saved EQs folder");
    }
  }

  keep(at: HTMLElement | null): Promise<void> {
    return this.#with("EQs to compare", () => listenOf(this.eq).compared.addSelected(at));
  }

  /** History's Keep to compare, which that window has said: added here, in the list's own turn, so that no change of
   * the list made meanwhile takes it away again. */
  async #keepFromHistory({ device, name, note, filters, engine }: Extract<Message, { type: "KeepToCompare" }>) {
    const say = (words: string) => this.eq.say(words);
    await listenOf(this.eq).compared.add(name, filters as unknown as EqFilter[], note, {
      engine: engine ?? undefined,
      device,
      say,
    });
  }

  // ---------------------------------------------------------------- Use on device

  /** Use on device's menu, as the devices and profiles are now; a click while it is open closes it. */
  async openMenu(): Promise<void> {
    if (this.menu) {
      this.menu = null;
      return;
    }
    await this.#with("Use on device", async ({ id, look }) => {
      const { profile, left_out = [] } = look.run;
      const rows = await call("eq_use_menu", { shown: id, ...(profile && { profile }), left_out: [...left_out] });
      const { width, done } = menuWidth();
      this.menu = menuItems(rows, width, {
        use: (device) => void this.#use(device),
        update: (pid) => void this.#update(pid),
      });
      done();
    });
  }

  /** What Use on device and an Update row send. */
  #used({ id, filters, preamp, name }: Shot) {
    return {
      shown: id,
      filters: usable(filters),
      preamp,
      name: w.profileName(name),
      settings: this.eq.settings,
    };
  }

  #use(device: string): Promise<void> {
    return this.#with("Use on device", async (shot) => {
      const { words: said, id: pid } = await call("eq_use_on_device", { ...this.#used(shot), device });
      if (this.live && (this.live.id === shot.id || this.live.pid === pid)) this.live = null;
      this.#follows(shot, pid);
      this.eq.say(said);
    });
  }

  #update(pid: string): Promise<void> {
    return this.#with("Update the profile", async (shot) => {
      const own = shot.look.run.profile === pid;
      const { words: said, undo } = await call("eq_update_profile", { ...this.#used(shot), id: pid, own });
      const { live } = this;
      // (changes written before an update stay undone by one Undo changes)
      if (!(live?.id === shot.id && live.pid === pid)) {
        if (live && (live.id === shot.id || live.pid === pid)) this.live = null;
        this.#follows(shot, pid);
      }
      this.eq.say(said, { undo: () => void this.#restore(undo) });
    });
  }

  async #restore(undo: number): Promise<void> {
    try {
      this.eq.say(await call("eq_restore_profile", { undo }));
    } catch (e) {
      boxes.say(words(e), "Update the profile");
    }
  }

  // ---------------------------------------------------------------- the EQ followed live on a device

  /** The EQ is in this profile now: its edits from here on are written there. */
  #follows({ id, filters }: Shot, pid: string): void {
    this.#applied = { id: eqOf(id), pid };
    if (this.eq.shown?.id === id) this.#calm = filters;
    else if (this.#left.has(id)) this.#left.set(id, filters);
  }

  #shownId: string | undefined;
  /** What the #calm of each EQ that left the page was, while an edit of it isn't answered: Rust writes an EQ's first
   * live edit in that answer, and Undo changes goes back to these filters. None for the EQ that has live edits: its
   * filters from before them are in `live`. */
  #left = new Map<string, readonly EqFilter[]>();
  /** Another EQ is shown: its filters now are what its first live edit changes. */
  shownNow(): void {
    const { shown } = this.eq;
    if (shown?.id === this.#shownId) return;
    if (this.#shownId) this.#left.set(this.#shownId, this.#calm);
    for (const id of this.#left.keys()) if (!this.eq.unanswered(id) || this.live?.id === id) this.#left.delete(id);
    this.#shownId = shown?.id;
    this.#calm = (shown && this.#left.get(shown.id)) ?? shown?.filters ?? [];
  }

  /** The filters that Undo changes put back last. */
  #undone: readonly EqFilter[] | null = null;

  /** What an edit of the EQ `id` did in its profile. */
  #wrote({ say, undo }: LiveWrite, id: string): void {
    const { shown } = this.eq;
    const here = id === shown?.id;
    const mine = this.live?.id === id;
    const first = undo && !mine;
    const start = here ? this.#calm : this.#left.get(id);
    if (first && start) {
      const pid = this.#applied?.id === eqOf(id) ? this.#applied.pid : profileOf(id);
      this.live = { id, pid, start };
      // (an edit made before Undo changes that reached Rust after it: out of the profile again)
      if (here && shown.filters === this.#undone) return void this.undoLive();
    } else if (!undo && mine) this.live = null;
    // (that another EQ is followed now is said no more: it would take the place of what Remove or Close says, with
    // its Undo; a write that failed is)
    if (say && (here || !first)) this.eq.say(say, { ms: first ? 10000 : 6000 });
  }

  /** Undo changes: the profile as it was before the first change, on the device and here. */
  undoLive(): Promise<void> {
    return this.#with("Undo changes", async ({ id }) => {
      const { live, eq } = this;
      if (live?.id !== id) return;
      const { words: said, done } = await call("eq_live_undo", { shown: id });
      this.live = null;
      if (done && eq.shown?.id === id) {
        this.#calm = this.#undone = live.start;
        // (shown, not edited: an edit would be written into the profile again. Rust knows the filters of the last
        // calculation's results only, so it takes those of an earlier EQ for a new edit)
        eq.showEq({ id, filters: live.start });
      }
      if (said) eq.say(said);
    });
  }
}
