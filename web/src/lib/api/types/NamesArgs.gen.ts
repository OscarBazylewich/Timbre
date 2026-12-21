// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * files_remove's and files_move's request: the folder the files are in now, and their names (or one name).
 */
export type NamesArgs = { settings?: Record<string, unknown>, kind?: "target" | "measurement", names?: string[], name?: string, };
