// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { EqState } from "./EqState.gen";
import type { OpenNotices } from "./OpenNotices.gen";

export type EqOpened = { state: EqState, 
/**
 * History's entries, oldest first.
 */
history: Array<Record<string, unknown>>, notices: OpenNotices, };
