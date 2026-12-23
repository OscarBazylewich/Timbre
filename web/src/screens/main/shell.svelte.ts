// The main window's shell, for its screens too: each screen gets it as its prop `shell` (screens.ts). It holds which
// screen shows, what the shell shows of the app (app_state), where a `nav` goes, the page's snapshot, and Make an EQ
// opening with its Guide waiting for it.
//
// For the screens (W2 to W8, W14):
// - shell.app: app_state, asked again after each change of the switcher, the hotkeys or Offline;
// - shell.show("devices", { device }): goes to a screen, on a device or a profile (shell.goal, until the screen takes
//   it with takeGoal);
// - shell.keep("eq", () => what to keep) and shell.kept("eq"): what the page keeps when its web view goes, 30 s after
//   the window closes to the tray (session_save); shell.beforeHiding(fn): fn runs before that, for what must not be
//   kept (a Guide's step);
// - shell.eqReady({ guide }) once Make an EQ shows its first state, shell.eqFailed(error) when it can't;
//   shell.whenEqOpens(fn, said) for what waits for it (Profiles' Edit in Make an EQ);
// - fault("Couldn't ...", error) of lib\api\faults.ts for a caught fault whose details belong in app.log, never
//   console.error, which nobody sees in the installed app. What nothing catches goes there by itself (App.svelte).

import { untrack } from "svelte";
import { call, on, tellAll } from "../../lib/api";
import { studioError } from "../../lib/api/errors";
import { fault } from "../../lib/api/faults";
import { message } from "../../lib/api/message";
import type { AppState } from "../../lib/api/types/AppState.gen";
import type { JsonValue } from "../../lib/api/types/JsonValue.gen";
import type { Nav } from "../../lib/api/types/Nav.gen";
import type { Screen } from "../../lib/api/types/Screen.gen";
import { boxes } from "./boxes.svelte";
import { newestLast } from "./newest";
import { savesDone } from "./settings/saves";

export const SCREENS: readonly { value: Screen; text: string; icon: "eq" | "devices" | "profiles" | "settings" }[] = [
  { value: "eq", text: "Make an EQ", icon: "eq" },
  { value: "devices", text: "Devices", icon: "devices" },
  { value: "profiles", text: "Profiles", icon: "profiles" },
  { value: "settings", text: "Settings", icon: "settings" },
];

/** How often what waits for Make an EQ looks again, and how often it says so again (ms). */
export const EQ_AGAIN_MS = 300;
export const EQ_WAIT_SAID_MS = 4000;
export const GUIDE_WAITS = "Guide will start once Make an EQ loads…";

/** How long the page waits for the app's first state before it shows its top bar without it (ms): less than Rust waits
 * for the page before it shows the window anyway (5 s: rust\app\src\start.rs). */
export const LATE_MS = 3000;

/** Equalizer APO's own page: the banner's "Get Equalizer APO". */
export const APO_PAGE = "https://sourceforge.net/projects/equalizerapo/";

const isScreen = (v: unknown): v is Screen => SCREENS.some((s) => s.value === v);

/** What the message in the place of a screen that couldn't open says, on two lines (window_parts.not_opened): the
 * error as it is, with no period added, then the log's path (its name where the path isn't known). */
export function notOpened(name: string, error: string, log: string): string {
  return `Couldn't open ${name}: ${error}\nCheck ${log || "app.log"} for details.`;
}

/** An error in words: a command's own words, else what the engine says. */
export function wordsOf(e: unknown): string {
  return studioError(e, "").words;
}

/** What Make an EQ gives the shell once it has opened. */
export interface EqPage {
  /** Starts its Guide. */
  guide: () => void;
  /** Its Guide shows now: a click on Guide starts nothing more. */
  guideShows?: () => boolean;
}

/** Where a `nav` goes on a screen. */
export type Goal = Pick<Nav, "screen" | "device" | "profile">;

