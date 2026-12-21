// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * One reason under a measurement: its mark ("+" good, "·" neutral, "−" bad) and its words.
 */
export type CmpReason = { sign: string, words: string, };
