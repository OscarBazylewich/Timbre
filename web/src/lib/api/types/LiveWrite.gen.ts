// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a follower of the edits has to say after one (the live edit: its first write's words and that Undo changes
 * now shows, or why the write failed).
 */
export type LiveWrite = { say: string | null, undo: boolean, };
