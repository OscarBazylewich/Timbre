// Your files still where an older copy kept them: their move is offered before Make an EQ opens, so it opens with them
// (your_files.py's offer_move). Turned down, it is offered again at the app's next start.

import { open } from "@tauri-apps/plugin-dialog";
import { mount, unmount } from "svelte";
import { call } from "../../../lib/api";
import { fault } from "../../../lib/api/faults";
import { movedWords, offerWords, TITLE } from "../../../lib/forms/your-files";
import type { Shell } from "../../main/shell.svelte";
import Ask from "./Ask.svelte";
import { words } from "./eq.svelte";

/** The number of the answer pressed. */
function ask(o: { main?: string; rest: string; answers: readonly string[] }): Promise<number> {
  return new Promise((resolve) => {
    const box = mount(Ask, {
      target: document.body,
      props: {
        title: TITLE,
        ...o,
        onanswer: (n: number) => {
          void unmount(box);
          resolve(n);
        },
      },
    });
  });
}

const tell = (rest: string): Promise<number> => ask({ rest, answers: ["OK"] });

/** A folder that your files can go to, from Windows' folder window (null: none chosen). */
async function choose(from: string): Promise<string | null> {
  let defaultPath = from;
  for (;;) {
    const folder = await open({ title: "Select a folder for your AutoEQ Studio files", directory: true, defaultPath });
    if (!folder) return null;
    const problem = await call("files_folder_check", { folder });
    if (!problem) return folder;
    await tell(problem);
    defaultPath = folder;
  }
}

export async function offerMove(shell: Shell): Promise<void> {
  try {
    const old = await call("files_old_places");
    if (!old.offer) return;
    const [main, rest] = offerWords(old.folder, old.count, old.places);
    const answers = ["Move them", "Select a different folder", "Not at this time"];
    const answer = await ask({ main, rest, answers });
    if (answer === 2) return;
    let folder: string | undefined;
    if (answer === 1) {
      const chosen = await choose(shell.app.documents);
      if (!chosen) return;
      folder = chosen;
    }
    try {
      const did = await call("files_move_old", { choice: "move", folder });
      await tell(movedWords(did.moved, did.renamed, did.folder, did.highest));
    } catch (e) {
      const later = "You'll be prompted for the remaining files next time AutoEQ Studio starts.";
      await tell(`Couldn't move all files (${words(e)}). ${later}`);
    }
    // (the app starts again with the folder: every part of it has the old one)
    if (folder) await call("files_folder_change", { folder, move: false }).catch((e: unknown) => tell(words(e)));
  } catch (e) {
    fault("Couldn't look for an older copy's files", e);
  }
}
