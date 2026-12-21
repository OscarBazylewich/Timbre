// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * An add's answer: the entry as kept and every entry's key in order (the whole History, 1 to 2 MB, isn't sent back:
 * BE-HIST-11).
 */
export type HistAdded = { entry: Record<string, unknown>, keys: Array<string>, };
