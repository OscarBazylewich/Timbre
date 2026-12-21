// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What Save a backup wrote, and the window's line for it (10 s).
 */
export type BackupSaved = { 
/**
 * "Saved N file(s) (M profile(s)) to <path>".
 */
words: string, made: string, files: number, profiles: number, };
