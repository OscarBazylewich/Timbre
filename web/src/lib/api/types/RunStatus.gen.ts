// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * How a run stands.
 */
export type RunStatus = "idle" | "running" | "done" | "error" | "cancelled";
