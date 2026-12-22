// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type TraceCurveArgs = { action: "add" | "remove" | "select" | "rename", index?: number, name?: string, 
/**
 * Selected by going to its name box: 3 Save's "Added …" stays.
 */
typing?: boolean, have?: number, };
