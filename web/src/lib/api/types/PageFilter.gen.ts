// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A filter of the app's EQs as the page sends and gets them.
 */
export type PageFilter = { type: string, freq: number, gain: number, q: number, };
