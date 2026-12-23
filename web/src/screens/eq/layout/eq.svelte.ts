// Make an EQ's one shared state: the settings, the files in use, the curves, the EQ shown, and what the graph shows.
// Its parts are made by their own units, each found when its file exists (slots.ts) and given { eq }.
//
// For every part:
// - eq.settings, read with eq.setting("scoring.band_hz"); eq.set({ "scoring.band_hz": [20, 10000] }) changes and saves
//   them, and works the curves out again when they need it. Never change what eq.settings holds in place.
// - eq.state: eq_open's answer (limits, choices, layouts, eq_apps, formats, defaults ...). eq.shows("handles"): is that
//   feature in sight (studio's FEATURES)?
// - eq.curves (null: none, eq.note says why), eq.inputs (your files), eq.history, eq.shown (the EQ shown) and
//   eq.numbers (what it does). All are replaced, never changed in place: follow one with $derived or $effect.
// - eq.say(words, { ms, undo, anchor }): the main window's message, kept until the page is first seen. eq.pane:
//   "choose" or "result", the panel's tab in front.
// - eq.on("ShowResult", fn): a message from another window (plan 2.10); one that came before `fn` is given to it.
// - eq.onProfile(fn): the profile that Profiles' Edit in Make an EQ opens here, for the part that makes it the EQ
//   shown (W6's, with eq_read_profile); one that came before `fn` is given to it.
// - eq.open("history", args): a window of the app, once what the page saves is saved.
// - eq.shell.keep("eq-<part>", ...) and kept: what a part keeps while the page's web view is gone (shell.svelte.ts).
//
// W5 (screens\eq\filters): edit(filters, preamp) with each step of an edit: the EQ shown changes at once, Rust gets the
//   newest one (eq_edit) at most every 30 ms, and eq.numbers follow. hold() as a handle is taken and letGo() as it is
//   let go: the scales stay meanwhile. eq.onLive: what the live edit of a profile has to say. The floating graph draws
//   eq.drawing with lib\graph\Graph.svelte; eq.graphSeen is how much of the graph is in sight (0 to 1).
// W6 (screens\eq\method, screens\eq\adjust): set() and setting(); replace(settings) for a whole new set (Revert to
//   defaults, Undo). A run's result goes to W7's eq.showEq. W6 brings Choose to the front with eq.pane.
// W7 (screens\eq\result): showEq({ id, filters, preamp }) for the EQ on the card (null: none), its id "<result>#<n>" or
//   "profile:<id>:<n>", a new one for each EQ shown (an edit's last step still goes to Rust, with the id it was made
//   with, when another EQ shows before it went); it listens to ShowResult and ShowHistoryEntry; it sets
//   eq.history after hist_add. It follows eq.curves (another measurement: another result).
// W8 (screens\eq\listen): eq.pins (its EQs to compare, with their gains at eq.curves.f, from eq_numbers), eq.onUnpin
//   (the ✕ of such a name on the graph, by its name: give each a name of its own), eq.marker (the frequency playing, Hz).
// W9, W10 (the windows): what they are opened with is in open's callers below; they answer with win_tell's messages.
// W14, W15 (the Guide): eq.guide = { start, shows }; eq.staged: views of the graph for a demo, not saved; eq.guided: the
//   rest that a step shows in place of yours. What draws the page reads eq.front and eq.onPage, which have it; what
//   acts, saves or tells Rust reads eq.pane, eq.shown and eq.numbers, which never do.
// Before the app restarts, or its files are put back, what the page saves is waited for (saves.ts, given to savesWait).

