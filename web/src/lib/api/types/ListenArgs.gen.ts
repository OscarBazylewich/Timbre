// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type ListenArgs = { 
/**
 * The IEM or headphone (the measurement's device name).
 */
device?: string, 
/**
 * listen_save: the whole list as it now is.
 */
eqs?: Array<Record<string, unknown>>, };
