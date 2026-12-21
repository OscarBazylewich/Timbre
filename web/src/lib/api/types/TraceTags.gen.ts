// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { TraceTag } from "./TraceTag.gen";

/**
 * The tags "default" and "custom ↺" beside the settings the app gives a value.
 */
export type TraceTags = { tol: TraceTag, ppo: TraceTag, fmin: TraceTag, fmax: TraceTag, dashed: TraceTag, };
