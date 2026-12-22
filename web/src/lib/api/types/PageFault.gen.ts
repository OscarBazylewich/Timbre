// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The `page-fault` event, from a page to Rust: a fault of the page, for the app's log (SH-WN-10).
 */
export type PageFault = { 
/**
 * The window whose page it is, by its label.
 */
window: string, 
/**
 * What went wrong, in words: "Couldn't open Make an EQ".
 */
what: string, 
/**
 * The error with its stack.
 */
error: string, };
