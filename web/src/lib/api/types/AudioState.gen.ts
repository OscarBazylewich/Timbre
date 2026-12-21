// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The sound started or stopped (by Stop, or by itself: the device unplugged).
 */
export type AudioState = { playing: boolean, error: string | null, };
