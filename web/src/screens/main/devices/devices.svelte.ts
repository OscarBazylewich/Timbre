// What Devices shows and does (ui\devices_screen.py): the list and the chosen device's card as sw_devices gives them,
// the EQ chosen at once, Remove and a profile's ✕ with their Undo, and Equalizer APO's line with Check again. The
// words and the states are Rust's; which device is chosen, and what has the focus after a redraw, are the page's.

import { tick } from "svelte";
import { call } from "../../../lib/api";
import { fault } from "../../../lib/api/faults";
import type { AddToDevice } from "../../../lib/api/types/AddToDevice.gen";
import type { CheckLine } from "../../../lib/api/types/CheckLine.gen";
import type { DeviceCard } from "../../../lib/api/types/DeviceCard.gen";
import type { DevicesView } from "../../../lib/api/types/DevicesView.gen";
import type { Removed } from "../../../lib/api/types/Removed.gen";
import { askText, inView, tell } from "../../../lib/ui";
import { importFiles } from "../profiles/import";
import { askProfileName } from "../profiles/rename";
import { wordsOf, type Shell } from "../shell.svelte";
import { redraws, type Redraws } from "./redraws";

export const CHECKING = "Checking Equalizer APO…";
/** An answer Rust kept comes sooner than this: the line then never says that it is checking (ms). */
export const SOON_MS = 150;

/** The device list's width at first, its least, and the least the card keeps (px). */
export const LIST_WIDTH = 332;
export const LIST_LEAST = 260;
export const CARD_LEAST = 340;

/** The control of the card that has the focus, by its data-guide name (null: none of the card's). */
function placeIn(card: HTMLElement | undefined): string | null {
  const f = document.activeElement;
  return f instanceof HTMLElement && card?.contains(f) ? (f.dataset.guide ?? null) : null;
}

/** The control the card gives the focus after a redraw took the one at `place` away: the row now in its row's place,
 * else the last row, else Add a profile. */
export function nextPlace(place: string, before: readonly string[], now: readonly string[]): string {
  const colon = place.indexOf(":");
  const at = colon < 0 ? -1 : before.indexOf(place.slice(colon + 1));
  return at >= 0 && now.length ? `${place.slice(0, colon)}:${now[Math.min(at, now.length - 1)]}` : "dev-add";
}

const idsOf = (card: DeviceCard | null | undefined) => card?.profiles.map((p) => p.id) ?? [];

export class Devices {
  view = $state.raw<DevicesView | null>(null);
  /** The device chosen in the list. */
  chosen = $state<string | null>(null);
  /** Why the devices couldn't be read (before the first answer only). */
  error = $state<string | null>(null);
  width = $state(LIST_WIDTH);
  /** The parts that take the focus. */
  listEl = $state<HTMLElement>();
  cardEl = $state<HTMLElement>();
  removeEl = $state<HTMLButtonElement>();
  checkEl = $state<HTMLButtonElement>();

  #line = $state.raw<CheckLine | null>(null);
  #checking = $state(false);
  /** The EQ just chosen, until the card with it is in. */
  #wanted = $state.raw<{ key: string; profile: string | null } | null>(null);

