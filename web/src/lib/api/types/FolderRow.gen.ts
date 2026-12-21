// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A folder to search, as saved (a path with %VAR% or ~ kept), and the curve files This PC's search found in it.
 */
export type FolderRow = { path: string, curves: number, };
