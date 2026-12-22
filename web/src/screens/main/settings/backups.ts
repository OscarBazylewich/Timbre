// Save a backup and Load a backup (SH-SE-14, 15).

import { open, save } from "@tauri-apps/plugin-dialog";
import { call } from "../../../lib/api";
import { boxes } from "../boxes.svelte";
import { wordsOf, type Shell } from "../shell.svelte";
import { restart } from "./restart";
import { savesDone } from "./saves";
import { question, Talk, told } from "./talk.svelte";

const FILTERS = [{ name: "Backup (*.zip)", extensions: ["zip"] }];
const LOAD = "Load a backup";

export async function saveBackup(shell: Shell): Promise<void> {
  // (the name has today's date: asked again, as the window may have been open since yesterday)
  await shell.refresh();
  const { documents, backup_name } = shell.app;
  const path = await save({ title: "Save a backup", defaultPath: `${documents}\\${backup_name}`, filters: FILTERS });
  if (!path) return;
  try {
    await savesDone();
    shell.say((await call("backup_save", { path })).words, { ms: 10000 });
  } catch (e) {
    boxes.say(wordsOf(e), "Backup");
  }
}

export async function loadBackup(shell: Shell): Promise<void> {
  const path = await open({ title: LOAD, defaultPath: shell.app.documents, filters: FILTERS });
  if (!path) return;
  let asked: string;
  try {
    asked = (await call("backup_read", { path })).question;
  } catch (e) {
    boxes.say(wordsOf(e), LOAD);
    return;
  }
  const talk = new Talk();
  if ((await talk.say(question(LOAD, asked))) !== "yes") {
    talk.close();
    return;
  }
  await savesDone();
  try {
    const { words } = await call("backup_restore", { path });
    await talk.say(told(LOAD, words));
  } catch (e) {
    await talk.say(told(LOAD, wordsOf(e)));
    talk.close();
    return;
  }
  await restart(talk);
}
