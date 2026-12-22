// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A curve's row on 2 Trace.
 */
export type TraceCurve = { name: string, 
/**
 * "812 px", "empty".
 */
count: string, 
/**
 * The colour it was traced in.
 */
colour: [number, number, number] | null, traced: boolean, 
/**
 * The target line that the automatic read found.
 */
target: boolean, };