export class Shell {
  app = $state.raw<AppState>() as AppState;
  /** The first app_state is in: the window can draw itself. */
  loaded = $state(false);
  /** Why there is no app_state (null: it is there, or on its way). A later one that comes puts it right. */
  error = $state<string | null>(null);
  /** The first app_state is long in coming. */
  late = $state(false);
  screen = $state<Screen>("eq");
  /** The screens shown since the page began: made when first shown, kept behind the shown one after. */
  made = $state<readonly Screen[]>([]);
  goal = $state.raw<Goal | null>(null);
  eq = $state<"opening" | "ready" | "failed">("opening");
  /** Why a screen couldn't open. */
  errors = $state<Partial<Record<Screen, string>>>({});
  log = "";

  #eqPage: EqPage | null = null;
  #kept: Record<string, JsonValue> = {};
  #keepers = new Map<string, () => JsonValue | undefined>();
  #before = new Set<() => void>();
  #hidden = false;
  /** The numbers of the app_state asked last, and of the newest one that is in. */
  #asked = 0;
  #newest = 0;
  /** Where the window goes as it opens: what it was made for, or the last `nav` before its first state. */
  #first: Nav | null = null;
  /** The screen saved, or on its way there. */
  #page = "";
  #save = newestLast<string>(
    (value) => call("app_set_ui", { key: "page", value }).catch((e: unknown) => this.say(wordsOf(e))),
    "",
  );
  #guideWaits = false;
  #waits = new Set<ReturnType<typeof setTimeout>>();
  #ended = false;
  /** What the window was opened with, and what was kept for its page, are in. */
  #begun = false;

  /** The first state, the snapshot of the page before this one, and the events from now on. Returns what ends it. */
  start(): () => void {
    // (nav first: one that comes while the page begins isn't lost, and the one it was opened with is in win_args)
    const offs = [
      on("nav", (n) => {
        if (this.loaded) this.go(n);
        else this.#first = n;
      }),
      on("switcher", () => void this.refresh()),
      on("offline", ({ offline }) => {
        if (this.app) this.app = { ...this.app, offline };
        else void this.refresh();
      }),
      on("hotkey-note", () => void this.refresh()),
      on("set-aside", () => void this.#notices()),
      on("window-hiding", () => this.#hiding()),
      on("quitting", () => void savesDone().then(() => tellAll("saves-done", null))),
    ];
    const shown = () => {
      if (!this.#hidden) return;
      this.#hidden = false;
      void this.refresh();
    };
    // (Rust shows the window in front, so its page gets the focus: the folder of Equalizer APO is tried again then)
    window.addEventListener("focus", shown);
    const late = setTimeout(() => (this.late = true), LATE_MS);
    void this.#open().finally(() => clearTimeout(late));
    return () => {
      this.#ended = true;
      clearTimeout(late);
      for (const off of offs) off();
      window.removeEventListener("focus", shown);
      for (const t of this.#waits) clearTimeout(t);
    };
  }

  /** The window opens. It can do without what it was opened with and without what the page before it kept, but not
   * without the app's state. */
  async #open(): Promise<void> {
    const without = (what: string) => (e: unknown) => {
      fault(what, e);
      return null;
    };
    const first = this.#ask(true).then(
      () => null,
      (e: unknown) => ({ e }),
    );
    const [args, kept] = await Promise.all([
      call("win_args").catch(without("Couldn't read what the window was opened with")),
      call("session_load").catch(without("Couldn't read what the page kept")),
    ]);
    const given = (args ?? {}) as { nav?: Nav; log?: string };
    this.log = given.log ?? "";
    this.#first ??= given.nav ?? null;
    if (kept && typeof kept === "object" && !Array.isArray(kept)) this.#kept = kept as Record<string, JsonValue>;
    this.#begun = true;
    const failed = await first;
    if (this.#ended) return;
    if (failed && !this.app) {
      fault("Couldn't open AutoEQ Studio", failed.e);
      this.error = wordsOf(failed.e);
      this.eq = "failed";
      void this.#notices();
    }
    this.#shows();
  }

  /** The app's first state is in: the window shows its screen. */
  #shows(): void {
    if (this.loaded || !this.#begun || !this.app) return;
    if (this.error !== null) {
      this.error = null;
      this.eq = "opening";
    }
    const { page } = this.app;
    this.#page ||= page;
    if (this.#first) this.go(this.#first);
    // (a tab clicked on the bar that shows without the state: the screen stays)
    else if (!this.made.length) this.show(isScreen(page) ? page : "eq", { remember: false });
    this.loaded = true;
    void this.#notices();
  }

  /** app_state asked: an answer counts unless a newer one is in already. */
  async #ask(probe: boolean): Promise<void> {
    const mine = ++this.#asked;
    const app = await call("app_state", { probe });
    if (this.#ended || mine < this.#newest) return;
    this.#newest = mine;
    this.app = app;
  }

  /** app_state again. Equalizer APO's folder is tried only while the window shows. */
  async refresh(): Promise<void> {
    await this.#ask(!this.#hidden).catch(() => {});
    this.#shows();
  }

  // -------------------------------------------------------------- the screens

  /** One screen shown, on a device or a profile of it. The screen shown last is saved, and nothing is drawn again for
   * it. */
  show(screen: Screen, o: { device?: string | null; profile?: string | null; remember?: boolean } = {}): void {
    this.screen = screen;
    if (!untrack(() => this.made).includes(screen)) this.made = [...untrack(() => this.made), screen];
    if (o.device || o.profile) this.goal = { screen, device: o.device ?? null, profile: o.profile ?? null };
    if (o.remember !== false && this.#page !== screen) {
      this.#page = screen;
      this.#save(screen);
    }
  }

  go(n: Nav): void {
    this.show(n.screen, { device: n.device, profile: n.profile });
  }

  /** The device or profile a `nav` asked for, once, for the screen that shows it. */
  takeGoal(screen: Screen): Goal | null {
    const goal = this.goal;
    if (goal?.screen !== screen) return null;
    this.goal = null;
    return goal;
  }

  name(screen: Screen): string {
    return SCREENS.find((s) => s.value === screen)?.text ?? screen;
  }

  /** A screen's code that can't be loaded, or a fault while it draws: said where it would be, with its details in
   * the log that the words there name. */
  failed(screen: Screen, e: unknown): void {
    fault(`Couldn't open ${this.name(screen)}`, e);
    if (this.#ended) return;
    this.errors = { ...this.errors, [screen]: wordsOf(e) };
    if (screen === "eq") this.eq = "failed";
  }

  /** A message of the main window, near the control you used last (lib\api\message.ts). */
  say(words: string, o: { ms?: number | null; undo?: () => void } = {}): void {
    void message(words, o);
  }

  // -------------------------------------------------------------- the banner and the compare bar

  /** The shown screen's banner: on Make an EQ its own (an EQ is on that can't play), and on Settings only what its own
   * card doesn't say. */
  readonly banner = $derived.by(() => {
    if (this.screen === "eq") return this.app?.eq_banner ?? null;
    const b = this.app?.banner;
    return !b || (this.screen === "settings" && !b.on_settings) ? null : b;
  });

  /** The banner's button; Set up is the Settings unit's window (setUp, below). */
  bannerAction(): void {
    const action = this.banner?.action;
    if (action === "setup") {
      this.setUp();
      return;
    }
    const what = action === "configurator" ? "configurator" : "config";
    const done = action === "download" ? call("open_url", { url: APO_PAGE }) : call("apo_open", { what });
    done.catch((e: unknown) => this.say(wordsOf(e)));
  }

  /** "Add AutoEQ Studio to APO": the window puts Set up here as it starts (onSetUp); without it Settings opens. */
  #setUp: (() => void) | null = null;
  onSetUp(open: () => void): void {
    this.#setUp = open;
  }
  setUp(): void {
    if (this.#setUp) this.#setUp();
    else this.show("settings");
  }

  compareBack(): void {
    call("sw_compare_toggle").catch((e: unknown) => this.say(wordsOf(e)));
  }

  // -------------------------------------------------------------- the boxes said once

  async #notices(): Promise<void> {
    const words = await call("notices_take").catch(() => []);
    for (const w of words) boxes.say(w);
  }

  // -------------------------------------------------------------- the snapshot

  /** `save` gives what the part `name` keeps when the page's web view goes (undefined: nothing new); asked as the
   * window hides. Returns what takes it out. */
  keep(name: string, save: () => JsonValue | undefined): () => void {
    this.#keepers.set(name, save);
    return () => {
      if (this.#keepers.get(name) === save) this.#keepers.delete(name);
    };
  }

  /** What the part `name` kept in the page before this one. */
  kept(name: string): JsonValue | undefined {
    return this.#kept[name];
  }

  /** fn runs as the window hides, before the page's parts are kept: it puts back what isn't the page's own. Returns what
   * takes it out. */
  beforeHiding(fn: () => void): () => void {
    this.#before.add(fn);
    return () => void this.#before.delete(fn);
  }

  #hiding(): void {
    for (const fn of this.#before) {
      try {
        fn();
      } catch (e) {
        fault("Couldn't put the page back before it hides", e); // (the parts are still kept)
      }
    }
    this.#hidden = true;
    // (a part not shown since the last time keeps what it had)
    const all = { ...this.#kept };
    for (const [name, save] of this.#keepers) {
      try {
        const v = save();
        if (v !== undefined) all[name] = v;
      } catch (e) {
        fault(`Couldn't keep the part ${name} for the page made again`, e); // (the others are still kept)
      }
    }
    this.#kept = all;
    call("session_save", all).catch((e: unknown) => fault("Couldn't keep what the page showed", e));
  }

  // -------------------------------------------------------------- Make an EQ opening, and its Guide

  eqReady(page: EqPage): void {
    this.#eqPage = page;
    this.eq = "ready";
  }

  /** Make an EQ can't open: its error itself, so the log has its details. */
  eqFailed(error: unknown): void {
    this.failed("eq", error);
  }

  /** fn once Make an EQ has opened, while it is the screen shown; `said` in a message meanwhile. Given up on another
   * screen, or when Make an EQ couldn't open (it says why where it would be). */
  whenEqOpens(fn: (page: EqPage) => void, said: string, givenUp: () => void = () => {}): void {
    this.#whenEqOpens(fn, said, givenUp, -Infinity);
  }

  #whenEqOpens(fn: (page: EqPage) => void, said: string, givenUp: () => void, saidAt: number): void {
    if (this.#ended || this.screen !== "eq" || this.eq === "failed") {
      givenUp();
      return;
    }
    if (this.eq === "ready" && this.#eqPage) {
      fn(this.#eqPage);
      return;
    }
    let at = saidAt;
    if (said && performance.now() - at >= EQ_WAIT_SAID_MS) {
      at = performance.now();
      this.say(said, { ms: EQ_WAIT_SAID_MS });
    }
    const t = setTimeout(() => {
      this.#waits.delete(t);
      this.#whenEqOpens(fn, said, givenUp, at);
    }, EQ_AGAIN_MS);
    this.#waits.add(t);
  }

  /** Make an EQ's Guide, once its screen has opened. One at a time: a click while it waits, or while it shows, starts
   * nothing more. */
  startGuide(): void {
    if (this.#guideWaits || this.#eqPage?.guideShows?.()) return;
    this.show("eq");
    this.#guideWaits = true;
    this.whenEqOpens(
      (page) => {
        this.#guideWaits = false;
        page.guide();
      },
      GUIDE_WAITS,
      () => {
        this.#guideWaits = false;
      },
    );
  }
}
