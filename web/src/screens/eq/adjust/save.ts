// Save as a target: the target as adjusted becomes one of your own, in use, with the adjustments back at 0; its Undo
// puts both back.

import { call } from "../../../lib/api";
import { boxes } from "../../main/boxes.svelte";
import { words, type MakeEq } from "../layout/eq.svelte";
import { stem } from "../layout/files";
import { filesOf, withValue, type Settings } from "../layout/settings";

export const SAVE = "Save as a target";

export async function saveTarget(eq: MakeEq, name: string): Promise<void> {
  try {
    await eq.saved();
    const answer = await call("target_save", { name, settings: eq.settings });
    void eq.take(answer);
    eq.set({ target_adjust: answer.settings.target_adjust });
    eq.say(`Saved “${stem(answer.name)}” as your active target`, {
      undo: () => void undo(eq, answer.name, answer.before),
    });
  } catch (e) {
    boxes.say(words(e), SAVE);
  }
}

async function undo(eq: MakeEq, name: string, before: Settings): Promise<void> {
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
