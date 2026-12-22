// Import EQ files: Profiles' button, and Devices › Add a profile's.

import { open } from "@tauri-apps/plugin-dialog";
import { call } from "../../../lib/api";
import { boxes } from "../boxes.svelte";
import { wordsOf, type Shell } from "../shell.svelte";

export const IMPORT = "Import EQ files";

/** The files chosen become profiles (on `device` too, the first switched on); those refused are said in one box. */
export async function importFiles(shell: Shell, device?: string): Promise<void> {
  try {
    const paths = await open({
      title: IMPORT,
      multiple: true,
      defaultPath: shell.app.import_folder || undefined,
      filters: [
        { name: "EQ files", extensions: ["txt"] },
        { name: "All files", extensions: ["*"] },
      ],
    });
    if (!paths?.length) return;
    const done = await call("sw_import_profiles", device === undefined ? { paths } : { paths, device });
    if (done.words) boxes.say(done.words, IMPORT);
  } catch (e) {
    boxes.say(wordsOf(e), IMPORT);
  }
}
