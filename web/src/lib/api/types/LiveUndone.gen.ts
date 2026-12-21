// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Undo changes did: its message, and whether the file went back (the page then puts back the filters the EQ
 * had when it was shown or applied).
 */
export type LiveUndone = { words: string, done: boolean, };
