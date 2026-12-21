// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A search or a load started: Make an EQ's settings, and whether it runs again now (Search again, Update the lists).
 */
export type StartArgs = { settings?: Record<string, unknown>, force?: boolean, };
