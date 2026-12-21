// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a restore did, and the box's words (which end "AutoEQ Studio will now restart.").
 */
export type BackupRestored = { words: string, files: number, profiles: number, kept: string, skipped: Array<string>, no_apo: Array<string>, };
