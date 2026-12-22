// Your files' folder: Change (SH-SE-13) and the move offered at Make an EQ's first opening (EW-Y01 to 04). The words are
// lib\forms\your-files.ts's.

import { open } from "@tauri-apps/plugin-dialog";
import { call } from "../../../lib/api";
import type { Moved } from "../../../lib/api/types/Moved.gen";
import { TITLE, movedWords, moveWords, offerWords, useWords } from "../../../lib/forms/your-files";
import { wordsOf, type Shell } from "../shell.svelte";
import { restart, windowCloses } from "./restart";
import { savesDone } from "./saves";
import { question, Talk, told } from "./talk.svelte";

const notAll = (why: string) =>
  `Couldn't move all files (${why}). You'll be prompted for the remaining files next time AutoEQ Studio starts.`;

/** A folder chosen in Windows' picker; one that can't hold your files is said, and the picker comes again there. */
async function choose(talk: Talk, start: string): Promise<string | null> {
  for (;;) {
    talk.close();
    const folder = await open({
      directory: true,
      title: "Select a folder for your AutoEQ Studio files",
      defaultPath: start,
    });
    if (!folder) return null;
    const why = await call("files_folder_check", { folder });
    if (!why) return folder;
    await talk.say(told(TITLE, why));
    start = folder;
  }
}

async function sayMoved(talk: Talk, moved: Moved, folder: string): Promise<void> {
  if (moved.moved || moved.renamed) {
    await talk.say(told(TITLE, movedWords(moved.moved, moved.renamed, folder, moved.highest)));
  }
}

export async function changeFolder(shell: Shell): Promise<void> {
  const talk = new Talk();
  try {
    if (await change(shell, talk)) {
      await restart(talk);
      return;
    }
  } catch (e) {
    await talk.say(told(TITLE, wordsOf(e)));
  }
  talk.close();
}

/** Change's questions and the move. Answers true when the app has to start again. */
async function change(shell: Shell, talk: Talk): Promise<boolean> {
  const folder = await choose(talk, shell.app.files_folder);
  if (!folder) return false;
  const { same, count } = await call("files_folder_count", { folder });
  if (same) return false;
  const [lead, words] = moveWords(count, folder);
  const answer = await talk.say(
    count
      ? {
          title: TITLE,
          lead,
          words,
          buttons: [
            { text: "Cancel", value: "cancel" },
            { text: "Use it and do not move them", value: "use" },
            { text: "Move and start again", value: "move" },
          ],
          cancel: "cancel",
          width: 520,
        }
      : question(TITLE, useWords(folder)),
  );
  if (answer === "cancel" || answer === "no") return false;
  await savesDone();
  const done = await call("files_folder_change", { folder, move: answer === "move" });
  if (done.restart) await sayMoved(talk, done.moved, done.folder);
  return done.restart;
}

/** Make an EQ's first opening asks this before it loads (W4): the files of an older copy moved into your files' folder,
 * or into one you choose, after which the app starts again. Answers false while it does, so nothing loads then. */
export async function offerMove(documents: string): Promise<boolean> {
  const { offer, folder, places, count } = await call("files_old_places");
  if (!offer) return true;
  const talk = new Talk();
  const [lead, words] = offerWords(folder, count, places);
  const answer = await talk.say({
    title: TITLE,
    lead,
    words,
    buttons: [
      { text: "Not at this time", value: "later" },
      { text: "Select a different folder", value: "other" },
      { text: "Move them", value: "move" },
    ],
    cancel: "later",
    width: 520,
  });
  let again = false;
  // (once the folder is changed, a box can't hold the restart up past the window's close: the page goes 30 s later)
  let closed: Promise<unknown> = new Promise(() => {});
  try {
    const other = answer === "other" ? await choose(talk, documents) : null;
    if (answer === "move" || other) {
      // (the folder is yours before the move: files of a move that stops halfway are then in a folder the app reads)
      if (other) {
        again = (await call("files_folder_change", { folder: other, move: false })).restart;
        if (again) closed = windowCloses();
      }
      const to = other ? { folder: other } : {};
      const done = await call("files_move_old", { choice: "move", ...to }).catch((e: unknown) => {
        throw new Error(notAll(wordsOf(e)));
      });
      await Promise.race([sayMoved(talk, done, done.folder), closed]);
    }
  } catch (e) {
    await Promise.race([talk.say(told(TITLE, wordsOf(e))), closed]);
  }
  if (again) {
    await restart(talk);
    return false;
  }
  talk.close();
  return true;
}