  readonly card = $derived(this.view?.card ?? null);
  /** The profile that is on (null: Off). */
  readonly active = $derived.by(() => {
    if (this.#wanted && this.#wanted.key === this.card?.key) return this.#wanted.profile;
    return this.card?.profiles.find((p) => p.on)?.id ?? null;
  });
  /** The line "does the EQ apply?" (null: nothing to say yet). */
  readonly line = $derived<CheckLine | null>(
    this.#checking ? { words: CHECKING, look: "muted", answer: "" } : this.#line,
  );

  #shell: Shell;
  #shown = false;
  #redraws: Redraws | null = null;
  #ended = false;
  #asked = 0;
  #newest = 0;
  /** A removal, or its Undo, is on its way: it draws the list itself, on the right row. */
  #held = false;
  #checks = 0;
  #lineOf: string | null = null;
  #soon: ReturnType<typeof setTimeout> | undefined;
  /** The changes, one after the other in the order they were made. */
  #changes: Promise<unknown> = Promise.resolve();

  constructor(shell: Shell) {
    this.#shell = shell;
  }

  start(): () => void {
    const kept = this.#shell.kept("devices") as { chosen?: string; width?: number } | undefined;
    this.chosen = this.#shell.takeGoal("devices")?.device ?? kept?.chosen ?? null;
    if (typeof kept?.width === "number") this.width = kept.width;
    const forget = this.#shell.keep("devices", () => ({ chosen: this.chosen, width: this.width }));
    this.#redraws = redraws(() => void this.refresh());
    void this.refresh();
    return () => {
      this.#ended = true;
      clearTimeout(this.#soon);
      this.#redraws?.stop();
      forget();
    };
  }

  /** Devices is the screen shown, or behind another: Equalizer APO is asked only for the line in sight. */
  shows(shown: boolean): void {
    this.#shown = shown;
    if (shown) void this.check();
  }

  // -------------------------------------------------------------- the list and the card

  choose(key: string): void {
    if (key === this.chosen) return;
    this.chosen = key;
    void this.refresh();
  }

  async refresh(): Promise<void> {
    if (this.#held) return;
    const key = this.chosen;
    const mine = ++this.#asked;
    let view: DevicesView;
    try {
      view = await call("sw_devices", key === null ? {} : { key });
    } catch (e) {
      fault("Couldn't read the devices", e);
      if (!this.view) this.error = wordsOf(e);
      return;
    }
    // (another device chosen meanwhile: its own answer is on its way)
    if (this.#ended || this.#held || mine < this.#newest || key !== this.chosen) return;
    this.#newest = mine;
    const place = placeIn(this.cardEl);
    const before = idsOf(this.card);
    this.error = null;
    this.view = view;
    this.chosen = view.chosen;
    await tick();
    if (place !== null && !this.cardEl?.contains(document.activeElement)) {
      this.#focus(nextPlace(place, before, idsOf(view.card)));
    }
    void this.check();
  }

  #focus(place: string): void {
    const controls = this.cardEl?.querySelectorAll<HTMLElement>("[data-guide]") ?? [];
    const to = [...controls].find((c) => c.dataset.guide === place);
    if (!to) {
      this.listEl?.focus();
      return;
    }
    // (in view already: the card stays where it is, without room made for the focus ring)
    const [row, card] = [to.getBoundingClientRect(), this.cardEl!.getBoundingClientRect()];
    to.focus({ preventScroll: row.top >= card.top && row.bottom <= card.bottom });
  }

  /** `change` after the ones before it; what went wrong is said, and the screen shows what is so now. */
  #do<T>(change: () => Promise<T>): Promise<T | null> {
    const done = this.#changes.then(change).catch((e: unknown) => {
      this.#shell.say(wordsOf(e));
      return null;
    });
    this.#changes = done;
    return done;
  }

