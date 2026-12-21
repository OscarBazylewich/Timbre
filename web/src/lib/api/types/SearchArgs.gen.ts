// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type SearchArgs = { settings?: Record<string, unknown>, 
/**
 * The model typed ("" or not text: the measurement in use's).
 */
query?: string, 
/**
 * The target's rig as chosen: "" for Automatic, "none", or a rig's key.
 */
rig?: string, 
/**
 * The window's own first search.
 */
auto?: boolean, };
