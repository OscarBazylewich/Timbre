// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The EQ's numbers as Your result and the graph show them (the page's stats(), worked out here).
 */
export type Numbers = { 
/**
 * The frequencies: the curves' grid, or 480 from 20 Hz to 20 kHz with no curves.
 */
f: Array<number>, 
/**
 * What the switched-on filters do (dB).
 */
eq: Array<number>, 
/**
 * The measurement with the EQ (none with no curves).
 */
with_eq: Array<number> | null, 
/**
 * Error over the fit range, and how it sounds (ear error) and where it is largest (none with no curves).
 */
rms: number | null, ear: number | null, ear_at: number | null, 
/**
 * Minus the highest boost; and as saved: rounded down to 0.1 dB.
 */
preamp_raw: number, preamp: number, 
/**
 * Switched-on filters, the largest Q and boost among them (0 with none).
 */
n: number, max_q: number, max_boost: number, };