  /** A profile's round button, or Off (null): the device's EQ, at once. */
  async setEq(profile: string | null): Promise<void> {
    const key = this.card?.key;
    if (key === undefined || profile === this.active) return;
    const wanted = { key, profile };
    this.#wanted = wanted;
    await this.#do(async () => {
      // (another one chosen on the same device meanwhile: that one is next)
      if (this.#wanted !== wanted && this.#wanted?.key === key) return;
      await call("sw_set_active", profile === null ? { key } : { key, profile });
    });
    if (this.#wanted !== wanted) return;
    await this.refresh();
    if (this.#wanted === wanted) this.#wanted = null;
  }

  // -------------------------------------------------------------- the device: its name, Remove

  async rename(): Promise<void> {
    const card = this.card;
    if (!card) return;
    const name = await askText({
      title: "Rename the device",
      label: "Your name for this device",
      text: card.nickname ?? "",
      verb: "Rename",
      placeholder: card.label,
      note: "Leave blank to use the Windows name",
    });
    if (name === null) return;
    await this.#do(() => call("sw_rename_device", { key: card.key, name }));
    await this.refresh();
  }

  /** Remove: the list then has the row in the same place (or the last one) and the focus. A connected device stays,
   * and a bubble at Remove says why. */
  async remove(): Promise<void> {
    const [card, rows] = [this.card, this.view?.rows ?? []];
    if (!card || this.#held) return;
    this.#held = true;
    const at = rows.findIndex((r) => r.key === card.key);
    const done = await this.#do(() => call("sw_remove_device", { key: card.key }));
    const undo = done?.undo;
    if (undo) {
      const rest = rows.filter((r) => r.key !== card.key);
      this.chosen = rest[Math.min(at, rest.length - 1)]?.key ?? null;
    }
    this.#held = false;
    await this.refresh();
    if (undo) {
      this.listEl?.focus();
      this.#shell.say(done.words ?? "", { undo: () => void this.#restore(undo) });
    } else if (done?.refused && this.chosen === card.key) {
      tell(this.removeEl ?? null, done.refused);
    }
  }

  async #restore(undo: Removed): Promise<void> {
    this.#held = true;
    const words = await this.#do(() => call("sw_restore_device", { undo }));
    this.chosen = undo.key;
    this.#held = false;
    await this.refresh();
    if (words) this.#shell.say(words);
  }

  // -------------------------------------------------------------- its profiles

  async add(id: string): Promise<void> {
    const key = this.card?.key;
    if (key === undefined) return;
    await this.#do(() => call("sw_add_to_device", { key, id, switch_on: true }));
    await this.refresh();
  }

  async importHere(): Promise<void> {
    const key = this.card?.key;
    if (key === undefined) return;
    await importFiles(this.#shell, key);
    await this.refresh();
  }

  async renameProfile(id: string, was: string): Promise<void> {
    const name = await askProfileName(was);
    if (name === null) return;
    await this.#do(() => call("sw_rename_profile", { id, name }));
    await this.refresh();
  }

  /** A profile's ✕: off this device; it stays in Profiles. */
  async takeOff(id: string): Promise<void> {
    const key = this.card?.key;
    if (key === undefined) return;
    const done = await this.#do(() => call("sw_remove_from_device", { key, id }));
    await this.refresh();
    if (done) this.#shell.say(done.words, { undo: () => void this.#putBack(done.undo) });
  }

  async #putBack(undo: AddToDevice): Promise<void> {
    const words = await this.#do(() => call("sw_add_to_device", undo));
    await this.refresh();
    if (words) this.#shell.say(words);
  }

  openConfigurator(): void {
    call("apo_open", { what: "configurator" }).catch((e: unknown) => this.#shell.say(wordsOf(e)));
  }

  // -------------------------------------------------------------- does the EQ apply?

  /** The line, asked again after each redraw: Rust asks Equalizer APO only when something the answer depends on
   * changed. `again` (Check again): asked now, and all of the answer said. */
  async check(again = false): Promise<void> {
    const card = this.card;
    if (!again && (!this.#shown || this.#redraws?.hidden())) return;
    const mine = ++this.#checks;
    clearTimeout(this.#soon);
    if (!card?.check) {
      this.#checking = false;
      this.#line = null;
      return;
    }
    const { key, name } = card;
    if (this.#lineOf !== key) {
      this.#lineOf = key;
      this.#line = null;
      this.#checking = false;
    }
    if (again) this.#checking = true;
    else if (!this.#checking) this.#soon = setTimeout(() => (this.#checking = true), SOON_MS);
    let line: CheckLine;
    let known = true;
    try {
      line = await call("sw_check", again ? { key, force: true } : { key });
    } catch (e) {
      known = false;
      line = { words: wordsOf(e), look: "muted", answer: wordsOf(e) };
    }
    if (this.#ended) return;
    if (mine === this.#checks) {
      clearTimeout(this.#soon);
      this.#checking = false;
      if (known || !again) this.#line = line;
      else void this.check();
    }
    if (again) await this.#sayAnswer(key, name, line.answer);
  }

  /** All of the answer, in a bubble at Check again. It can come up to a minute later: with the device's card out of
   * sight by then, the window's message says it, with the device's name. */
  async #sayAnswer(key: string, name: string, answer: string): Promise<void> {
    await tick();
    const button = this.#shown && this.chosen === key ? this.checkEl : undefined;
    if (button && inView(button)) tell(button, answer);
    else this.#shell.say(`${name}: ${answer}`);
  }
}
