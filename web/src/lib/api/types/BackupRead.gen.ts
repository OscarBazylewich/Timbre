// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A backup read before its restore: its manifest, and the question.
 */
export type BackupRead = { 
/**
 * "Restore backup from <date> (N files, M profiles)?…".
 */
question: string, made: string, files: number, profiles: number, };
