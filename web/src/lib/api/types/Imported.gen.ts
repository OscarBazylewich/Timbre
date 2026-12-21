// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Import did: the new profiles' ids, and each file refused ("<file>: <reason>") with the box's words.
 */
export type Imported = { ids: Array<string>, refused: Array<string>, 
/**
 * The warning "Import EQ files": the refusals, a blank line between (none when none was refused).
 */
words: string | null, };
