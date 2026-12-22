// What 3 Save asks before it saves: Windows' dialogs of Save .txt, and the name of a website's target line.

import { open, save } from "@tauri-apps/plugin-dialog";
import { askText } from "../../../lib/ui/dialog";
import type { Tracer } from "../tracer.svelte";

/** Save .txt: one curve where you say, more into a folder; the files there already are replaced only after a Yes.
 * `at`: the button, for the bubble that says what to do first. */
export async function saveTxt(tracer: Tracer, at: HTMLElement): Promise<void> {
  const files = (await tracer.go("trace_save_txt", {}, { at }))?.files;
  if (!files) return;
  if (files.names.length === 1) {
    const path = await save({
      title: "Save the traced curve",
      defaultPath: `${files.start}\\${files.names[0]}`,
      filters: [{ name: "Text (*.txt)", extensions: ["txt"] }],
    });
    if (path) await tracer.go("trace_save_txt", { path }, { at });
    return;
  }
  const folder = await open({ directory: true, title: "A folder for the traced curves", defaultPath: files.start });
  if (!folder) return;
  const there = (await tracer.go("trace_save_txt", { folder }, { at }))?.ask;
  if (there && (await tracer.ask(there))) await tracer.go("trace_save_txt", { folder, replace: true }, { at });
}

/** Add the target line as target: its name first; none typed adds nothing. */
export async function addTargetLine(tracer: Tracer, at: HTMLElement): Promise<void> {
  const name = await askText({
    title: "Add the target line as target",
    label: "Name of the target",
    text: tracer.state?.save.target_line ?? "",
    verb: "Add",
  });
  if (name?.trim()) await tracer.go("trace_add", { line: name.trim() }, { at });
}
