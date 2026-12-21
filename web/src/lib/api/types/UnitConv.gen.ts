// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A database's own conversion as the search list marks it: from which rig, for which kind of device, from how many
 * models, and its typical error after and before converting (dB, one decimal).
 */
export type UnitConv = { from: string, device: string, models: number, error: number, before: number, };
