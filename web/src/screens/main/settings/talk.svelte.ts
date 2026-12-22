// A talk in one box over the page: a question, then what came of it, in the same box, which stays between them with its
// buttons off while Rust works. So nothing of the page can be used from a question's Yes until the box closes (a
// restore: until the app starts again).

import { mount, unmount } from "svelte";
import TalkBox from "./TalkBox.svelte";

export interface TalkButton {
  text: string;
  value: string;
}

export interface Said {
  title: string;
  /** the question itself, in bold */
  lead?: string;
  words?: string;
  /** Cancel first, the main one (Enter's, in the accent) last */
  buttons: readonly TalkButton[];
  /** what Esc and ✕ answer */
  cancel: string;
  width?: number;
}

export const YES_NO: readonly TalkButton[] = [
  { text: "No", value: "no" },
  { text: "Yes", value: "yes" },
];

/** Words with only OK. */
export function told(title: string, words: string): Said {
  return { title, words, buttons: [{ text: "OK", value: "ok" }], cancel: "ok" };
}

/** A question whose first paragraph is the question. */
export function question(title: string, words: string, buttons: readonly TalkButton[] = YES_NO): Said {
  const [lead, ...rest] = words.split("\n\n");
  return { title, lead, words: rest.join("\n\n"), buttons, cancel: buttons[0].value };
}

export class Talk {
  said = $state.raw<Said>();
  busy = $state(false);
  #answer: ((value: string) => void) | null = null;
  #end: (() => void) | null = null;

  /** Says it and waits for a button. The box then stays, its buttons off, until the next say() or close(). */
  say(said: Said): Promise<string> {
    this.said = said;
    this.busy = false;
    if (!this.#end) {
      const host = document.createElement("div");
      document.body.append(host);
      const box = mount(TalkBox, { target: host, props: { talk: this } });
      this.#end = () => {
        void unmount(box);
        host.remove();
      };
    }
    return new Promise((resolve) => (this.#answer = resolve));
  }

  answer(value: string): void {
    if (this.busy) return;
    this.busy = true;
    this.#answer?.(value);
  }

  close(): void {
    this.#end?.();
    this.#end = null;
  }
}
