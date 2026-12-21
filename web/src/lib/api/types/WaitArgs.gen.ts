// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type WaitArgs = { 
/**
 * The database entry.
 */
id?: string, 
/**
 * The add Find… is for ("target" or "measurement"); none: the entry's own kind.
 */
as?: "target" | "measurement", 
/**
 * The window that asked (its label: "find", "others"), which the wait is over and which hears of its end.
 */
from?: string, };
