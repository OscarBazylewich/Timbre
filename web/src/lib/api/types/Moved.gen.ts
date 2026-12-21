// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a move did: the files moved, how many of them were kept beside a different file of the same name, and the
 * highest copy number one of those got (2 for "(2)", 0 when none): the message after it needs both.
 */
export type Moved = { moved: number, renamed: number, highest: number, };
