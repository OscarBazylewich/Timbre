// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type FolderChange = { folder: string, 
/**
 * "Move and start again" (else "Use it and do not move them", or the folder had no files to move).
 */
move?: boolean, };
