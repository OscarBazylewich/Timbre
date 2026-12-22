// Listen (EW-L): the bar and Your EQs to compare, which share one state: listenOf(eq).
//
// For the other units:
// - listenOf(eq).card = () => ({ n, mode, edited, engine }) for the EQ on the card (null: not known), from the EQs made
//   (screens\eq\method\runs.svelte.ts): "Selected EQ (#3, edited)", "#3: Best fit, 10 filters (edited)".
// - listenOf(eq).compared.addSelected(button): Your result's Keep to compare; compared.add(name, filters, note, { engine,
//   at, say }): any other EQ (History's).
// - For a demo of the Guide: the parts are found by their data-guide names; versions.kept() and sound.source tell how
//   the card is.

import { untrack } from "svelte";
import type { JsonValue } from "../../../lib/api/types/JsonValue.gen";
import type { ListenChoices } from "../../../lib/api/types/ListenChoices.gen";
import { editingOf } from "../filters/editing.svelte";
import type { MakeEq } from "../layout/eq.svelte";
import { Compared, type Card } from "./compared.svelte";
import { Sound, type KeptSound } from "./sound.svelte";
import { Versions, type KeptVersions } from "./versions.svelte";

export type { Card } from "./compared.svelte";

export class Listen {
  readonly eq: MakeEq;
  readonly compared: Compared;
  readonly versions: Versions;
  readonly sound: Sound;
  card = $state.raw<(() => Card | null) | null>(null);

  constructor(eq: MakeEq) {
    this.eq = eq;
    editingOf(eq); // (made here: a $derived may not make its state)
    const { kept, ui } = untrack(() => ({
      kept: eq.shell.kept("eq-listen") as unknown as { sound: KeptSound; versions: KeptVersions } | undefined,
      ui: eq.shell.app.ui.listen as ListenChoices | undefined,
    }));
    const card = () => this.#now();
    this.compared = new Compared(eq, card);
    this.versions = new Versions(eq, card, this.compared, kept?.versions ?? null);
    const heard = () => ({ versions: this.versions.heard(), chosen: this.versions.active });
    this.sound = new Sound(eq, heard, ui, kept?.sound ?? null);
  }

  /** The EQ on the card; what isn't told of it is known from its name (an EQ begun by hand) and its edits. */
  #now(): Card | null {
    const { shown } = this.eq;
    if (!shown) return null;
    const told = this.card?.();
    if (told) return told;
    const byHand = /^(manual#|profile:)/.test(shown.id);
    return { mode: byHand ? "manual" : undefined, edited: editingOf(this.eq).edited };
  }

  #told = { what: "", active: "" };
  /** Rust hears what the page does: other versions (or another EQ shown), or another one chosen. Edits of the EQ shown
   * reach it by themselves (eq_edit). */
  follow(): void {
    const { keys, active } = this.versions;
    const what = `${keys} ${this.eq.shown?.id}`;
    if (what !== this.#told.what) this.sound.tell({ versions: this.versions.heard(), chosen: active });
    else if (active !== this.#told.active) this.sound.tell({ chosen: active });
    this.#told = { what, active };
  }

  /** The versions as they are now: Rust answers with their levels. */
  versionsAgain(): void {
    this.sound.tell({ versions: this.versions.heard() });
  }

  /** What the page keeps while its web view is gone. Returns what ends it. */
  keep(): () => void {
    const kept = () => ({ sound: this.sound.kept(), versions: this.versions.kept() }) as unknown as JsonValue;
    return this.eq.shell.keep("eq-listen", kept);
  }
}

const all = new WeakMap<MakeEq, Listen>();

export function listenOf(eq: MakeEq): Listen {
  let listen = all.get(eq);
  if (!listen) all.set(eq, (listen = new Listen(eq)));
  return listen;
}
