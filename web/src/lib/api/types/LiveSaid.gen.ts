// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * live-edit: what a live write has to say that no eq_edit is left to answer: an edit that waited for its turn (the
 * last one of a drag) and couldn't be written.
 */
export type LiveSaid = { 
/**
 * The page's name for the EQ (eq_edit's `id`).
 */
id: string, 
/**
 * "Couldn't update “<name>”: <error>" (the window's message, 6 s).
 */
words: string, 
/**
 * Whether Undo changes shows for that EQ.
 */
undo: boolean, };
