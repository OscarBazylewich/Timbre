// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A calibration line: its row or column in the picture's pixels, and its label ("90 dB", "Enter Hz").
 */
export type TraceLine = { at: number, words: string, };
