// Add > From this PC (eq_page_files.py's add_files): Windows' file window, from your user folder, then Rust reads the
// files and puts them in use.

import { open } from "@tauri-apps/plugin-dialog";
import { call } from "../../../lib/api";
import { boxes } from "../../main/boxes.svelte";
import { words, type MakeEq } from "./eq.svelte";

export async function addFiles(eq: MakeEq, kind: "target" | "measurement"): Promise<void> {
  try {
    const paths = await open({
      title: kind === "target" ? "Add target files" : "Add measurement files",
      multiple: true,
      defaultPath: eq.state.home || undefined,
      filters: [
        { name: "Frequency response", extensions: ["txt", "csv", "frd", "tsv"] },
        { name: "All files", extensions: ["*"] },
      ],
    });
    if (!paths?.length) return;
    await eq.saved();
    const answer = await call("files_add", { paths, kind, settings: eq.settings });
    if (answer.said.length) boxes.say(answer.said.join("\n\n"), "Add");
    await eq.take(answer);
  } catch (e) {
    boxes.say(words(e), "Add");
  }
}