import type { Snippet } from "svelte";
import { untrack } from "svelte";
import { call, on } from "../../../lib/api";
import { studioError } from "../../../lib/api/errors";
import { fault } from "../../../lib/api/faults";
import type { SayOptions } from "../../../lib/api/message";
import type { CurvesAnswer } from "../../../lib/api/types/CurvesAnswer.gen";
import type { EqFilter } from "../../../lib/api/types/EqFilter.gen";
import type { EqState } from "../../../lib/api/types/EqState.gen";
import type { Features } from "../../../lib/api/types/Features.gen";
import type { FilesUsed } from "../../../lib/api/types/FilesUsed.gen";
import type { GraphViews } from "../../../lib/api/types/GraphViews.gen";
import type { InputsRigs } from "../../../lib/api/types/InputsRigs.gen";
import type { JsonValue } from "../../../lib/api/types/JsonValue.gen";
import type { LiveWrite } from "../../../lib/api/types/LiveWrite.gen";
import type { Message } from "../../../lib/api/types/Message.gen";
import type { Numbers } from "../../../lib/api/types/Numbers.gen";
import type { SourceArgs } from "../../../lib/api/types/SourceArgs.gen";
import type { WindowLabel } from "../../../lib/api/types/WindowLabel.gen";
import { openWindow } from "../../../lib/api/windows";
import {
  changesSomething,
  drawingOf,
  FIXED,
  NOTHING,
  PIN,
  PREVIEW,
  PREVIEWS,
  type Curve,
  type Drawing,
  type Pin,
  type Preview,
} from "../../../lib/graph/drawing";
import { eqTop, type Range } from "../../../lib/graph/scales";
import { boxes } from "../../main/boxes.svelte";
import { saving } from "../../main/settings/saves";
import type { Shell } from "../../main/shell.svelte";
import type { Guided } from "./guided";
import { devicesOf, deviceInUse, excludedFor, NO_FILES, targetItems } from "./files";
import { previously, type HistoryEntry } from "./history";
import { Saves } from "./saves";
import { filesOf, needsCurves, valueAt, withValue, type FileChoice, type Settings } from "./settings";

/** An EQ on the page: a run's result, a manual EQ, one from History or from a profile. */
export interface ShownEq {
  id: string;
  filters: readonly EqFilter[];
  preamp?: number;
  /** an EQ that comes back with your edits: its calculated filters, which Undo all shows again */
  began?: readonly EqFilter[];
}

/** A preview from Find, with what Find asked it with: it is worked out again when the settings change. */
export interface FindPreview extends Preview {
  body: SourceArgs;
}

type Told<T extends Message["type"]> = Extract<Message, { type: T }>;

/** What was changed on the page while an answer of reload() is on its way. */
interface Since {
  changes: ((settings: Settings) => Settings)[];
  inputs: InputsRigs | null;
  /** the answer is in, or it failed */
  over: Promise<void>;
}

/** While a handle is held, eq_edit goes at most this often (ms). */
export const EDIT_MS = 30;
/** The graph's gray words when nothing is selected, by what is missing, and the causes for them (store::inputs). */
const noCurves = (missing: string) => `No curves yet. Select ${missing}.`;
export const NO_CURVES = noCurves("a target and a measurement");
const NOT_SELECTED = ["No target selected", "No measurement selected"];

/** With less of the graph than this in sight, its floating copy shows: the curves are mostly in its upper part, and with
 * half of it, the lower one, no curve was left (1200 x 760 with the warning bar, after a click on Filters). */
export const ENOUGH_SEEN = 2 / 3;

export const words = (e: unknown): string => studioError(e, "").words;

export class MakeEq {
  readonly shell: Shell;
  state = $state.raw<EqState>() as EqState;
  settings = $state.raw<Settings>({});
  inputs = $state.raw<InputsRigs>(NO_FILES);
  curves = $state.raw<CurvesAnswer | null>(null);
  /** The gray line under the graph: why there are no curves. */
  note = $state("");
  history = $state.raw<readonly HistoryEntry[]>([]);
  shown = $state.raw<ShownEq | null>(null);
  numbers = $state.raw<Numbers | null>(null);
  pane = $state<"choose" | "result">("choose");
  /** The page is whole: its keys, drops and messages work. */
  ready = $state(false);

  previews = $state.raw<readonly FindPreview[]>([]);
  pins = $state.raw<readonly Pin[]>([]);
  /** The frequency Listen plays now. */
  marker = $state<number | null>(null);
  views = $state.raw<GraphViews>({ view: "abs", y: "auto", channels: false, hidden: [] });
  /** Views that a demo of the Guide shows, never saved. */
  staged = $state.raw<Partial<GraphViews> | null>(null);
  /** What a step of the Guide shows in place of yours: never saved, sent or kept. */
  guided = $state.raw<Guided | null>(null);
  /** EQ method's buttons, which Choose keeps in sight at the panel's bottom (Method.svelte). */
  foot = $state.raw<Snippet | null>(null);
  /** The files of the measurement shown that Files took out of Channels. */
  filesOff = $state.raw<ReadonlySet<string>>(new Set());
  graphSeen = $state(1);
  /** The scales while a handle is held. */
  held = $state.raw<{ range: Range; top: number } | null>(null);

