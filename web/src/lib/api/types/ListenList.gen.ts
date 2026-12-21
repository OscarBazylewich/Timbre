// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

export type ListenList = { 
/**
 * Each EQ: key, name, note, filters, shown, color, added, and engine for a graphic EQ.
 */
eqs: Array<Record<string, unknown>>, 
/**
 * The most EQs a list holds.
 */
max: number, };
