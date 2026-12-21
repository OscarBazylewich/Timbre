// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { RunStatus } from "./RunStatus.gen";

/**
 * run-ended's payload.
 */
export type RunEnded = { id: number, status: RunStatus, message: string, };
