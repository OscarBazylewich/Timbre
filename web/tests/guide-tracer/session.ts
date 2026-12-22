// The tracer's Guide in the page's tests: its window over the stand-in of its own tests, which does for the sample
// graph what Rust's session does (keep, put_back, load_sample and trace_sample in studio's tracer_session.rs, tested
// there).

import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import { STATES, type Stand } from "../tracer/stand";

/** The sample graph as it opens, and with its two curves traced. */
export const SAMPLE: TraceState = { ...STATES.opened, name: "Sample graph", picture: 7 };
export const SAMPLE_TRACED: TraceState = {
  ...STATES.traced,
  name: SAMPLE.name,
  picture: SAMPLE.picture,
  tab: 0,
  status: "",
  curves: [STATES.traced.curves[0], { ...STATES.traced.curves[0], name: "R" }],
  traces: [STATES.traced.traces![0], STATES.traced.traces![0].map((y) => (y === null ? null : y + 40))],
};

/** Rust's part of the Guide from now on. `size`: the sample graph's states smaller (Edge draws its pixels). */
export function withSample(stand: Stand, size = (s: TraceState) => s): Stand {
  let kept: Partial<TraceState> | null = null;
  const change = ({ rev: _, ...state }: TraceState): Partial<TraceState> => state;
  // (each picture that opens has a new number, as Rust gives them)
  let number = SAMPLE.picture - 1;
  const sample = (s: TraceState) => kept !== null && s.picture === number;
  return stand
    .on("trace_keep", (_args, state) => void (kept = change(state)))
    .on("trace_sample", (_args, s) => {
      if (sample(s)) return s.traced ? undefined : { ...change(size(SAMPLE_TRACED)), picture: number };
      return kept && !s.picture ? { ...change(size(SAMPLE)), picture: ++number } : undefined;
    })
    .on("trace_put_back", (_args, s) => {
      if (!kept) return;
      const back = sample(s) ? kept : { tab: kept.tab };
      kept = null;
      return back;
    });
}
