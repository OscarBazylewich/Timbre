// "Add AutoEQ Studio to Equalizer APO" (Set up: SH-SU), over whichever screen shows: Settings' button and the banner's
// open it. What config.txt has is read each time it opens.

import { mount, unmount } from "svelte";
import { call } from "../../../lib/api";
import type { SetupInfo } from "../../../lib/api/types/SetupInfo.gen";
import { boxes } from "../boxes.svelte";
import { wordsOf, type Shell } from "../shell.svelte";
import SetUp from "./SetUp.svelte";

/** The title of its error boxes. */
export const ADD = "Add AutoEQ Studio to APO";

let opened = false;

/** Answers true once AutoEQ Studio is in config.txt. One at a time: a click while it opens starts nothing more. */
export async function openSetUp(shell: Shell): Promise<boolean> {
  if (opened) return false;
  opened = true;
  try {
    let info: SetupInfo;
    try {
      info = await call("apo_setup_info");
    } catch (e) {
      boxes.say(wordsOf(e), ADD);
      return false;
    }
    const host = document.createElement("div");
    document.body.append(host);
    let box: Record<string, unknown> | undefined;
    const added = await new Promise<boolean>((done) => {
      box = mount(SetUp, { target: host, props: { shell, info, done } });
    });
    if (box) void unmount(box);
    host.remove();
    return added;
  } finally {
    opened = false;
  }
}
