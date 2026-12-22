// What a page still has to save when a backup is put back or your files get another folder: saved first, so it is in the
// copy of how things were, and never written over what was put back. A part that saves a little after a change (Make an
// EQ's settings, History, Listen's EQs, an edit of an EQ that plays) gives its save here.

import { fault } from "../../../lib/api/faults";

const waiting = new Set<() => unknown>();

/** `save`: saves what the part still waits with, now, and answers when none of its saves is under way. Returns what
 * takes it out. */
export function savesWait(save: () => unknown): () => void {
  waiting.add(save);
  return () => void waiting.delete(save);
}

/** A save on its way: waited for until it has ended. */
export function saving(save: Promise<unknown>): void {
  const done = savesWait(() => save);
  save.then(done, done);
}

/** Every waiting save done, those that began meanwhile too. One that fails is logged and holds nothing up. */
export async function savesDone(): Promise<void> {
  const asked = new Set<() => unknown>();
  for (let now = [...waiting]; now.length; now = [...waiting].filter((save) => !asked.has(save))) {
    await Promise.all(
      now.map(async (save) => {
        asked.add(save);
        try {
          await save();
        } catch (e) {
          fault("Couldn't save what waited", e);
        }
      }),
    );
  }
}
