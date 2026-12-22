// The app started again after a restore, or for another folder of your files.

import { call } from "../../../lib/api";
import { wordsOf } from "../shell.svelte";
import { told, type Talk } from "./talk.svelte";

/** Asks for the restart. The talk's box stays over the page until this copy ends. */
export async function restart(talk: Talk): Promise<void> {
  for (;;) {
    try {
      await call("app_restart");
      return;
    } catch (e) {
      await talk.say(told("AutoEQ Studio", wordsOf(e)));
    }
  }
}
