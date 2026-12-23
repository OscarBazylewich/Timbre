// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceLoadArgs = { 
/**
 * "file": Open image; "drop": a file dropped on the tracer; "clipboard": Ctrl+V in the tracer (picture data
 * only); "files": Ctrl+V on Make an EQ, which also takes a copied picture file.
 */
from: "file" | "drop" | "clipboard" | "files", path?: string, 
/**
 * Asked for on Make an EQ's page: the tracer's window says what there is to say (but the question, `ask`).
 */
away?: boolean, 
/**
 * Yes to the question about the traced curves that the picture replaces.
 */
yes?: boolean, have?: number, };
