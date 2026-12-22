// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceTag = { 
/**
 * The user's value: "custom ↺", clicked to set it back (trace_set's "default"); else "default".
 */
yours: boolean, 
/**
 * The tag shows (Save from's only when either end of the range is the user's: one "default" for both).
 */
shown: boolean, tip: string, };
