// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type CurvesArgs = { settings?: Record<string, unknown>, 
/**
 * The page's number for this request, given back: an older answer arriving late is dropped (EQ-GRAPH-22).
 */
seq?: number, };
