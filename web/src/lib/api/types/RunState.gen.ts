// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { RunPayload } from "./RunPayload.gen";
import type { RunStatus } from "./RunStatus.gen";

/**
 * Everything about the run (run_state): a page made again shows it as it is.
 */
export type RunState = { id: number | null, status: RunStatus, mode: string, done: number, total: number, message: string, 
/**
 * Seconds since Calculate (one decimal).
 */
elapsed: number | null, result: RunPayload | null, };
