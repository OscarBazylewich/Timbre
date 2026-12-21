// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Make an EQ's graph views ("graph": SW-179).
 */
export type GraphViews = { 
/**
 * "abs" (Frequency response) or "rel" (Difference from target).
 */
view: string, 
/**
 * "auto", "30", "40", "50" or "60" (Y range: Automatic or that many dB).
 */
y: string, channels: boolean, 
/**
 * The curves hidden by a click on their names ("target", "meas", "with", "preview:<name>", "pin:<name>"; "mine"
 * is read too).
 */
hidden: Array<string>, };
