// What Adjust the target asks of Make an EQ (screens\adjust): its values into the settings, the target as adjusted
// saved as one of your own, and that undone. Its window hears of every other change of the values.

import { call } from "../../../lib/api";
import { boxes } from "../../main/boxes.svelte";
import { onAsk, tellNews, type Asked, type Values } from "../../adjust/talk";
import { words, type MakeEq } from "../layout/eq.svelte";
import { filesOf, valueAt, withValue, type Settings } from "../layout/settings";

export class Adjusted {
  readonly eq: MakeEq;
  /** The values its window has. */
  #known: unknown;
  #saved: { name: string; before: Settings } | null = null;
  #turn: Promise<void> = Promise.resolve();
  #off: () => void;

  constructor(eq: MakeEq, now: Settings) {
    this.eq = eq;
    this.#known = valueAt(now, "target_adjust");
    // (one at a time: a value set just before Save as a target is in it)
    this.#off = onAsk((what) => (this.#turn = this.#turn.then(() => this.#do(what))));
  }

  end(): void {
    this.#off();
  }

  settingsChanged(): void {
    const values = this.eq.setting("target_adjust");
    if (values === this.#known) return;
    this.#known = values;
    tellNews({ values: values as Values });
  }

  async #do(what: Asked): Promise<void> {
    if (what.do === "set") {
      this.#known = what.values;
      this.eq.set({ target_adjust: what.values });
    } else if (what.do === "save") await this.#save(what.name);
    else await this.#undo();
  }

  async #save(name: string): Promise<void> {
    const { eq } = this;
    try {
      await eq.saved();
      const answer = await call("target_save", { name, settings: eq.settings });
      this.#saved = { name: answer.name, before: answer.before };
      void eq.take(answer);
      eq.set({ target_adjust: answer.settings.target_adjust });
      tellNews({ saved: answer.name });
    } catch (e) {
      tellNews({ error: words(e) });
    }
  }

  async #undo(): Promise<void> {
    const { eq } = this;
    if (!this.#saved) return;
    const { name, before } = this.#saved;
    this.#saved = null;
    const files = { ...filesOf(eq.settings), active_target: filesOf(before).active_target };
    const settings = withValue(withValue(eq.settings, "files", files), "target_adjust", before.target_adjust);
    try {
      await eq.saved();
      const { inputs } = await call("files_remove", { kind: "target", names: [name], settings });
      void eq.take({ settings, inputs });
      eq.set({ target_adjust: before.target_adjust });
    } catch (e) {
      boxes.say(words(e), "Undo");
    }
  }
}
