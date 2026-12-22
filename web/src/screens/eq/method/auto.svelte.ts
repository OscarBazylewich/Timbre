// The automatic settings (eq_page_graph.py's load_analysis and refresh_auto): what the EQ has to do for the curves
// shown, the values that fill Settings for them (never one you set yourself), and what a calculation will try.

import { untrack } from "svelte";
import { call } from "../../../lib/api";
import type { Analysis } from "../../../lib/api/types/Analysis.gen";
import type { AutoResult } from "../../../lib/api/types/AutoResult.gen";
import { words, type MakeEq } from "../layout/eq.svelte";
import { valueAt, type Settings } from "../layout/settings";
import { changesOf, read, same } from "./paths";

/** How long after a change of the settings they are worked out again (ms). */
export const AGAIN_MS = 150;
/** An error's length in Settings to try: whole in its tooltip. */
const SAID = 60;

const joined = (parts: (string | false)[]) => parts.filter(Boolean).join(" · ");

export class Auto {
  readonly eq: MakeEq;
  answer = $state.raw<AutoResult | null>(null);
  error = $state("");
  analysis: Analysis | null = null;

  /** Settings to try: its line, and the whole of it. */
  readonly line = $derived.by(() => {
    if (this.error) return this.error.length > SAID ? `${this.error.slice(0, SAID - 1).trimEnd()}…` : this.error;
    return joined([this.answer?.short ?? "", this.answer?.time ?? ""]);
  });
  readonly tooltip = $derived.by(() => {
    if (this.error) return this.error;
    const { search = "", time = "" } = this.answer ?? {};
    return joined([search, time && `Est. time: ${time}`]);
  });

  /** The settings that need no new values: the first ones (their curves ask), and those the values went into. */
  #written: Settings | null;
  #asked = 0;
  #now: Promise<void> | null = null;
  #analysed = 0;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #ended = false;

  constructor(eq: MakeEq) {
    this.eq = eq;
    this.#written = untrack(() => eq.settings);
  }

  end(): void {
    this.#ended = true;
    clearTimeout(this.#timer);
  }

  /** Other curves, or none. */
  async curvesChanged(): Promise<void> {
    const mine = ++this.#analysed;
    const { curves, settings } = this.eq;
    const analysis = curves ? await call("eq_analysis", { settings }).catch(() => null) : null;
    if (this.#ended || mine !== this.#analysed) return;
    this.analysis = analysis;
    await this.ask();
  }

  settingsChanged(): void {
    const mine = this.eq.settings === this.#written;
    this.#written = null; // (an Undo can put the same ones back later)
    if (mine) return;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.ask(), AGAIN_MS);
  }

  /** Works the values out for the settings now. False: the settings changed or it was asked again
   * meanwhile, and the answer was dropped. */
  async ask(): Promise<boolean> {
    clearTimeout(this.#timer);
    const mine = ++this.#asked;
    const { settings } = this.eq;
    let [answer, error]: [AutoResult | null, string] = [null, ""];
    try {
      answer = await call("eq_auto", { settings, analysis: this.analysis });
    } catch (e) {
      error = words(e);
    }
    if (this.#ended) return true;
    if (mine !== this.#asked || settings !== this.eq.settings) return false;
    this.error = error;
    if (answer) {
      this.answer = answer;
      this.#fill(answer);
    }
    return true;
  }

  /** The values for exactly the settings now. All who wait for them wait for one asking: two would each drop the
   * other's answer and ask again, without end. */
  now(): Promise<void> {
    this.#now ??= this.#untilNow().finally(() => (this.#now = null));
    return this.#now;
  }

  async #untilNow(): Promise<void> {
    while (!(await this.ask()));
  }

  #fill({ values }: AutoResult): void {
    const { settings } = this.eq;
    if (valueAt(settings, "auto.enabled") !== true) return;
    const mine = (valueAt(settings, "auto.manual") as string[] | undefined) ?? [];
    const moved = Object.entries(values).filter(([p, v]) => !mine.includes(p) && !same(read(settings, p), v));
    if (!moved.length) return;
    this.eq.set(changesOf(settings, Object.fromEntries(moved)));
    this.#written = this.eq.settings;
  }
}
