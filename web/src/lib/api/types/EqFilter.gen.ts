// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A filter of the app's EQs: "PK", "LSQ" or "HSQ", its frequency in Hz, gain in dB, Q, and whether it's switched on.
 */
export type EqFilter = { type: string, freq: number, gain: number, q: number, enabled: boolean, };
