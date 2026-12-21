// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type AverageArgs = { settings?: Record<string, unknown>, 
/**
 * The ticked measurements of the last search, by their hashes.
 */
keys?: string[], 
/**
 * The model searched ("" or none: "Average").
 */
name?: string, };
