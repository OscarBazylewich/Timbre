// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A row of the profiles table (A to Z, numbers as numbers).
 */
export type ProfileRow = { id: string, name: string, 
/**
 * "<n> filters, pre-amp <dB> dB" + "  (file missing)".
 */
eq: string, 
/**
 * The devices that have it, joined by ", ", or "–".
 */
used_by: string, 
/**
 * The file it was made from: its name (the cell), and its whole path (the tooltip).
 */
from: string, from_path: string, 
/**
 * Delete…'s question.
 */
delete_question: string, };
