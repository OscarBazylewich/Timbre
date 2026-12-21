// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Start with Windows' tick box: its outcome, and the box "Start with Windows"'s words when Windows refused.
 */
export type Autostart = { on: boolean, error: string | null, };
