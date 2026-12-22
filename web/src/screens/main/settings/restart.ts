// The app started again after a restore, or for another folder of your files. A main window closed at the last box of a
// restore or of a move by Change takes the box with it: Rust starts the app again then (commands\settings.rs).

import { call, on } from "../../../lib/api";
import { wordsOf } from "../shell.svelte";
import { told, type Talk } from "./talk.svelte";

/** The main window closes. */
export function windowCloses(): Promise<void> {
  return new Promise((closed) => {
    const off = on("window-hiding", () => {
      off();
      closed();
    });
  });
}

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
