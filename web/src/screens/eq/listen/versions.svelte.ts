// The versions to hear (EW-L14 to L22): EQ off, the Selected EQ, each EQ to compare; which one is heard; and the blind
// test, which shows them in a random order as A, B, C… until you pick the one that sounds best.

import type { Version as Heard } from "../../../lib/api/types/Version.gen";
import type { MakeEq } from "../layout/eq.svelte";
import type { Card, Compared } from "./compared.svelte";
import { colourOf, heard, signature } from "./pins";

export interface Version {
  key: string;
  label: string;
  /** its curve's colour on the graph */
  mark: string;
}

/** What the page keeps of them while its web view is gone. */
export interface KeptVersions {
  keys: string;
  active: string;
  picked: boolean;
  order: string[] | null;
  revealed: boolean;
  picks: [string, number][];
  rounds: number;
  said: string;
}

export const letter = (i: number): string => String.fromCharCode(65 + i);

function shuffled(keys: readonly string[]): string[] {
  const out = [...keys];
  for (let i = out.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [out[i], out[j]] = [out[j], out[i]];
  }
  return out;
}

export class Versions {
  readonly eq: MakeEq;
  readonly #card: () => Card | null;
  readonly #compared: Compared;

  readonly all: readonly Version[] = $derived.by(() => {
    const out: Version[] = [{ key: "off", label: "EQ off", mark: "var(--g-meas)" }];
    const card = this.#card();
    if (card) {
      const what = card.mode === "manual" ? "manual" : card.n === undefined ? "" : `#${card.n}`;
      // (an EQ made by hand is always edited; said at its first filter, the word made the bar jump to two lines)
      const edited = card.edited && card.mode !== "manual";
      const about = [what, edited ? "edited" : ""].filter(Boolean).join(", ");
      out.push({ key: "sel", label: `Selected EQ${about && ` (${about})`}`, mark: "var(--g-with)" });
    }
    return [...out, ...this.#compared.list.map((p) => ({ key: p.key, label: p.name, mark: colourOf(p) }))];
  });
  /** Their keys: a change of them is a change of what there is to hear. */
  readonly keys = $derived(this.all.map((v) => v.key).join(" "));

  /** The version heard. */
  active = $state("sel");
  /** You chose one: a new result doesn't. */
  picked = false;

  /** The blind test's order (null: none runs), and whether its names show. */
  order = $state.raw<readonly string[] | null>(null);
  revealed = $state(false);
  /** The line of the pick. */
  said = $state("");
  #picks = new Map<string, number>();
  #rounds = 0;
  /** What was kept, until the versions it was about are here again. */
  #before: KeptVersions | null;

  /** The test, and the version heard, as Listen draws them: a demo of the Guide's in place of yours. */
  readonly seen = $derived.by((): Pick<Versions, "order" | "revealed" | "said" | "active"> => this.eq.guided?.versions ?? this);

  readonly hidden = $derived(this.seen.order !== null && !this.seen.revealed);
  /** As the buttons show them. */
  readonly row = $derived.by(() => {
    const { all } = this;
    const { order } = this.seen;
    return order ? order.flatMap((key) => all.find((v) => v.key === key) ?? []) : all;
  });

  constructor(eq: MakeEq, card: () => Card | null, compared: Compared, before: KeptVersions | null) {
    this.eq = eq;
    this.#card = card;
    this.#compared = compared;
    this.#before = before;
  }

  /** As a button names it: "EQ off", "B", "B = EQ off". */
  name(v: Version, i: number): string {
    if (!this.seen.order) return v.label;
    return this.seen.revealed ? `${letter(i)} = ${v.label}` : letter(i);
  }

  /** Other versions than before: the Selected EQ is heard until you choose one yourself, and a blind test goes on with
   * the versions there are. */
  changed(): void {
    const keys = this.keys.split(" ");
    if (this.#before?.keys === this.keys) {
      this.#restore(this.#before);
      return;
    }
    const sel = keys.includes("sel");
    if (!keys.includes(this.active) || (!this.picked && sel)) this.active = sel ? "sel" : "off";
    if (!this.order) return;
    const tested = this.#tested();
    if (this.order.toSorted().join(" ") === tested.toSorted().join(" ")) return;
    if (tested.length < 2) {
      this.endBlind();
      return;
    }
    this.#mix();
    if (!tested.includes(this.active)) this.active = this.order[0];
    this.#picks = new Map([...this.#picks].filter(([key]) => keys.includes(key)));
  }

  choose(key: string): void {
    if (!this.all.some((v) => v.key === key)) return;
    this.active = key;
    this.picked = true;
    this.#before = null;
  }

  // ---------------------------------------------------------------- the blind test

  /** The keys of the versions that a blind test mixes: no two that play the same, as a pick between them says nothing.
   * The first of them stays: EQ off for a Selected EQ with no filter on, the Selected EQ for the one just kept to compare. */
  #tested(): string[] {
    const seen = new Set<string>();
    return this.heard()
      .filter(({ filters }) => {
        const plays = signature(heard(filters));
        return !seen.has(plays) && seen.add(plays);
      })
      .map(({ key }) => key);
  }

  #mix(): void {
    this.order = shuffled(this.#tested());
    this.revealed = false;
    this.said = ""; // (it named the letters of the order before)
  }

  /** False: there is nothing to compare. */
  beginBlind(): boolean {
    this.#picks = new Map();
    this.#rounds = 0;
    return this.again();
  }

  /** The next round. False: there is nothing to compare any more (every filter was turned off, say), and the test ends. */
  again(): boolean {
    if (this.#tested().length < 2) {
      this.endBlind();
      return false;
    }
    this.#mix();
    this.choose(this.order![0]);
    return true;
  }

  /** This one sounds best: the version heard is this round's pick. */
  pick(): void {
    const { order, active } = this;
    if (!order || this.revealed || !order.includes(active)) return;
    const nameOf = (key: string) => this.all.find((v) => v.key === key)?.label;
    this.#rounds++;
    this.#picks.set(active, (this.#picks.get(active) ?? 0) + 1);
    this.revealed = true;
    const counts = [...this.#picks]
      .sort((a, b) => b[1] - a[1])
      .filter(([key]) => nameOf(key))
      .map(([key, n]) => `${nameOf(key)}: ${n} of ${this.#rounds} rounds`);
    const picked = `You picked ${letter(order.indexOf(active))} = ${nameOf(active)}`;
    this.said = this.#rounds > 1 ? [picked, ...counts].join(" · ") : picked;
  }

  endBlind(): void {
    if (!this.order) return;
    this.order = null;
    this.revealed = false;
    this.said = "";
  }

  // ---------------------------------------------------------------- for Rust, and for the page made again

  /** Each version with its filters. */
  heard(): Heard[] {
    const filters = new Map(this.#compared.list.map((p) => [p.key, p.filters]));
    if (this.eq.shown) filters.set("sel", this.eq.shown.filters);
    return this.all.map(({ key }) => ({ key, filters: [...(filters.get(key) ?? [])] }));
  }

  kept(): KeptVersions {
    const { keys, active, picked, order, revealed, said } = this;
    return { keys, active, picked, order: order && [...order], revealed, picks: [...this.#picks], rounds: this.#rounds, said };
  }

  #restore(k: KeptVersions): void {
    this.#before = null;
    [this.active, this.picked, this.order, this.revealed, this.said] = [k.active, k.picked, k.order, k.revealed, k.said];
    [this.#picks, this.#rounds] = [new Map(k.picks), k.rounds];
  }
}
