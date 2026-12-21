// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Where a measurement's files come from: an online database's entry, or a group of files on this PC (the app's
 * folders too).
 */
export type CmpSrc = "db" | "pc";
