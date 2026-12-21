// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A file of a measurement shown under its row (Show files): its tick puts it in or out of the average.
 */
export type FileRow = { name: string, included: boolean, tip: string, 
/**
 * Its ⋯'s screen-reader name.
 */
more: string, };
