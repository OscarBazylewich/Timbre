// A setting of the side sent to the tracer (trace_set). Fast repeats (typing, the slider) go as one while the one before
// waits to be sent: the newest value only.

import type { Args } from "../../../lib/api/maps";
import { helpOf } from "../../../lib/help";
import type { Tracer } from "../tracer.svelte";

type What = Args<"trace_set">["what"];

export function set(tracer: Tracer, what: What, value: string | number | boolean) {
  return tracer.go(
    "trace_set",
    { what, value },
    { join: (before) => (before.what === what && !before.left ? { ...before, value } : null) },
  );
}

/** A value box left. */
export function leave(tracer: Tracer, what: What, value: string) {
  return tracer.go("trace_set", { what, value, left: true });
}

/** A value box's tooltip: its Help line, then its limits. */
export function rangeTip(key: string, allowed: string): string {
  return [helpOf(key).line, `Allowed: ${allowed}`].filter(Boolean).join("\n");
}
