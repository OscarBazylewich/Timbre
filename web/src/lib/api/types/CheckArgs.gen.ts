// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type CheckArgs = { key: string, 
/**
 * Check again: asked now, whatever was answered before (else the answer kept while nothing it depends on
 * changed).
 */
force?: boolean, };
