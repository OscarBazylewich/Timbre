// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceSaveTxtArgs = { 
/**
 * Where to save: a file for one curve, a folder for more. Neither: the answer's `files` says what there is to
 * save, for the page's dialog.
 */
path?: string, folder?: string, 
/**
 * Yes to the question about the files that are there.
 */
replace?: boolean, have?: number, };
