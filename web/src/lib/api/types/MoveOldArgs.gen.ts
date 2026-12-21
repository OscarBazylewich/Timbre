// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The answer to the offer: "move" (into `folder` when you chose a different one), or "later" (asked again at the
 * next opening).
 */
export type MoveOldArgs = { choice?: "move" | "later", folder?: string, };