  /** `id`: the EQ that was edited, which may have left the page meanwhile. */
  onLive: ((live: LiveWrite, id: string) => void) | null = null;
  onUnpin: ((name: string) => void) | null = null;
  guide: { start: () => void; shows?: () => boolean } | null = null;

  readonly devices = $derived(devicesOf(this.inputs));
  readonly view = $derived<GraphViews>({ ...this.views, ...this.staged });
  /** The panel's tab and the EQ as the page draws them. */
  readonly front = $derived(this.guided?.pane ?? this.pane);
  readonly onPage = $derived<{ shown: ShownEq | null; numbers: Numbers | null }>(
    this.guided?.eq ?? { shown: this.shown, numbers: this.numbers },
  );
  readonly previously = $derived(
    this.curves && this.setting("history.eqd_before") ? previously(this.history, this.curves.name) : "",
  );

  readonly drawing = $derived.by<Drawing>(() => {
    const c = this.curves;
    if (!c) return NOTHING;
    const { shown, numbers: n } = this.onPage;
    const band = this.setting("scoring.band_hz") as [number, number] | undefined;
    const drawing = drawingOf({
      given: {
        f: c.f,
        target: this.guided?.target ?? c.target,
        meas: c.meas,
        channels: c.channels,
        channelNames: c.channel_names,
        convertedFor: c.rig.applied ? (c.rig.unit ?? `the ${c.rig.meas_rig}`) : null,
        uncertainty: c.rig.uncertainty,
        band: band ?? [20, 20000],
      },
      views: this.view,
      withEq: shown && n?.with_eq && changesSomething(n.eq) ? n.with_eq : null,
      previews: this.previews,
      pins: this.pins,
      filesOff: this.filesOff,
    });
    return this.held ? { ...drawing, range: this.held.range } : drawing;
  });
  /** The dB the handles of the EQ shown stand at (a shelf's: half its gain, the middle of its slope). */
  readonly tops = $derived(
    (this.onPage.shown?.filters ?? []).filter((f) => f.freq).map((f) => (f.type === "PK" ? f.gain : f.gain / 2)),
  );

