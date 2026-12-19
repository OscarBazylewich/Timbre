// A name asked for in a dialog (window_parts.ask_text), from code that isn't a component.

import { mount, unmount } from "svelte";
import NameDialog from "./NameDialog.svelte";

export interface AskText {
  title: string;
  label: string;
  /** the box's words at first, chosen */
  text?: string;
  /** the main button's verb (Rename, Save) */
  verb?: string;
  placeholder?: string;
  note?: string;
}

/** The text given, or null when it was cancelled. */
export function askText(ask: AskText): Promise<string | null> {
  return new Promise((resolve) => {
    const host = document.createElement("div");
    document.body.append(host);
    const shown = mount(NameDialog, {
      target: host,
      props: {
        ...ask,
        done: (text: string | null) => {
          resolve(text);
          // (after the dialog's own close: the next turn)
          setTimeout(() => {
            void unmount(shown);
            host.remove();
          }, 0);
        },
      },
    });
  });
}
