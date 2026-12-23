// A picture for the tracer, pasted or dropped on Make an EQ (eq_page_files.py's paste_picture, _picture_to_tracer):
// Rust loads it, then the tracer opens with it. When curves in the tracer that you neither added nor saved would go,
// this page asks first (Screen.svelte shows the question): the tracer's window may be closed.

import { call } from "../../../lib/api";
import type { TraceBox } from "../../../lib/api/types/TraceBox.gen";
import type { TraceLoadArgs } from "../../../lib/api/types/TraceLoadArgs.gen";
import { words, type MakeEq } from "./eq.svelte";

const PICTURE = /\.(png|jpe?g|jfif|webp|bmp|gif|tiff?)$/i;

/** What Rust says of a clipboard with no picture on it (studio's NO_CLIPBOARD). */
export const NO_PICTURE = "No image on clipboard. Copy a graph image first.";

interface Question extends TraceBox {
  answer: (yes: boolean) => void;
}

/** The question before a picture replaces the tracer's traced curves, until it is answered. */
export const replacing = $state<{ question: Question | null }>({ question: null });

function ask(box: TraceBox): Promise<boolean> {
  // (a second paste before the first one's question came)
  replacing.question?.answer(false);
  return new Promise((resolve) => {
    replacing.question = {
      ...box,
      answer: (yes) => {
        replacing.question = null;
        resolve(yes);
      },
    };
  });
}

async function load(eq: MakeEq, args: TraceLoadArgs): Promise<void> {
  try {
    let a = await call("trace_load", { ...args, away: true });
    if (a.ask) {
      if (!(await ask(a.ask))) return;
      a = await call("trace_load", { ...args, away: true, yes: true });
    }
    if (args.from === "files" && a.state.status === NO_PICTURE) return;
  } catch (e) {
    eq.say(words(e));
    return;
  }
  await eq.open("tracer");
}

/** Ctrl+V: the picture, or the picture file, on the clipboard; with none, nothing happens. */
export const pasted = (eq: MakeEq): Promise<void> => load(eq, { from: "files" });

/** Files dropped on the page: the first picture; with none they are left alone. */
export async function dropped(eq: MakeEq, paths: readonly string[]): Promise<void> {
  const path = paths.find((p) => PICTURE.test(p));
  if (path) await load(eq, { from: "drop", path });
}