  #saves = new Saves(async () => {
    if (this.#since) await this.#since.over;
    return call("eq_save_settings", { settings: this.settings });
  });
  #seq = 0;
  #choices = 0;
  #since: Since | null = null;
  #wanted: { files: boolean } | null = null;
  #reloading: Promise<void> | null = null;
  /** What there is to say until the page is first seen (null: it has been). */
  #unsaid: (() => void)[] | null = [];
  #ended = false;
  #listeners = new Map<Message["type"], (m: never) => void>();
  #waiting: Message[] = [];
  #offs: (() => void)[] = [];
  /** The views chosen that aren't on their way to Rust yet. */
  #viewsChanged: Partial<GraphViews> = {};
  #savingViews = false;
  #historyOpened = false;

  constructor(shell: Shell) {
    this.shell = shell;
    const views = untrack(() => shell.app.ui.graph) as GraphViews | undefined;
    if (views) this.views = views;
  }

  // ---------------------------------------------------------------- opening

  /** Make an EQ's first state, its curves, and the events from now on. Throws when it can't open. */
  async start(): Promise<void> {
    this.#offs.push(
      on("told", ({ message }) => this.told(message)),
      on("lists", ({ loading, changes }) => this.#lists(loading, changes)),
    );
    const opened = await call("eq_open");
    if (this.#ended) return;
    this.state = opened.state;
    this.settings = opened.state.settings;
    this.inputs = opened.state.inputs;
    this.history = opened.history;
    this.#restore();
    await this.#settleFeatures();
    await this.loadCurves();
    if (this.#ended) return;
    this.ready = true;
    this.#hear();
    const { set_aside, imported } = opened.notices;
    if (set_aside.length) this.#onceSeen(() => boxes.say(set_aside.join("\n\n")));
    if (imported) this.say(imported, { ms: 12000 });
    // (Settings › Features changed while the page opened)
    this.featuresChanged(this.shell.app.features);
  }

  /** The page shows, whole: what it had to say before that is said now. */
  seen(): void {
    const unsaid = this.#unsaid ?? [];
    this.#unsaid = null;
    for (const say of unsaid) say();
  }

  #onceSeen(say: () => void): void {
    if (this.#unsaid) this.#unsaid.push(say);
    else say();
  }

  end(): void {
    this.#ended = true;
    for (const off of this.#offs) off();
    this.#offs = [];
    clearTimeout(this.#editTimer);
    for (const done of this.#edited.splice(0)) done();
  }

  /** What the page kept before its web view went. */
  #restore(): void {
    const kept = this.shell.kept("eq") as { pane?: "choose" | "result"; previews?: FindPreview[] } | undefined;
    if (kept?.pane) this.pane = kept.pane;
    if (kept?.previews) this.previews = kept.previews;
    this.#offs.push(
      this.shell.keep("eq", () => ({ pane: this.pane, previews: this.previews }) as unknown as JsonValue),
    );
  }

  #features = "";
  /** A hidden feature's values are its defaults, while Settings › Features says so: Rust puts them aside or gives them
   * back. */
  async #settleFeatures(): Promise<void> {
    this.#features = JSON.stringify(this.shell.app.features);
    try {
      const { settings, changed } = await call("features_set", { settings: this.settings });
      if (this.#ended) return;
      if (settings) this.settings = settings;
      if (!changed.includes("eq graph")) return;
      // (the views that the page was made with are the ones from before)
      await this.shell.refresh();
      this.views = this.shell.app.ui.graph;
    } catch (e) {
      fault("Couldn't put the hidden features' values aside", e);
    }
  }

  /** The features in sight changed (Settings › Features): Rust changed the settings with them. */
  featuresChanged(features: Features): void {
    const now = JSON.stringify(features);
    if (!this.ready || now === this.#features) return;
    this.#features = now;
    this.views = this.shell.app.ui.graph;
    void this.reload();
  }

  #lists(loading: boolean, changes: number): void {
    if (loading || changes === this.#listsSeen) return;
    this.#listsSeen = changes;
    // (a target's rig may be known only from the lists, and with it its conversion)
    if (this.ready) void this.reload({ files: true });
    else this.#listsCame = true;
  }
  #listsSeen = -1;
  #listsCame = false;

  #hear(): void {
    const waiting = this.#waiting;
    this.#waiting = [];
    for (const m of waiting) this.told(m);
    if (this.#listsCame) void this.reload({ files: true });
  }

  // ---------------------------------------------------------------- settings

  setting(path: string): unknown {
    return valueAt(this.settings, path);
  }

  /** Is the feature in sight (Settings › Features)? */
  shows(feature: string): boolean {
    return this.shell.app.features.shown.includes(feature);
  }

  /** Every change of the settings made here. One made while another window's are on their way goes over them too. */
  #change(change: (settings: Settings) => Settings, inputs?: InputsRigs): void {
    this.settings = change(this.settings);
    if (inputs) this.inputs = inputs;
    if (!this.#since) return;
    this.#since.changes.push(change);
    if (inputs) this.#since.inputs = inputs;
  }

  /** Settings that you changed: { "scoring.band_hz": [20, 10000] }. */
  set(changes: Readonly<Record<string, unknown>>): void {
    this.#change((settings) =>
      Object.entries(changes).reduce((s, [path, value]) => withValue(s, path, value), settings),
    );
    this.#save(Object.keys(changes).some(needsCurves));
  }

  /** All of the settings, as Revert to defaults or an Undo gives them. */
  replace(settings: Settings, curves = true): void {
    this.#change(() => settings);
    this.#save(curves);
  }

  #save(curves: boolean): void {
    this.#saves.save().catch((e: unknown) => this.say(`Couldn't save settings: ${words(e)}`, { ms: 8000 }));
    if (curves) void this.loadCurves();
    else if (this.shown) void this.#countAgain();
  }

  /** The settings and your files as Rust has them. files: only the files, the page's other settings stay (another
   * window works from the saved ones). One asked for during another comes after it. */
  reload(only: { files?: boolean } = {}): Promise<void> {
    this.#wanted = { files: !!only.files && (this.#wanted?.files ?? true) };
    return (this.#reloading ??= this.#reloadNow().finally(() => (this.#reloading = null)));
  }

  async #reloadNow(): Promise<void> {
    while (this.#wanted && !this.#ended) {
      await this.saved();
      const { files } = this.#wanted;
      this.#wanted = null;
      let over = () => {};
      const since: Since = { changes: [], inputs: null, over: new Promise((done) => (over = done)) };
      const was = this.settings;
      this.#since = since;
      try {
        const state = await call("eq_state");
        if (this.#ended) return;
        const now = files ? withValue(was, "files", state.settings.files) : state.settings;
        this.state = state;
        this.settings = since.changes.reduce((settings, change) => change(settings), now);
        this.inputs = since.inputs ?? state.inputs;
        void this.loadCurves();
      } catch (e) {
        this.say(words(e));
      } finally {
        this.#since = null;
        over();
      }
    }
  }

  /** When what the page saves is saved. */
  async saved(): Promise<void> {
    while (this.#saves.busy) await this.#saves.busy.catch(() => {}); // (its words were said where it was asked)
  }

  // ---------------------------------------------------------------- your files

  chooseTarget(name: string): void {
    void this.#choose({ active_target: name });
  }

  chooseDevice(device: string): void {
    void this.#choose({ excluded: excludedFor(this.inputs, device) });
  }

  async #choose(choice: FileChoice): Promise<void> {
    this.#change((settings) => withValue(settings, "files", { ...filesOf(settings), ...choice }));
    const mine = ++this.#choices;
    try {
      const { inputs } = await this.#saves.save();
      if (this.#ended || mine !== this.#choices) return;
      this.inputs = inputs;
      await this.loadCurves();
    } catch (e) {
      this.say(`Couldn't apply selection: ${words(e)}`);
    }
  }

  /** An answer of Rust's with files in use: they are, and the page's other settings stay. */
  take(answer: { settings: Record<string, unknown>; inputs: InputsRigs }): Promise<void> {
    this.#choices++;
    this.#change((settings) => withValue(settings, "files", answer.settings.files), answer.inputs);
    return this.loadCurves();
  }

  /** Files put in use by Find or Other measurements, said with Undo: the files it made go, and the choice before goes
   * back while it is still the one it made. */
  used(answer: FilesUsed, say = ""): void {
    void this.take(answer);
    const n = answer.names.length;
    const count = n ? ` (${n} file${n === 1 ? "" : "s"})` : "";
    const said =
      answer.kind === "target" ? `Target set to “${answer.name}”` : `Measurement set to “${answer.name}”${count}`;
    const key = answer.kind === "target" ? "active_target" : "excluded";
    const made = JSON.stringify(filesOf(answer.settings)[key]);
    const before = (answer.before as FileChoice)[key];
    this.say(say || said, {
      undo: () => void this.#undoUse(answer, () => JSON.stringify(filesOf(this.settings)[key]) === made, { [key]: before }),
    });
  }

  async #undoUse(answer: FilesUsed, asMade: () => boolean, before: FileChoice): Promise<void> {
    // (the choice goes back first: never a moment with nothing chosen)
    const choice = asMade() ? before : {};
    this.#change((settings) => withValue(settings, "files", { ...filesOf(settings), ...choice }));
    if (answer.created.length) {
      await call("files_remove", { kind: answer.kind, names: answer.created, settings: this.settings }).catch(
        (e: unknown) => boxes.say(words(e), "Undo"),
      );
    }
    await this.#choose({});
  }

  /** A file moved between Target and Measurement. With words to say, they have Undo; Find says its own. */
  #moved(m: Told<"FileMoved">): void {
    void this.reload({ files: true });
    if (!m.say) return;
    const undo = async () => {
      try {
        const kind = m.kind === "target" ? "measurement" : "target";
        await call("files_move", { kind, name: m.name, settings: this.settings });
      } catch (e) {
        boxes.say(words(e), "Undo");
        return;
      }
      await this.#choose(m.before as FileChoice);
    };
    this.say(m.say, { undo: () => void undo() });
  }

  // ---------------------------------------------------------------- the curves

  /** The curves for the settings now; an answer that a newer request overtook is dropped. The numbers of the EQ shown
   * come with them, so the graph never shows it over another measurement. */
  async loadCurves(): Promise<void> {
    const mine = ++this.#seq;
    let [curves, note]: [CurvesAnswer | null, string] = [null, ""];
    try {
      curves = await call("eq_curves", { settings: this.settings, seq: mine });
    } catch (e) {
      note = words(e) || `Couldn't calculate curves. Check ${this.shell.log || "app.log"} for details.`;
    }
    if (this.#ended || mine !== this.#seq) return;
    const [shown, asked] = [this.shown, ++this.#asked];
    const numbers = shown ? await this.#count(shown) : null;
    if (this.#ended || mine !== this.#seq) return;
    this.curves = curves;
    this.note = note;
    // (a file's tick is for the measurement shown only)
    const files = new Set(curves?.channel_names);
    if ([...this.filesOff].some((f) => !files.has(f))) this.filesOff = new Set([...this.filesOff].filter((f) => files.has(f)));
    if (asked > this.#answered && shown?.id === this.shown?.id) {
      this.#answered = asked;
      this.numbers = numbers;
    }
    if (curves) void this.#previewsAgain(mine);
  }

  async #previewsAgain(mine: number): Promise<void> {
    const vals = new Map<string, Preview["vals"]>();
    await Promise.all(
      this.previews.map(async ({ key, body }) => {
        const answer = await call("eq_preview", { ...body, settings: this.settings }).catch(() => null);
        if (answer && "vals" in answer) vals.set(key, answer.vals);
      }),
    );
    if (this.#ended || mine !== this.#seq || !vals.size) return;
    this.previews = this.previews.map((p) => ({ ...p, vals: vals.get(p.key) ?? p.vals }));
  }

  // ---------------------------------------------------------------- the EQ shown

  #asked = 0;
  #answered = 0;
  /** The EQ whose eq_edit is on its way. */
  #editing: string | null = null;
  /** The newest step of each edit that isn't on its way to Rust yet, the oldest edit first. */
  #edits: ShownEq[] = [];
  #editAt = -Infinity;
  #editTimer: ReturnType<typeof setTimeout> | undefined;
  /** Who waits until every edit is answered. */
  #edited: (() => void)[] = [];

  /** The EQ on the card (null: none). */
  showEq(shown: ShownEq | null): void {
    this.shown = shown;
    this.held = null;
    if (shown) void this.#countAgain();
    else {
      this.#answered = ++this.#asked;
      this.numbers = null;
    }
  }

  #count(shown: ShownEq): Promise<Numbers | null> {
    const { filters, preamp } = shown;
    return call("eq_numbers", { filters: [...filters], preamp, settings: this.settings }).catch((e: unknown) => {
      fault("Couldn't work out the EQ's numbers", e);
      return null;
    });
  }

  async #countAgain(): Promise<void> {
    const shown = this.shown;
    if (!shown) return;
    const asked = ++this.#asked;
    this.#answer(asked, shown.id, await this.#count(shown));
  }

  #answer(asked: number, id: string, numbers: Numbers | null): void {
    if (this.#ended || asked <= this.#answered || this.shown?.id !== id) return;
    this.#answered = asked;
    this.numbers = numbers;
  }

  /** The EQ shown, edited: its filters now, and its pre-amp when it isn't minus the highest boost. */
  edit(filters: readonly EqFilter[], preamp?: number): void {
    if (!this.shown) return;
    this.shown = { id: this.shown.id, filters, preamp };
    if (this.#edits.at(-1)?.id === this.shown.id) this.#edits.pop();
    this.#edits.push(this.shown);
    this.#sendEdit();
  }

  /** One eq_edit at a time, EDIT_MS apart, the newest edit last. */
  #sendEdit(): void {
    if (this.#editing !== null || this.#ended) return;
    if (!this.#edits.length) {
      for (const done of this.#edited.splice(0)) done();
      return;
    }
    const wait = this.#editAt + EDIT_MS - performance.now();
    if (wait > 0) {
      clearTimeout(this.#editTimer);
      this.#editTimer = setTimeout(() => this.#sendEdit(), wait);
      return;
    }
    const edit = this.#edits.shift()!;
    this.#editing = edit.id;
    void this.#editNow(edit).finally(() => {
      this.#editing = null;
      this.#sendEdit();
    });
  }

  /** Whether an edit of this EQ isn't answered yet. */
  unanswered(id: string): boolean {
    return this.#editing === id || this.#edits.some((e) => e.id === id);
  }

  /** When Rust has every edit: it writes those of an EQ that is on a device. */
  editsDone(): Promise<void> {
    if (this.#ended || (this.#editing === null && !this.#edits.length)) return Promise.resolve();
    return new Promise((done) => this.#edited.push(done));
  }

  async #editNow({ id, filters, preamp }: ShownEq): Promise<void> {
    // (the live edit of a profile works with the saved settings: a new Sample rate goes first)
    if (this.#saves.busy) await this.saved();
    this.#editAt = performance.now();
    const asked = ++this.#asked;
    try {
      const { live, ...numbers } = await call("eq_edit", { id, filters: [...filters], preamp, settings: this.settings });
      this.#answer(asked, id, numbers);
      if (live && !this.#ended) this.onLive?.(live, id);
    } catch (e) {
      this.say(words(e));
    }
  }

  /** A handle is held: both graphs keep their scales, or it would jump from under the pointer. */
  hold(): void {
    this.held ??= { range: this.drawing.range, top: eqTop(this.onPage.numbers?.eq ?? [], this.tops) };
  }

  letGo(): void {
    this.held = null;
  }

  // ---------------------------------------------------------------- the graph's views

  /** A view chosen (View, Y range, Channels, the names hidden): kept in the app's settings. */
  setView(change: Partial<GraphViews>): void {
    this.views = { ...this.views, ...change };
    this.#viewsChanged = { ...this.#viewsChanged, ...change };
    if (!this.#savingViews) saving(this.#saveViews());
  }

  /** One call at a time, each with only what changed since the one before: Settings › Features can put a view chosen
   * earlier aside, and sent again it would come back. */
  async #saveViews(): Promise<void> {
    this.#savingViews = true;
    while (Object.keys(this.#viewsChanged).length) {
      const value = this.#viewsChanged;
      this.#viewsChanged = {};
      await call("app_set_ui", { key: "graph", value }).catch((e: unknown) => this.say(words(e)));
    }
    this.#savingViews = false;
  }

  /** A click on a curve's name: out of the graph, or in it again. The key of a curve that is gone goes. */
  toggleCurve(key: string): void {
    const there = new Set<string>([...this.drawing.curves.map((c) => c.key), ...FIXED]);
    // (the views kept, not a demo's)
    const hidden = new Set(this.views.hidden.filter((k) => there.has(k)));
    if (!hidden.delete(key)) hidden.add(key);
    this.setView({ hidden: [...hidden].sort() });
  }

  /** The ✕ of a name: that preview, or that EQ to compare, off the graph. */
  removeCurve({ id, key }: Curve): void {
    if (key.startsWith(PIN)) this.onUnpin?.(key.slice(PIN.length));
    if (!key.startsWith(PREVIEW)) return;
    this.previews = this.previews.filter((p) => PREVIEW + p.key !== id);
    // (not hidden any more either: it shows when it is added again. Another with its name is still hidden)
    if (!this.views.hidden.includes(key) || this.previews.some((p) => PREVIEW + p.name === key)) return;
    this.setView({ hidden: this.views.hidden.filter((k) => k !== key) });
  }

  showFile(name: string, on: boolean): void {
    const off = new Set(this.filesOff);
    if (on) off.delete(name);
    else off.add(name);
    this.filesOff = off;
  }

  // ---------------------------------------------------------------- the messages of the other windows

  /** `fn` with each message of a type that isn't this unit's (ShowResult, ShowHistoryEntry, KeepToCompare). Returns
   * what ends it. */
  on<T extends "ShowResult" | "ShowHistoryEntry" | "KeepToCompare">(type: T, fn: (m: Told<T>) => void): () => void {
    this.#listeners.set(type, fn as (m: never) => void);
    const mine = this.#waiting.filter((m) => m.type === type);
    if (this.ready && mine.length) {
      this.#waiting = this.#waiting.filter((m) => m.type !== type);
      for (const m of mine) this.told(m);
    }
    return () => {
      if (this.#listeners.get(type) === (fn as (m: never) => void)) this.#listeners.delete(type);
    };
  }

  /** `fn` with the profile to edit here. Returns what ends it. */
  onProfile(fn: (id: string) => void): () => void {
    this.#opensProfile = fn;
    if (this.ready && this.#profile !== null) this.editProfile(this.#profile);
    return () => {
      if (this.#opensProfile === fn) this.#opensProfile = null;
    };
  }
  #opensProfile: ((id: string) => void) | null = null;
  #profile: string | null = null;

  /** Profiles' Edit in Make an EQ: the newest one asked for waits for the part that opens it. */
  editProfile(id: string): void {
    this.#profile = this.#opensProfile ? null : id;
    this.#opensProfile?.(id);
  }

  told(m: Message): void {
    if (this.#ended) return;
    if (!this.ready) {
      this.#waiting.push(m);
      return;
    }
    switch (m.type) {
      case "FileUsed":
        this.used(m.answer as unknown as FilesUsed, m.say);
        break;
      case "FileMoved":
        this.#moved(m);
        break;
      case "UseTarget":
      case "UseDevice":
      case "FilesTicked":
      case "InputsChanged":
        void this.reload({ files: true });
        break;
      case "SettingsChanged":
        void this.reload();
        break;
      case "HistoryChanged":
        void this.#readHistory();
        break;
      case "PreviewAdd": {
        const { key, name, vals, body } = m;
        const others = this.previews.filter((p) => p.key !== key);
        this.previews = [...others, { key, name, vals, body: body as SourceArgs }].slice(-PREVIEWS);
        break;
      }
      case "PreviewRemove":
        this.previews = this.previews.filter((p) => p.key !== m.key);
        break;
      default: {
        const fn = this.#listeners.get(m.type);
        if (fn) fn(m as never);
        else this.#waiting.push(m);
      }
    }
  }

  // ---------------------------------------------------------------- the windows it opens

  /** A window of the app, once what this page saves is saved: it reads the saved settings. */
  async open(label: WindowLabel, args: JsonValue = {}): Promise<void> {
    try {
      await this.saved();
      await openWindow(label, args);
    } catch (e) {
      this.say(words(e));
    }
  }

  /** Find, for a target or a measurement: with the previews on the graph, and each measurement's files and ticks. */
  find(kind: "target" | "measurement"): Promise<void> {
    const measurements = this.devices.map(({ name, files }) => ({ name, files }));
    return this.open("find", { kind, previews: this.previews.map((p) => p.key), measurements });
  }

  /** History: every EQ, or this measurement's. */
  openHistory(onlyThis: boolean): Promise<void> {
    this.#historyOpened = true;
    return this.open("history", { device: this.curves?.name ?? null, only_device: onlyThis });
  }

  /** This window has the focus again: History's tells what it changed (HistoryChanged), but one closed in the middle of
   * a removal told nothing. */
  async historyAgain(): Promise<void> {
    if (!this.#historyOpened) return;
    this.#historyOpened = false;
    await this.#readHistory();
  }

  async #readHistory(): Promise<void> {
    try {
      const { entries } = await call("hist_list");
      if (!this.#ended) this.history = entries;
    } catch (e) {
      fault("Couldn't read History again", e);
    }
  }

  // ----------------------------------------------------------------

  say(said: string, o: SayOptions = {}): void {
    if (!this.#ended) this.#onceSeen(() => this.shell.say(said, o));
  }

  /** The words in the middle of the graph with nothing selected. */
  readonly empty = $derived.by(() => {
    if (this.curves || !NOT_SELECTED.includes(this.note)) return "";
    // (from the lists: the cause names the target alone when both are missing)
    const [target, device] = [this.target, this.device];
    if (!target && !device) return NO_CURVES;
    if (target && device) return ""; // (just selected: their curves are on their way)
    return noCurves(target ? "a measurement" : "a target");
  });
  /** The target shown in its list: the one in use, or the first when it is gone. */
  readonly target = $derived(
    this.inputs.targets.includes(this.inputs.active_target)
      ? this.inputs.active_target
      : (targetItems(this.inputs)[0]?.value ?? null),
  );
  /** The measurement shown in its list: none while no file is ticked. */
  readonly device = $derived(deviceInUse(this.devices)?.name ?? null);
  /** The page's title for the graph: the measurement and the target it has. */
  readonly title = $derived(this.curves ? ([this.curves.name, this.curves.target_name] as const) : null);
}
