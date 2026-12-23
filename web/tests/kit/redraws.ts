// The redraw counter (TS-T42). An effect that reads and changes the same state redraws without end, and svelte-check
// doesn't see it (the Svelte trial's picture drew 64,064 times once). Svelte stops such a loop itself when it runs in
// one go (effect_update_depth_exceeded); one that goes round through a timer, a frame or a promise it never stops.
// Here: how many times what a part of the page holds changed while `act` ran and until the page was quiet again.

export interface Redraws {
  /** the turns in which something under the root changed */
  redraws: number;
  /** the changes themselves (elements, attributes, words) */
  changes: number;
  /** false when it was still redrawing at `limit` redraws or after `longestMs` */
  quiet: boolean;
}

/** How often it looks whether the page is quiet (ms). */
const LOOK_MS = 5;

/** Counts the redraws under `root` while `act` runs, until nothing has changed for `quietMs` (real time: not with
 * Vitest's fake timers) and for as many looks as fit in it: on a busy PC the time alone can pass with no turn for the
 * page, and one that redraws without end looked quiet. */
export async function redraws(
  root: Node,
  act: () => unknown,
  { quietMs = 40, limit = 200, longestMs = 3000 }: { quietMs?: number; limit?: number; longestMs?: number } = {},
): Promise<Redraws> {
  let count = 0;
  let changes = 0;
  let last = performance.now();
  let calm = 0;
  const seen = (records: MutationRecord[]) => {
    if (!records.length) return;
    count++;
    changes += records.length;
    last = performance.now();
    calm = 0;
  };
  const watch = new MutationObserver(seen);
  watch.observe(root, { subtree: true, childList: true, attributes: true, characterData: true });
  const start = performance.now();
  let quiet = false;
  try {
    await act();
    for (;;) {
      await new Promise((r) => setTimeout(r, LOOK_MS));
      calm++;
      const now = performance.now();
      if (count >= limit || now - start > longestMs) break;
      if (now - last >= quietMs && calm > quietMs / LOOK_MS) {
        quiet = true;
        break;
      }
    }
  } finally {
    seen(watch.takeRecords());
    watch.disconnect();
  }
  return { redraws: count, changes, quiet };
}
