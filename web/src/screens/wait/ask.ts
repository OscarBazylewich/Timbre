// A website's picture asked for (Find…'s Trace, an entry's link on Other measurements): Rust opens the entry's page in
// your browser and the wait window over this one. Why it doesn't, and a wait that ended at its time limit, are said in
// this window: in its line, or in a bubble at the button ("do this first").

import { call } from "../../lib/api/call";
import { studioError } from "../../lib/api/errors";
import { on } from "../../lib/api/events";
import { tell } from "../../lib/ui/bubbles.svelte";

/** How long the time limit's words stay in the asking window's line. */
export const TIMED_OUT_MS = 60_000;

export interface Asker {
  /** this window's label */
  from: string;
  /** its line (Footer's say) */
  say: (words: string, ms?: number) => void;
}

/** The picture of the entry `id`; `as`: what Find… adds. `at`: the button pressed. */
export async function traceFromWebsite(asker: Asker, id: string, as?: "target" | "measurement", at?: HTMLElement | null) {
  try {
    const a = await call("wait_start", { id, as, from: asker.from });
    if (a.then === "line") asker.say(a.words);
    else if (a.then === "bubble") tell(at ?? null, a.words);
  } catch (e) {
    tell(at ?? null, studioError(e, "wait_start").words);
  }
}

/** The end of this window's wait at its time limit, said in its line. Call the answer when the window goes. */
export function hearsTimeLimit(asker: Asker): () => void {
  return on("wait", (news) => {
    if (news.got === "timeout" && news.from === asker.from) asker.say(news.words, TIMED_OUT_MS);
  });
}
